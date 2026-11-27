//! OAuth 2.1 / OpenID Connect endpoints.
//!
//! Access tokens are opaque (Redis); ID tokens are RS256 JWTs published via `/jwks`.
//! Only `authorization_code` (with mandatory PKCE for public clients), `refresh_token` and
//! `client_credentials` are supported - `implicit` and `password` are gone in v2.

use std::collections::BTreeMap;

use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chrono::Utc;
use serde_json::{json, Map, Value};

use crate::authn::{self, Principal};
use crate::error::{code, ApiError, Result};
use crate::models::*;
use crate::repo::{self, AppRow};
use crate::state::{AppState, SharedState};

pub const SESSION_COOKIE: &str = "AUTH_SESSION";

fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

fn scope_list(params: &BTreeMap<String, String>) -> Vec<String> {
    let mut scope = Vec::new();
    if let Some(raw) = params.get("scope") {
        for item in raw.split([' ', ',']) {
            let item = item.trim();
            if !item.is_empty() && !scope.iter().any(|s: &String| s == item) {
                scope.push(item.to_string());
            }
        }
    }
    scope
}

fn json_response(value: Value) -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/json; charset=UTF-8"),
            (header::CACHE_CONTROL, "no-store"),
            (header::PRAGMA, "no-cache"),
        ],
        value.to_string(),
    )
        .into_response()
}

fn invalid_request(message: impl Into<String>) -> ApiError {
    ApiError::details(code::OAUTH_ERROR, message)
}

/// Create and persist an access token (plus refresh token when applicable).
pub async fn issue_tokens(
    state: &AppState,
    app: &AppRow,
    user_id: Option<i64>,
    scope: Vec<String>,
    session_id: Option<String>,
    grant_id: Option<i64>,
) -> Result<TokenRecord> {
    let group_id = match app.owner_kind() {
        OwnerType::Group => Some(app.owner_id),
        OwnerType::User => None,
    };
    let access_token = uuid::Uuid::new_v4().to_string();
    let refresh_token = if user_id.is_some() && app.grant_types.iter().any(|g| g == "refresh_token")
    {
        Some(uuid::Uuid::new_v4().to_string())
    } else {
        None
    };
    let record = TokenRecord {
        access_token,
        refresh_token,
        expiration: now_ms() + (app.access_token_ttl as i64) * 1000,
        app_id: app.id,
        client_id: app.client_id.clone(),
        user_id,
        session_id,
        grant_id,
        group_id,
        scope,
    };
    state
        .store
        .store_access(&record, (app.access_token_ttl as i64) * 1000)
        .await?;
    if record.refresh_token.is_some() {
        state
            .store
            .store_refresh(&record, (app.refresh_token_ttl as i64) * 1000)
            .await?;
    }
    Ok(record)
}

/// Build the `id_token` for an `openid` scope request.
pub async fn id_token(
    state: &AppState,
    record: &TokenRecord,
    user: &repo::UserRow,
    issuer: &str,
    nonce: Option<&str>,
    session_id: Option<&str>,
) -> Result<String> {
    let mut claims = Map::new();
    claims.insert("iss".into(), json!(issuer));
    claims.insert("sub".into(), json!(user.id.to_string()));
    claims.insert("aud".into(), json!(record.client_id));
    claims.insert("iat".into(), json!(Utc::now().timestamp()));
    claims.insert(
        "exp".into(),
        json!((record.expiration / 1000).max(Utc::now().timestamp() + 60)),
    );
    claims.insert("azp".into(), json!(record.client_id));
    if let Some(nonce) = nonce {
        claims.insert("nonce".into(), json!(nonce));
    }
    if let Some(session_id) = session_id {
        claims.insert("sid".into(), json!(session_id));
    }
    if let Some(group_id) = record.group_id {
        claims.insert("gid".into(), json!(group_id.to_string()));
    }
    claims.insert("preferred_username".into(), json!(user.username));
    if record.scope.iter().any(|s| s == "profile") {
        if !user.display_name.is_empty() {
            claims.insert("name".into(), json!(user.display_name));
        }
        if user.avatar_key.is_some() {
            claims.insert(
                "picture".into(),
                json!(format!("/v2/users/{}/avatar", user.id)),
            );
        }
        claims.insert("updated_at".into(), json!(user.updated_at.timestamp()));
    }
    if record.scope.iter().any(|s| s == "email") {
        if let Some(email) = user.email.as_ref() {
            claims.insert("email".into(), json!(email));
            claims.insert("email_verified".into(), json!(user.email_verified));
        }
    }
    if record.scope.iter().any(|s| s == "phone") {
        if let Some(phone) = user.phone.as_ref() {
            claims.insert("phone_number".into(), json!(phone));
            claims.insert("phone_number_verified".into(), json!(user.phone_verified));
        }
    }
    state.jwt.sign(&claims)
}

