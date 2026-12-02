//! Registration, login and logout. Every token belongs to an application; the web console
//! uses the built-in public client `console` (seeded by the migrations).

use axum::Json;

use crate::api::AppJson;
use axum::extract::State;
use axum::http::HeaderMap;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::authn::{self, Principal};
use crate::error::{code, ApiError, Result};
use crate::models::{GroupRef, USER_ACTIVE};
use crate::oauth;
use crate::repo::{self, AppRow};
use crate::state::SharedState;

pub const CONSOLE_CLIENT_ID: &str = "console";

#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub username: String,
    pub password: String,
    pub email: Option<String>,
    pub display_name: Option<String>,
    #[serde(default)]
    pub captcha_id: Option<String>,
    #[serde(default)]
    pub captcha_code: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    /// Username, email or phone number.
    pub login: String,
    pub password: String,
    #[serde(default)]
    pub captcha_id: Option<String>,
    #[serde(default)]
    pub captcha_code: Option<String>,
}

pub async fn console_app(state: &SharedState) -> Result<AppRow> {
    repo::app_by_client_id(&state.db, CONSOLE_CLIENT_ID)
        .await?
        .ok_or_else(|| ApiError::internal("console client is missing (run the migrations)"))
}

fn check_pattern(pattern: &str, value: &str, error: i32) -> Result<()> {
    let re =
        regex::Regex::new(pattern).map_err(|e| ApiError::internal(format!("bad pattern: {e}")))?;
    if re.is_match(value) {
        Ok(())
    } else {
        Err(ApiError::new(error))
    }
}

/// `POST /v2/auth/register`
pub async fn register(
    State(state): State<SharedState>,
    headers: axum::http::HeaderMap,
    AppJson(req): AppJson<RegisterRequest>,
) -> Result<Json<Value>> {
    crate::throttle::hit_ip(&state, "register", &headers, 30, 600).await?;
    // fresh read: registration switches and the password policy must apply on every replica
    let settings = crate::settings::Settings::load(&state.db, &state.cfg).await;
    if !settings.allow_registration {
        return Err(ApiError::access_denied("Self registration is disabled"));
    }
    crate::api::captcha::verify(
        &state,
        req.captcha_id.as_deref(),
        req.captcha_code.as_deref(),
    )
    .await?;
    check_pattern(
        &state.cfg.rules.username,
        &req.username,
        code::USERNAME_INVALID,
    )?;
    check_pattern(
        &state.cfg.rules.password,
        &req.password,
        code::PASSWORD_INVALID,
    )?;
    if let Some(reason) = crate::authn::weak_password(&req.password, &req.username) {
        return Err(ApiError::input_invalid(reason));
    }
    if (req.password.chars().count() as i64) < settings.password_min_length {
        return Err(ApiError::details(
            code::PASSWORD_INVALID,
            format!(
                "password must be at least {} characters",
                settings.password_min_length
            ),
        ));
    }
    if let Some(email) = req.email.as_deref().filter(|e| !e.trim().is_empty()) {
        check_pattern(&state.cfg.rules.email, email, code::EMAIL_INVALID)?;
    }
    let id = state.ids.next_long();
    let hash = authn::hash_password(&req.password)?;
    let display_name = req
        .display_name
        .clone()
        .filter(|d| !d.trim().is_empty())
        .unwrap_or_else(|| req.username.clone());
    let user = repo::insert_user(
        &state.db,
        id,
        &req.username,
        req.email.as_deref().filter(|e| !e.trim().is_empty()),
        &hash,
        &display_name,
    )
    .await?;
    let _ = repo::audit(
        &state.db,
        state.ids.next_long(),
        Some(user.id),
        "user.register",
        Some("user"),
        Some(user.id),
        None,
        None,
    )
    .await;
    Ok(Json(json!({ "user": user.to_user(None, false) })))
}

/// `POST /v2/auth/login`
/// Brute-force guard: 10 failed attempts per account per 5 minutes.
const LOGIN_MAX_FAILURES: i64 = 10;
const LOGIN_WINDOW_SECONDS: i64 = 300;

async fn login_throttled(state: &SharedState, login: &str) -> bool {
    let key = format!("v2:loginfail:{}", login.trim().to_lowercase());
    match state.store.get_text(key).await {
        Ok(Some(raw)) => raw
            .parse::<i64>()
            .map(|n| n >= LOGIN_MAX_FAILURES)
            .unwrap_or(false),
        _ => false,
    }
}

async fn note_login_failure(state: &SharedState, login: &str) {
    let key = format!("v2:loginfail:{}", login.trim().to_lowercase());
    if let Ok(count) = state
        .store
        .incr_with_ttl(key, LOGIN_WINDOW_SECONDS * 1000)
        .await
    {
        if count == 1 {
            // make sure the very first increment also gets the window
            let _ = state
                .store
                .set_text(
                    format!("v2:loginfail:{}", login.trim().to_lowercase()),
                    "1",
                    LOGIN_WINDOW_SECONDS * 1000,
                )
                .await;
        }
    }
}

async fn clear_login_failures(state: &SharedState, login: &str) {
    let _ = state
        .store
        .del_key(format!("v2:loginfail:{}", login.trim().to_lowercase()))
        .await;
}

