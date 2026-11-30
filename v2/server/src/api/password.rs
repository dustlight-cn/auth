//! Password reset and email verification by one-time codes.
//!
//! Codes are stored in Redis with a TTL and a per-hour request limit. When `mail.mode = log`
//! the message is written to the server log instead of being sent, which keeps development and
//! the test cluster self-contained; setting `codes.dev_expose` also returns the code in the
//! response (never do that in production).

use axum::extract::State;
use axum::Json;
use rand::Rng;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::AppJson;
use crate::authn::{self, Principal};
use crate::error::{code, ApiError, Result};
use crate::repo;
use crate::state::SharedState;

#[derive(Debug, Deserialize)]
pub struct EmailRequest {
    pub email: String,
}

#[derive(Debug, Deserialize)]
pub struct ResetRequest {
    pub email: String,
    pub code: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct CodeRequest {
    pub code: String,
}

#[derive(Debug, Deserialize, serde::Serialize)]
pub struct PendingEmail {
    pub email: String,
    pub code: String,
}

fn normalize(email: &str) -> String {
    email.trim().to_lowercase()
}

fn check_email(state: &SharedState, email: &str) -> Result<()> {
    let re = regex::Regex::new(&state.cfg.rules.email)
        .map_err(|e| ApiError::internal(format!("bad email pattern: {e}")))?;
    if re.is_match(email) {
        Ok(())
    } else {
        Err(ApiError::new(code::EMAIL_INVALID))
    }
}

fn random_code() -> String {
    let mut rng = rand::thread_rng();
    format!("{:06}", rng.gen_range(0..1_000_000u32))
}

fn constant_time_eq(left: &str, right: &str) -> bool {
    let a = left.as_bytes();
    let b = right.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

async fn rate_limit(state: &SharedState, key: &str) -> Result<()> {
    let count = state
        .store
        .incr_with_ttl(format!("v2:rate:{key}"), 3_600_000)
        .await?;
    if count > state.cfg.codes.per_hour {
        return Err(ApiError::new(code::TOO_MANY_REQUESTS));
    }
    Ok(())
}

/// `POST /v2/auth/password/forgot` -- always answers `{sent: true}` so addresses cannot be probed.
pub async fn forgot_password(
    State(state): State<SharedState>,
    headers: axum::http::HeaderMap,
    AppJson(req): AppJson<EmailRequest>,
) -> Result<Json<Value>> {
    crate::throttle::hit_ip(&state, "forgot", &headers, 30, 600).await?;
    let email = normalize(&req.email);
    check_email(&state, &email)?;
    let Some(_user) = repo::user_by_email(&state.db, &email).await? else {
        return Ok(Json(json!({ "sent": true })));
    };
    rate_limit(&state, &format!("pwreset:{email}")).await?;
    let code = random_code();
    state
        .store
        .set_text(
            format!("v2:pwreset:{email}"),
            &code,
            state.cfg.codes.ttl * 1000,
        )
        .await?;
    let body = format!(
        "你的验证码是 {code}，{} 分钟内有效。\n\n如果这不是你本人的操作，请忽略此邮件。",
        state.cfg.codes.ttl / 60
    );
    crate::mail::send_for(&state, &email, "重置密码验证码", &body).await?;
    let mut value = json!({ "sent": true });
    if state.cfg.codes.dev_expose {
        value["code"] = json!(code);
    }
    Ok(Json(value))
}

/// `POST /v2/auth/password/reset`
pub async fn reset_password(
    State(state): State<SharedState>,
    AppJson(req): AppJson<ResetRequest>,
) -> Result<Json<Value>> {
    let email = normalize(&req.email);
    let user = repo::user_by_email(&state.db, &email)
        .await?
        .ok_or_else(|| ApiError::new(code::CODE_INVALID))?;

    let attempts = state
        .store
        .incr_with_ttl(format!("v2:pwreset:try:{email}"), 900_000)
        .await?;
    if attempts > 10 {
        return Err(ApiError::new(code::TOO_MANY_REQUESTS));
    }

    let expected = state
        .store
        .get_text(format!("v2:pwreset:{email}"))
        .await?
        .ok_or_else(|| ApiError::new(code::CODE_INVALID))?;
    if !constant_time_eq(&expected, req.code.trim()) {
        return Err(ApiError::new(code::CODE_INVALID));
    }

    let re = regex::Regex::new(&state.cfg.rules.password)
        .map_err(|e| ApiError::internal(format!("bad password pattern: {e}")))?;
    if !re.is_match(&req.password) {
        return Err(ApiError::new(code::PASSWORD_INVALID));
    }

    let hash = authn::hash_password(&req.password)?;
    repo::update_user_password(&state.db, user.id, &hash).await?;
    state.store.del_key(format!("v2:pwreset:{email}")).await?;
    // drop every browser session: a password reset logs everybody out, including the
    // access tokens still cached in Redis
    if let Ok(revoked) = crate::repo::revoke_other_sessions(&state.db, user.id, None).await {
        for sid in revoked {
            let _ = state
                .store
                .mark_session_revoked(&sid.to_string(), 24 * 60 * 60 * 1000)
                .await;
        }
    }
    let _ = repo::audit(
        &state.db,
        state.ids.next_long(),
        Some(user.id),
        "user.password_reset",
        Some("user"),
        Some(user.id),
        None,
        None,
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}

/// `POST /v2/auth/email/code` -- send a code to confirm a new address.
pub async fn request_email_code(
    State(state): State<SharedState>,
    principal: Principal,
    AppJson(req): AppJson<EmailRequest>,
) -> Result<Json<Value>> {
    let user = principal.require_user()?;
    let email = normalize(&req.email);
    check_email(&state, &email)?;
    if let Some(existing) = repo::user_by_email(&state.db, &email).await? {
        if existing.id != user.id {
            return Err(ApiError::new(code::EMAIL_EXISTS));
        }
    }
    rate_limit(&state, &format!("emailchange:{}", user.id)).await?;
    let code = random_code();
    let pending = PendingEmail {
        email: email.clone(),
        code: code.clone(),
    };
    state
        .store
        .set_text(
            format!("v2:emailchange:{}", user.id),
            &serde_json::to_string(&pending)?,
            state.cfg.codes.ttl * 1000,
        )
        .await?;
    let body = format!(
        "你的邮箱验证码是 {code}，{} 分钟内有效。\n\n如果这不是你本人的操作，请忽略此邮件。",
        state.cfg.codes.ttl / 60
    );
    crate::mail::send_for(&state, &email, "邮箱验证码", &body).await?;
    let mut value = json!({ "sent": true });
    if state.cfg.codes.dev_expose {
        value["code"] = json!(code);
    }
    Ok(Json(value))
}

/// `POST /v2/auth/email/verify`
pub async fn verify_email(
    State(state): State<SharedState>,
    principal: Principal,
    AppJson(req): AppJson<CodeRequest>,
) -> Result<Json<Value>> {
    let user = principal.require_user()?;
    let raw = state
        .store
        .get_text(format!("v2:emailchange:{}", user.id))
        .await?
        .ok_or_else(|| ApiError::new(code::CODE_INVALID))?;
    let pending: PendingEmail =
        serde_json::from_str(&raw).map_err(|_| ApiError::new(code::CODE_INVALID))?;
    if !constant_time_eq(&pending.code, req.code.trim()) {
        return Err(ApiError::new(code::CODE_INVALID));
    }
    sqlx::query("UPDATE users SET email = $2, email_verified = true WHERE id = $1")
        .bind(user.id)
        .bind(&pending.email)
        .execute(&state.db)
        .await?;
    state
        .store
        .del_key(format!("v2:emailchange:{}", user.id))
        .await?;
    let _ = repo::audit(
        &state.db,
        state.ids.next_long(),
        Some(user.id),
        "user.email_verified",
        Some("user"),
        Some(user.id),
        None,
        None,
    )
    .await;
    let updated = repo::user_by_id(&state.db, user.id)
        .await?
        .ok_or_else(|| ApiError::new(code::USER_NOT_FOUND))?;
    Ok(Json(serde_json::to_value(
        updated.to_user(None, principal.is_platform_admin),
    )?))
}