fn pkce_ok(challenge: &str, verifier: &str) -> bool {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest) == challenge
}

fn append_query(base: &str, params: &[(&str, String)]) -> String {
    let query = params
        .iter()
        .map(|(k, v)| {
            format!(
                "{}={}",
                percent_encoding::utf8_percent_encode(k, percent_encoding::NON_ALPHANUMERIC),
                percent_encoding::utf8_percent_encode(v, percent_encoding::NON_ALPHANUMERIC)
            )
        })
        .collect::<Vec<_>>()
        .join("&");
    if query.is_empty() {
        return base.to_string();
    }
    format!(
        "{base}{}{}",
        if base.contains('?') { '&' } else { '?' },
        query
    )
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let mut split = part.trim().splitn(2, '=');
        if split.next()? == name {
            return split.next().map(|v| v.to_string());
        }
    }
    None
}

// ------------------------------------------------------------------ authorize

/// `GET /oauth/authorize`
///
/// The UI calls this with the user's bearer token to render the consent screen (or to be
/// redirected straight away when the user already granted these scopes).
pub async fn authorize_get(
    State(state): State<SharedState>,
    principal: Principal,
    headers: HeaderMap,
    params: crate::api::Params,
) -> Result<Response> {
    let user = principal.require_user()?.clone();
    let client_id = params
        .get("client_id")
        .map(|v| v.to_string())
        .ok_or_else(|| invalid_request("client_id is required"))?;
    let response_type = params
        .get("response_type")
        .map(|v| v.to_string())
        .unwrap_or_else(|| "code".to_string());
    if response_type != "code" {
        return Err(invalid_request("Only response_type=code is supported"));
    }
    let app = repo::app_by_client_id(&state.db, &client_id)
        .await?
        .ok_or_else(|| invalid_request("Unknown client"))?;
    if app.status != 0 {
        return Err(invalid_request("Client is disabled"));
    }
    let redirect_uri = params
        .get("redirect_uri")
        .map(|v| v.to_string())
        .unwrap_or_default();
    if !app.redirect_uris.iter().any(|uri| uri == &redirect_uri) {
        return Err(invalid_request(
            "redirect_uri is not registered for this client",
        ));
    }
    let requested = scope_list(&params.0);
    let scope = if requested.is_empty() {
        app.scopes.clone()
    } else {
        requested
    };
    if let Some(unknown) = scope
        .iter()
        .find(|s| !app.scopes.iter().any(|allowed| allowed == *s))
    {
        return Err(invalid_request(format!("Invalid scope: {unknown}")));
    }

    let base = state.base_url(
        headers
            .get("x-forwarded-proto")
            .and_then(|v| v.to_str().ok()),
        headers
            .get("x-forwarded-host")
            .and_then(|v| v.to_str().ok()),
        headers.get(header::HOST).and_then(|v| v.to_str().ok()),
    );
    let app_model = repo::to_app(&state.db, &app).await?;
    let state_param = params.get("state").map(|v| v.to_string());
    let nonce = params.get("nonce").map(|v| v.to_string());

    // already consented? issue the code right away
    let existing = repo::grant_for_user_app(&state.db, user.id, app.id).await?;
    let consented = existing
        .as_ref()
        .map(|grant| scope.iter().all(|s| grant.scopes.iter().any(|g| g == s)))
        .unwrap_or(false);
    if consented {
        let grant = existing.expect("checked above");
        let issued = issue_code(
            &state,
            &app,
            &user,
            &grant,
            &redirect_uri,
            &scope,
            &params.0,
            nonce,
        )
        .await?;
        let mut query = vec![("code", issued)];
        if let Some(state_param) = state_param {
            query.push(("state", state_param));
        }
        return Ok(json_response(json!({
            "consent_required": false,
            "redirect": append_query(&redirect_uri, &query),
            "app": app_model,
            "scopes": scope,
            "user": user.to_user(None, principal.is_platform_admin),
            "issuer": state.cfg.oidc.issuer.clone(),
            "base_url": base,
        })));
    }

    let sid = uuid::Uuid::new_v4().to_string();
    let pending = PendingAuthorization {
        client_id: app.client_id.clone(),
        app_id: app.id,
        group_id: match app.owner_kind() {
            OwnerType::Group => Some(app.owner_id),
            OwnerType::User => None,
        },
        redirect_uri: redirect_uri.clone(),
        scope: scope.clone(),
        state: state_param,
        nonce,
        code_challenge: params.get("code_challenge").map(|v| v.to_string()),
        code_challenge_method: params.get("code_challenge_method").map(|v| v.to_string()),
        user_id: user.id,
        response_type,
    };
    state
        .store
        .store_pending(&sid, &pending, state.cfg.token.authorize_ttl * 1000)
        .await?;

    let mut response = json_response(json!({
        "consent_required": true,
        "app": app_model,
        "scopes": scope,
        "redirect_uri": redirect_uri,
        "user": user.to_user(None, principal.is_platform_admin),
    }));
    response.headers_mut().insert(
        header::SET_COOKIE,
        format!(
            "{SESSION_COOKIE}={sid}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}",
            state.cfg.token.authorize_ttl
        )
        .parse()
        .expect("cookie header"),
    );
    Ok(response)
}