pub async fn login(
    State(state): State<SharedState>,
    headers: HeaderMap,
    AppJson(req): AppJson<LoginRequest>,
) -> Result<Json<Value>> {
    crate::api::captcha::verify(
        &state,
        req.captcha_id.as_deref(),
        req.captcha_code.as_deref(),
    )
    .await?;
    if login_throttled(&state, &req.login).await {
        return Err(ApiError::details(
            code::TOO_MANY_REQUESTS,
            "Too many failed sign-in attempts, try again later",
        ));
    }
    // recorded with the audit entries below so a sign-in can be traced back to an address
    let client_ip = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|v| v.trim().to_string());
    let client_ua = headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.to_string());
    let audit_data = || {
        serde_json::json!({
            "ip": client_ip.clone(),
            "ua": client_ua.clone(),
        })
    };
    let user = repo::user_by_login(&state.db, req.login.trim()).await?;
    let Some(user) = user else {
        note_login_failure(&state, &req.login).await;
        return Err(ApiError::details(
            code::UNAUTHORIZED,
            "Invalid username or password",
        ));
    };
    if !authn::verify_password(&req.password, &user.password_hash) {
        note_login_failure(&state, &req.login).await;
        let _ = repo::audit(
            &state.db,
            state.ids.next_long(),
            Some(user.id),
            "user.login_failed",
            Some("user"),
            Some(user.id),
            None,
            Some(audit_data()),
        )
        .await;
        return Err(ApiError::details(
            code::UNAUTHORIZED,
            "Invalid username or password",
        ));
    }
    clear_login_failures(&state, &req.login).await;
    if user.status != USER_ACTIVE {
        return Err(ApiError::details(
            code::UNAUTHORIZED,
            "This account is disabled",
        ));
    }
    let app = console_app(&state).await?;
    let session_id = uuid::Uuid::new_v4();
    let ip = client_ip.clone();
    let user_agent = client_ua.as_deref();
    repo::insert_session(
        &state.db,
        session_id,
        user.id,
        &app.client_id,
        ip.as_deref(),
        user_agent,
    )
    .await?;

    let scope = vec![
        "openid".to_string(),
        "profile".to_string(),
        "email".to_string(),
    ];
    let record = oauth::issue_tokens(
        &state,
        &app,
        Some(user.id),
        scope,
        Some(session_id.to_string()),
        None,
        Vec::new(),
    )
    .await?;
    let is_admin = repo::is_platform_admin(&state.db, user.id).await?;
    let groups = repo::groups_for_user(&state.db, user.id)
        .await?
        .into_iter()
        .map(|(group, role)| GroupRef {
            gid: Some(group.id),
            slug: group.slug.clone(),
            name: group.name.clone(),
            role,
            logo: group
                .logo_key
                .as_ref()
                .map(|_| format!("/v2/groups/{}/logo", group.id)),
        })
        .collect::<Vec<_>>();
    let _ = repo::audit(
        &state.db,
        state.ids.next_long(),
        Some(user.id),
        "user.login",
        Some("user"),
        Some(user.id),
        None,
        Some(audit_data()),
    )
    .await;

    Ok(Json(json!({
        "access_token": record.access_token,
        "token_type": "Bearer",
        "expires_in": record.expires_in(),
        "refresh_token": record.refresh_token,
        "scope": record.scope.join(" "),
        "session_id": session_id.to_string(),
        "user": user.to_user(Some(groups), is_admin),
    })))
}

/// `POST /v2/auth/logout`
pub async fn logout(State(state): State<SharedState>, principal: Principal) -> Result<Json<Value>> {
    let _ = repo::audit(
        &state.db,
        state.ids.next_long(),
        principal.user_id(),
        "user.logout",
        Some("user"),
        principal.user_id(),
        None,
        None,
    )
    .await;
    if let Some(session_id) = principal.token.session_id.as_ref() {
        if let Ok(uuid) = uuid::Uuid::parse_str(session_id) {
            let _ = repo::revoke_session(&state.db, uuid, principal.user_id().unwrap_or_default())
                .await;
            let _ = state
                .store
                .mark_session_revoked(&uuid.to_string(), 24 * 60 * 60 * 1000)
                .await;
        }
    }
    if let Some(refresh) = principal.token.refresh_token.as_ref() {
        let _ = state.store.remove_refresh(refresh).await;
    }
    let _ = state
        .store
        .remove_access(&principal.token.access_token)
        .await;
    Ok(Json(json!({ "ok": true })))
}

/// `GET /v2/auth/available?field=username|email|phone&value=...`
/// v1 had one endpoint per field (`/v1/username/{u}`, `/v1/email/{e}`, `/v1/phone/{p}`).
pub async fn available(
    State(state): State<SharedState>,
    headers: axum::http::HeaderMap,
    axum::extract::Query(params): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Result<Json<Value>> {
    crate::throttle::hit_ip(&state, "available", &headers, 120, 60).await?;
    let field = params.get("field").map(|v| v.as_str()).unwrap_or("");
    let value = params.get("value").map(|v| v.trim()).unwrap_or("");
    if value.is_empty() {
        return Err(ApiError::input_invalid("value is required"));
    }
    let taken: bool = match field {
        "username" => {
            sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM users WHERE lower(username) = lower($1))",
            )
            .bind(value)
            .fetch_one(&state.db)
            .await?
        }
        "email" => {
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE lower(email) = lower($1))")
                .bind(value)
                .fetch_one(&state.db)
                .await?
        }
        "phone" => {
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE phone = $1)")
                .bind(value)
                .fetch_one(&state.db)
                .await?
        }
        _ => {
            return Err(ApiError::input_invalid(
                "field must be username, email or phone",
            ))
        }
    };
    Ok(Json(
        serde_json::json!({ "field": field, "value": value, "available": !taken }),
    ))
}