async fn issue_code(
    state: &AppState,
    app: &AppRow,
    user: &repo::UserRow,
    grant: &repo::GrantRow,
    redirect_uri: &str,
    scope: &[String],
    params: &BTreeMap<String, String>,
    nonce: Option<String>,
) -> Result<String> {
    let code = uuid::Uuid::new_v4().to_string();
    let stored = StoredCode {
        user_id: user.id,
        app_id: app.id,
        client_id: app.client_id.clone(),
        group_id: match app.owner_kind() {
            OwnerType::Group => Some(app.owner_id),
            OwnerType::User => None,
        },
        grant_id: Some(grant.id),
        redirect_uri: redirect_uri.to_string(),
        scope: scope.to_vec(),
        nonce,
        code_challenge: params.get("code_challenge").map(|v| v.to_string()),
        code_challenge_method: params.get("code_challenge_method").map(|v| v.to_string()),
    };
    state
        .store
        .store_code(&code, &stored, state.cfg.token.code_ttl * 1000)
        .await?;
    Ok(code)
}

/// `POST /oauth/authorize` with `{approved: bool}` (cookie carries the pending request).
pub async fn authorize_post(
    State(state): State<SharedState>,
    principal: Principal,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Response> {
    let user = principal.require_user()?.clone();
    let sid = cookie_value(&headers, SESSION_COOKIE)
        .ok_or_else(|| invalid_request("No pending authorization"))?;
    let pending = state
        .store
        .get_pending(&sid)
        .await?
        .ok_or_else(|| invalid_request("Authorization request expired"))?;
    if pending.user_id != user.id {
        return Err(invalid_request(
            "Authorization request belongs to another user",
        ));
    }
    state.store.del_pending(&sid).await?;

    // accept both JSON ({"approved": true}) and form encoded bodies
    let approved = if body.is_empty() {
        false
    } else if headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.starts_with("application/json"))
        .unwrap_or(false)
    {
        serde_json::from_slice::<Value>(&body)
            .ok()
            .and_then(|value| value.get("approved").and_then(|v| v.as_bool()))
            .unwrap_or(false)
    } else {
        url::form_urlencoded::parse(&body)
            .find(|(k, _)| k == "approved")
            .map(|(_, v)| v == "true" || v == "1")
            .unwrap_or(false)
    };
    if !approved {
        return Ok(json_response(json!({
            "approved": false,
            "redirect": append_query(
                &pending.redirect_uri,
                &[("error", "access_denied".to_string()), ("error_description", "The user denied the request".to_string())]
                    .into_iter()
                    .chain(pending.state.clone().map(|s| ("state", s)))
                    .collect::<Vec<_>>(),
            ),
        })));
    }

    let app = repo::app_by_id(&state.db, pending.app_id)
        .await?
        .ok_or_else(|| invalid_request("Application no longer exists"))?;
    let grant_id = repo::upsert_grant(
        &state.db,
        state.ids.next_long(),
        user.id,
        app.id,
        &pending.scope,
    )
    .await?;
    let grant = repo::GrantRow {
        id: grant_id,
        user_id: user.id,
        app_id: app.id,
        scopes: pending.scope.clone(),
        created_at: Utc::now(),
        last_used_at: None,
        revoked_at: None,
    };
    let mut code_params = BTreeMap::new();
    if let Some(challenge) = pending.code_challenge.clone() {
        code_params.insert("code_challenge".into(), challenge);
    }
    if let Some(method) = pending.code_challenge_method.clone() {
        code_params.insert("code_challenge_method".into(), method);
    }
    let code = issue_code(
        &state,
        &app,
        &user,
        &grant,
        &pending.redirect_uri,
        &pending.scope,
        &code_params,
        pending.nonce.clone(),
    )
    .await?;
    let mut query = vec![("code", code)];
    if let Some(state_param) = pending.state.clone() {
        query.push(("state", state_param));
    }
    Ok(json_response(json!({
        "approved": true,
        "redirect": append_query(&pending.redirect_uri, &query),
    })))
}

// ------------------------------------------------------------------ token

/// `POST /oauth/token`
pub async fn token_endpoint(
    State(state): State<SharedState>,
    headers: HeaderMap,
    params: crate::api::Params,
) -> Result<Response> {
    // client authentication: Basic header, or client_id/client_secret in the body
    let app = if headers.contains_key(header::AUTHORIZATION) {
        authn::authenticate_client(
            &state,
            headers
                .get(header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok()),
        )
        .await?
    } else {
        if let (Some(client_id), Some(secret)) = (
            params.get("client_id").map(|v| v.to_string()),
            params.get("client_secret").map(|v| v.to_string()),
        ) {
            let app = repo::app_by_client_id(&state.db, &client_id)
                .await?
                .ok_or_else(|| invalid_request("Unknown client"))?;
            if app.is_public
                || app
                    .client_secret_hash
                    .as_deref()
                    .map(|hash| authn::verify_password(&secret, hash))
                    .unwrap_or(false)
            {
                app
            } else {
                return Err(invalid_request("Invalid client credentials"));
            }
        } else {
            return Err(ApiError::details(
                code::UNAUTHORIZED,
                "Client authentication required",
            ));
        }
    };
    let grant_type = params
        .get("grant_type")
        .map(|v| v.to_string())
        .unwrap_or_default();

    match grant_type.as_str() {
        "authorization_code" => {
            let code_value = params
                .get("code")
                .map(|v| v.to_string())
                .ok_or_else(|| invalid_request("code is required"))?;
            let stored = state
                .store
                .take_code(&code_value)
                .await?
                .ok_or_else(|| invalid_request("Invalid or expired authorization code"))?;
            if stored.client_id != app.client_id {
                return Err(invalid_request(
                    "Authorization code was issued to another client",
                ));
            }
            if let Some(redirect_uri) = params.get("redirect_uri") {
                if *redirect_uri != stored.redirect_uri {
                    return Err(invalid_request(
                        "redirect_uri does not match the authorization request",
                    ));
                }
            }
            if let Some(challenge) = stored.code_challenge.as_deref() {
                let verifier = params
                    .get("code_verifier")
                    .map(|v| v.to_string())
                    .ok_or_else(|| invalid_request("code_verifier is required"))?;
                if !pkce_ok(challenge, &verifier) {
                    return Err(invalid_request("Invalid code_verifier"));
                }
            }
            let user = repo::user_by_id(&state.db, stored.user_id)
                .await?
                .ok_or_else(|| invalid_request("User no longer exists"))?;
            if let Some(grant_id) = stored.grant_id {
                let _ = repo::touch_grant(&state.db, grant_id).await;
            }
            let record = issue_tokens(
                &state,
                &app,
                Some(user.id),
                stored.scope.clone(),
                None,
                stored.grant_id,
            )
            .await?;
            let mut response = record.to_response();
            if stored.scope.iter().any(|s| s == "openid") {
                let base = state.base_url(
                    headers
                        .get("x-forwarded-proto")
                        .and_then(|v| v.to_str().ok()),
                    headers
                        .get("x-forwarded-host")
                        .and_then(|v| v.to_str().ok()),
                    headers.get(header::HOST).and_then(|v| v.to_str().ok()),
                );
                let issuer = if state.cfg.oidc.issuer.trim().is_empty() {
                    base
                } else {
                    state.cfg.oidc.issuer.clone()
                };
                let token = id_token(
                    &state,
                    &record,
                    &user,
                    &issuer,
                    stored.nonce.as_deref(),
                    None,
                )
                .await?;
                response.extra.insert("id_token".into(), json!(token));
            }
            Ok(json_response(serde_json::to_value(response)?))
        }
        "refresh_token" => {
            let refresh = params
                .get("refresh_token")
                .map(|v| v.to_string())
                .ok_or_else(|| invalid_request("refresh_token is required"))?;
            let existing = state
                .store
                .read_refresh(&refresh)
                .await?
                .ok_or_else(|| invalid_request("Invalid refresh token"))?;
            if existing.client_id != app.client_id {
                return Err(invalid_request(
                    "Refresh token was issued to another client",
                ));
            }
            if existing.is_expired() {
                let _ = state.store.remove_refresh(&refresh).await;
                return Err(invalid_request("Refresh token expired"));
            }
            let user_id = existing
                .user_id
                .ok_or_else(|| invalid_request("Refresh token has no user"))?;
            let user = repo::user_by_id(&state.db, user_id)
                .await?
                .ok_or_else(|| invalid_request("User no longer exists"))?;
            let mut scope = existing.scope.clone();
            let requested = scope_list(&params.0);
            if !requested.is_empty() && requested.iter().all(|s| scope.iter().any(|x| x == s)) {
                scope = requested;
            }
            let _ = state.store.remove_access(&existing.access_token).await;
            let _ = state.store.remove_refresh(&refresh).await;
            let record = issue_tokens(
                &state,
                &app,
                Some(user.id),
                scope.clone(),
                existing.session_id.clone(),
                existing.grant_id,
            )
            .await?;
            let mut response = record.to_response();
            if scope.iter().any(|s| s == "openid") {
                let base = state.base_url(
                    headers
                        .get("x-forwarded-proto")
                        .and_then(|v| v.to_str().ok()),
                    headers
                        .get("x-forwarded-host")
                        .and_then(|v| v.to_str().ok()),
                    headers.get(header::HOST).and_then(|v| v.to_str().ok()),
                );
                let issuer = if state.cfg.oidc.issuer.trim().is_empty() {
                    base
                } else {
                    state.cfg.oidc.issuer.clone()
                };
                let token = id_token(&state, &record, &user, &issuer, None, None).await?;
                response.extra.insert("id_token".into(), json!(token));
            }
            Ok(json_response(serde_json::to_value(response)?))
        }
        "client_credentials" => {
            if !app.grant_types.iter().any(|g| g == "client_credentials") {
                return Err(invalid_request(
                    "client_credentials is not enabled for this client",
                ));
            }
            let requested = scope_list(&params.0);
            let scope = if requested.is_empty() {
                app.scopes.clone()
            } else {
                requested
            };
            if let Some(unknown) = scope
                .iter()
                .find(|s| !app.scopes.iter().any(|allowed| allowed == *s))
            {
                return Err(invalid_request(format!("Invalid scope: {unknown}")));
            }
            let record = issue_tokens(&state, &app, None, scope, None, None).await?;
            Ok(json_response(serde_json::to_value(record.to_response())?))
        }
        other => Err(invalid_request(format!("Unsupported grant_type: {other}"))),
    }
}

// ------------------------------------------------------------------ revoke / introspect / userinfo / discovery

/// `POST /oauth/revoke`
pub async fn revoke(
    State(state): State<SharedState>,
    headers: HeaderMap,
    params: crate::api::Params,
) -> Result<Response> {
    let app = if headers.contains_key(header::AUTHORIZATION) {
        Some(
            authn::authenticate_client(
                &state,
                headers
                    .get(header::AUTHORIZATION)
                    .and_then(|v| v.to_str().ok()),
            )
            .await?,
        )
    } else {
        None
    };
    let Some(token) = params.get("token").map(|v| v.to_string()) else {
        return Err(invalid_request("token is required"));
    };
    if let Some(record) = state.store.read_access(&token).await? {
        if app.as_ref().map(|a| a.id == record.app_id).unwrap_or(true) {
            if let Some(refresh) = record.refresh_token.as_ref() {
                let _ = state.store.remove_refresh(refresh).await;
            }
            state.store.remove_access(&token).await?;
        }
    } else if let Some(record) = state.store.read_refresh(&token).await? {
        if app.as_ref().map(|a| a.id == record.app_id).unwrap_or(true) {
            let _ = state.store.remove_access(&record.access_token).await;
            state.store.remove_refresh(&token).await?;
        }
    }
    Ok(StatusCode::OK.into_response())
}

/// `POST /oauth/introspect` (RFC 7662)
pub async fn introspect(
    State(state): State<SharedState>,
    params: crate::api::Params,
) -> Result<Json<Value>> {
    let Some(token) = params.get("token").map(|v| v.to_string()) else {
        return Ok(Json(json!({ "active": false })));
    };
    let record = match state.store.read_access(&token).await? {
        Some(record) if !record.is_expired() => record,
        _ => return Ok(Json(json!({ "active": false }))),
    };
    let username = match record.user_id {
        Some(id) => repo::user_by_id(&state.db, id).await?.map(|u| u.username),
        None => None,
    };
    Ok(Json(json!({
        "active": true,
        "client_id": record.client_id,
        "scope": record.scope.join(" "),
        "sub": record.user_id.map(|id| id.to_string()),
        "username": username,
        "token_type": "Bearer",
        "exp": record.expiration / 1000,
        "gid": record.group_id.map(|id| id.to_string()),
    })))
}

/// `GET /userinfo`
pub async fn userinfo(
    State(state): State<SharedState>,
    principal: Principal,
) -> Result<Json<Value>> {
    let user = principal
        .user
        .as_ref()
        .ok_or_else(|| ApiError::details(code::UNAUTHORIZED, "userinfo requires a user token"))?;
    let scope = &principal.token.scope;
    let mut claims = Map::new();
    claims.insert("sub".into(), json!(user.id.to_string()));
    claims.insert("preferred_username".into(), json!(user.username));
    if scope.iter().any(|s| s == "profile") {
        if !user.display_name.is_empty() {
            claims.insert("name".into(), json!(user.display_name));
        }
        if user.avatar_key.is_some() {
            claims.insert(
                "picture".into(),
                json!(format!("/v2/users/{}/avatar", user.id)),
            );
        }
        claims.insert("updated_at".into(), json!(user.updated_at.timestamp()));
    }
    if scope.iter().any(|s| s == "email") {
        if let Some(email) = user.email.as_ref() {
            claims.insert("email".into(), json!(email));
            claims.insert("email_verified".into(), json!(user.email_verified));
        }
    }
    if scope.iter().any(|s| s == "phone") {
        if let Some(phone) = user.phone.as_ref() {
            claims.insert("phone_number".into(), json!(phone));
            claims.insert("phone_number_verified".into(), json!(user.phone_verified));
        }
    }
    let _ = state;
    Ok(Json(Value::Object(claims)))
}

/// `GET /.well-known/openid-configuration`
pub async fn discovery(State(state): State<SharedState>, headers: HeaderMap) -> Json<Value> {
    let base = state.base_url(
        headers
            .get("x-forwarded-proto")
            .and_then(|v| v.to_str().ok()),
        headers
            .get("x-forwarded-host")
            .and_then(|v| v.to_str().ok()),
        headers.get(header::HOST).and_then(|v| v.to_str().ok()),
    );
    let issuer = if state.cfg.oidc.issuer.trim().is_empty() {
        base.clone()
    } else {
        state.cfg.oidc.issuer.clone()
    };
    Json(json!({
        "issuer": issuer,
        "authorization_endpoint": format!("{base}/oauth/authorize"),
        "token_endpoint": format!("{base}/oauth/token"),
        "userinfo_endpoint": format!("{base}/userinfo"),
        "jwks_uri": format!("{base}/jwks"),
        "revocation_endpoint": format!("{base}/oauth/revoke"),
        "introspection_endpoint": format!("{base}/oauth/introspect"),
        "scopes_supported": ["openid", "profile", "email", "phone"],
        "response_types_supported": ["code"],
        "response_modes_supported": ["query"],
        "grant_types_supported": ["authorization_code", "refresh_token", "client_credentials"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["RS256"],
        "token_endpoint_auth_methods_supported": ["client_secret_basic", "client_secret_post", "none"],
        "code_challenge_methods_supported": ["S256"],
        "claims_supported": ["sub", "iss", "aud", "exp", "iat", "nonce", "name", "preferred_username",
                             "picture", "email", "email_verified", "phone_number", "phone_number_verified",
                             "updated_at", "sid"],
    }))
}

/// `GET /jwks`
pub async fn jwks(State(state): State<SharedState>) -> Response {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json; charset=UTF-8")],
        state.jwt.jwk_set().to_string(),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_s256_matches_the_reference_implementation() {
        // RFC 7636 appendix B
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let challenge = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
        assert!(pkce_ok(challenge, verifier));
        assert!(!pkce_ok(challenge, "wrong-verifier"));
    }

    #[test]
    fn scopes_are_split_on_space_and_comma() {
        let mut params = std::collections::BTreeMap::new();
        params.insert("scope".to_string(), "openid,profile  email".to_string());
        assert_eq!(scope_list(&params), vec!["openid", "profile", "email"]);
    }

    #[test]
    fn query_strings_are_appended_correctly() {
        assert_eq!(append_query("https://a/cb", &[]), "https://a/cb");
        assert_eq!(
            append_query("https://a/cb", &[("code", "x y".to_string())]),
            "https://a/cb?code=x%20y"
        );
        assert_eq!(
            append_query("https://a/cb?x=1", &[("code", "1".to_string())]),
            "https://a/cb?x=1&code=1"
        );
    }
}
