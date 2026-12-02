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

/// Returns the first requested resource the caller may not obtain a token for.
async fn resource_denied(
    state: &AppState,
    user_id: Option<i64>,
    resources: &[String],
) -> Result<Option<String>> {
    if resources.is_empty() {
        return Ok(None);
    }
    if let Some(uid) = user_id {
        if repo::is_platform_admin(&state.db, uid).await.unwrap_or(false) {
            return Ok(None);
        }
    }
    for resource in resources {
        let Some(group_id) = repo::resource_group(&state.db, resource).await? else {
            continue;
        };
        match user_id {
            Some(uid) => {
                if repo::group_role(&state.db, group_id, uid).await?.is_none() {
                    return Ok(Some(resource.clone()));
                }
            }
            None => return Ok(Some(resource.clone())),
        }
    }
    Ok(None)
}

fn issuer_of(state: &AppState) -> String {
    let issuer = state.cfg.oidc.issuer.trim();
    if !issuer.is_empty() {
        return issuer.to_string();
    }
    state.cfg.server.public_url.trim_end_matches('/').to_string()
}

/// Validate and collect RFC 8707 `resource` indicators from a request.
fn resource_list(params: &std::collections::BTreeMap<String, String>) -> Result<Vec<String>> {
    let Some(value) = params.get("resource") else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    if value.trim().is_empty() {
        return Ok(out);
    }
    for part in value.split_whitespace() {
        let parsed = url::Url::parse(part)
            .map_err(|_| invalid_request(format!("invalid resource indicator: {part}")))?;
        let local_host = matches!(parsed.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
        if (parsed.scheme() != "https" && !(parsed.scheme() == "http" && local_host))
            || parsed.fragment().is_some()
        {
            return Err(invalid_request(format!(
                "resource indicator must be an https URL (http only for localhost): {part}"
            )));
        }
        if out.len() >= 5 {
            return Err(invalid_request("at most 5 resource indicators are supported"));
        }
        if !out.iter().any(|item| item == part) {
            out.push(part.to_string());
        }
    }
    Ok(out)
}

/// Create and persist an access token (plus refresh token when applicable).
pub async fn issue_tokens(
    state: &AppState,
    app: &AppRow,
    user_id: Option<i64>,
    scope: Vec<String>,
    session_id: Option<String>,
    grant_id: Option<i64>,
    resources: Vec<String>,
) -> Result<TokenRecord> {
    let group_id = match app.owner_kind() {
        OwnerType::Group => Some(app.owner_id),
        OwnerType::User => None,
    };
    // ensure the token belongs to a session, so RP-initiated logout and session revocation
    // can reach it (the authorization code flow has no interactive session otherwise)
    let session_id = match (user_id, session_id) {
        (Some(uid), None) => {
            let sid = uuid::Uuid::new_v4();
            if repo::insert_session(&state.db, sid, uid, &app.client_id, None, None)
                .await
                .is_ok()
            {
                Some(sid.to_string())
            } else {
                None
            }
        }
        (_, existing) => existing,
    };
    let jwt_access = app
        .additional_information
        .get("jwt_access_tokens")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let access_token = if jwt_access {
        let subject = match user_id {
            Some(id) => match repo::user_by_id(&state.db, id).await? {
                Some(user) => user.username,
                None => id.to_string(),
            },
            None => app.client_id.clone(),
        };
        let mut claims = Map::new();
        claims.insert("iss".into(), json!(issuer_of(state)));
        claims.insert("sub".into(), json!(subject));
        let audience = match resources.len() {
            0 => json!(app.client_id),
            1 => json!(resources[0]),
            _ => json!(resources),
        };
        claims.insert("aud".into(), audience);
        claims.insert("client_id".into(), json!(app.client_id));
        claims.insert("scope".into(), json!(scope.join(" ")));
        let issued = Utc::now().timestamp();
        claims.insert("iat".into(), json!(issued));
        claims.insert("exp".into(), json!(issued + app.access_token_ttl as i64));
        claims.insert("jti".into(), json!(uuid::Uuid::new_v4().to_string()));
        if let Some(sid) = session_id.as_ref() {
            claims.insert("sid".into(), json!(sid));
        }
        if let Some(gid) = group_id {
            claims.insert("gid".into(), json!(gid));
        }
        state.jwt.sign(&claims)?
    } else {
        uuid::Uuid::new_v4().to_string()
    };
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
        auth_time: Utc::now().timestamp(),
        scope,
        resources,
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
#[allow(clippy::too_many_arguments)]
pub async fn id_token(
    state: &AppState,
    record: &TokenRecord,
    user: &repo::UserRow,
    issuer: &str,
    nonce: Option<&str>,
    session_id: Option<&str>,
    auth_time: i64,
    code: Option<&str>,
) -> Result<String> {
    let mut claims = Map::new();
    claims.insert("iss".into(), json!(issuer));
    // OIDC Core 5.3.2: the subject in the id_token must match the one in userinfo. v1 used the
    // numeric id here and the username in userinfo; clients such as OneDev reject that, so both
    // now carry the username (Rancher already maps its principals from the userinfo subject).
    claims.insert("sub".into(), json!(user.username));
    claims.insert("aud".into(), json!(record.client_id));
    claims.insert("iat".into(), json!(Utc::now().timestamp()));
    claims.insert(
        "exp".into(),
        json!((record.expiration / 1000).max(Utc::now().timestamp() + 60)),
    );
    claims.insert("azp".into(), json!(record.client_id));
    claims.insert("auth_time".into(), json!(auth_time));
    // OIDC Core 3.1.3.6: include the token hashes so clients can detect substitution
    claims.insert(
        "at_hash".into(),
        json!(left_half_hash(&record.access_token)),
    );
    if let Some(code) = code {
        claims.insert("c_hash".into(), json!(left_half_hash(code)));
    }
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

/// Left-most half of the SHA-256 hash, base64url encoded (OIDC `at_hash` / `c_hash`).
fn left_half_hash(value: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(value.as_bytes());
    URL_SAFE_NO_PAD.encode(&digest[..16])
}

/// Browser flow: the API has no bearer token, so send the browser to the console, which will
/// sign the user in and render the consent screen.
fn console_authorize_redirect(console_url: &str, params: &BTreeMap<String, String>) -> Response {
    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
    for (key, value) in params {
        serializer.append_pair(key, value);
    }
    let query = serializer.finish();
    let base = console_url.trim_end_matches('/');
    let location = if query.is_empty() {
        format!("{base}/authorize")
    } else {
        format!("{base}/authorize?{query}")
    };
    (StatusCode::FOUND, [(header::LOCATION, location)]).into_response()
}

fn error_or_json(
    app_state: &AppState,
    json_mode: bool,
    redirect_uri: &str,
    error: &str,
    description: &str,
    state: Option<&str>,
) -> Response {
    let mut params = vec![
        ("error", error.to_string()),
        ("error_description", description.to_string()),
        ("iss", issuer_of(app_state)),
    ];
    if let Some(state) = state {
        params.push(("state", state.to_string()));
    }
    if json_mode {
        return json_response(json!({ "redirect": append_query(redirect_uri, &params) }));
    }
    error_redirect(redirect_uri, error, description, state, &issuer_of(app_state))
}

fn authorize_or_json(
    json_mode: bool,
    redirect_uri: &str,
    response_mode: &str,
    params: &[(&str, String)],
) -> Response {
    if json_mode {
        return json_response(json!({ "redirect": append_query(redirect_uri, params) }));
    }
    authorize_response(redirect_uri, response_mode, params)
}

fn error_redirect(
    redirect_uri: &str,
    error: &str,
    description: &str,
    state: Option<&str>,
    issuer: &str,
) -> Response {
    let mut params = vec![
        ("error", error.to_string()),
        ("error_description", description.to_string()),
        ("iss", issuer.to_string()),
    ];
    if let Some(state) = state {
        params.push(("state", state.to_string()));
    }
    redirect_to(redirect_uri, &params)
}

fn redirect_to(redirect_uri: &str, params: &[(&str, String)]) -> Response {
    let location = append_query(redirect_uri, params);
    (StatusCode::FOUND, [(header::LOCATION, location)]).into_response()
}

/// OIDC `form_post` response mode: an auto-submitting HTML form.
fn form_post_response(action: &str, params: &[(&str, String)]) -> Response {
    let mut fields = String::new();
    for (key, value) in params {
        let key = key.replace('"', "&quot;");
        let value = value
            .replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('<', "&lt;");
        fields.push_str(&format!(
            r#"<input type="hidden" name="{key}" value="{value}"/>"#
        ));
    }
    let action = action.replace('&', "&amp;").replace('"', "&quot;");
    let html = format!(
        r##"<!DOCTYPE html><html><head><meta charset="utf-8"><title>Continue</title></head>
<body onload="document.forms[0].submit()">
<form method="post" action="{action}">{fields}<noscript><button type="submit">Continue</button></noscript></form>
</body></html>"##
    );
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        html,
    )
        .into_response()
}

/// Deliver the authorization response according to `response_mode`.
fn authorize_response(
    redirect_uri: &str,
    response_mode: &str,
    params: &[(&str, String)],
) -> Response {
    if response_mode == "form_post" {
        form_post_response(redirect_uri, params)
    } else {
        redirect_to(redirect_uri, params)
    }
}

fn pkce_ok(challenge: &str, verifier: &str) -> bool {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest) == challenge
}

fn append_query(base: &str, params: &[(&str, String)]) -> String {
    if params.is_empty() {
        return base.to_string();
    }
    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
    for (key, value) in params {
        serializer.append_pair(key, value);
    }
    let query = serializer.finish();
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
/// `GET /oauth/authorize`
///
/// The console calls this with the user's bearer token: it either returns an authorization
/// code redirect right away (the scopes were granted before) or answers with
/// `consent_required` so the UI can render the consent screen.
pub async fn authorize_get(
    State(state): State<SharedState>,
    principal: crate::authn::OptionalPrincipal,
    _headers: HeaderMap,
    params: crate::api::Params,
) -> Result<Response> {
    let Some(principal) = principal.0 else {
        let console = state.cfg.server.console_url.trim();
        if console.is_empty() {
            return Err(ApiError::unauthenticated("Missing bearer token"));
        }
        return Ok(console_authorize_redirect(console, &params.0));
    };
    let json_mode = params
        .get("json")
        .map(|value| value == "1" || value == "true")
        .unwrap_or(false);
    let user = principal.require_user()?.clone();
    let state_param = params.get("state").map(|v| v.to_string());
    let resources = resource_list(&params.0)?;

    let client_id = match params.get("client_id") {
        Some(value) if !value.is_empty() => value.to_string(),
        _ => return Err(invalid_request("client_id is required")),
    };
    // until the client and its redirect_uri are validated we must not redirect anywhere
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
    // Applications may be restricted to the members of their owning organization
    // (`additional_information.members_only`, set by dynamic registration).
    let members_only = app
        .additional_information
        .get("members_only")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    if members_only && !principal.is_platform_admin {
        let allowed = match app.owner_kind() {
            OwnerType::Group => repo::group_role(&state.db, app.owner_id, user.id)
                .await?
                .is_some(),
            OwnerType::User => app.owner_id == user.id,
        };
        if !allowed {
            return Ok(error_or_json(
                &state,
                json_mode,
                &redirect_uri,
                "access_denied",
                "you are not a member of this application's organization",
                state_param.as_deref(),
            ));
        }
    }

    if let Some(resource) = resource_denied(&state, Some(user.id), &resources).await? {
        let message = format!(
            "you are not a member of the organization that owns {resource}"
        );
        return Ok(error_or_json(
            &state,
            json_mode,
            &redirect_uri,
            "access_denied",
            &message,
            state_param.as_deref(),
        ));
    }

    let response_mode = match params.get("response_mode") {
        None | Some("query") => "query".to_string(),
        Some("form_post") => "form_post".to_string(),
        Some(_) => {
            return Ok(error_or_json(&state, json_mode, 
                &redirect_uri,
                "invalid_request",
                "response_mode must be query or form_post",
                state_param.as_deref(),
            ))
        }
    };

    let response_type = params
        .get("response_type")
        .map(|v| v.to_string())
        .unwrap_or_else(|| "code".into());
    if response_type != "code" {
        return Ok(error_or_json(&state, json_mode, 
            &redirect_uri,
            "unsupported_response_type",
            "only response_type=code is supported",
            state_param.as_deref(),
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
        return Ok(error_or_json(&state, json_mode, 
            &redirect_uri,
            "invalid_scope",
            &format!("unknown scope: {unknown}"),
            state_param.as_deref(),
        ));
    }

    // OAuth 2.1: public clients must use PKCE, and only S256 is accepted
    let code_challenge = params.get("code_challenge").map(|value| value.to_string());
    let code_challenge_method = params
        .get("code_challenge_method")
        .unwrap_or("S256")
        .to_string();
    if app.is_public && code_challenge.is_none() {
        return Ok(error_or_json(&state, json_mode, 
            &redirect_uri,
            "invalid_request",
            "PKCE is required for public clients",
            state_param.as_deref(),
        ));
    }
    if code_challenge.is_some() && code_challenge_method != "S256" {
        return Ok(error_or_json(&state, json_mode, 
            &redirect_uri,
            "invalid_request",
            "only the S256 code_challenge_method is supported",
            state_param.as_deref(),
        ));
    }

    let prompt = params.get("prompt").unwrap_or("").to_string();
    let prompts: Vec<&str> = prompt
        .split(' ')
        .filter(|value| !value.is_empty())
        .collect();
    if let Some(bad) = prompts
        .iter()
        .find(|value| !matches!(**value, "none" | "login" | "consent" | "select_account"))
    {
        return Ok(error_or_json(&state, json_mode, 
            &redirect_uri,
            "invalid_request",
            &format!("unsupported prompt value: {bad}"),
            state_param.as_deref(),
        ));
    }
    if prompts.contains(&"none") && prompts.len() > 1 {
        return Ok(error_or_json(&state, json_mode, 
            &redirect_uri,
            "invalid_request",
            "prompt=none cannot be combined with other values",
            state_param.as_deref(),
        ));
    }

    let auth_time = session_auth_time(&state, &principal).await;
    if let Some(max_age) = params
        .get("max_age")
        .and_then(|value| value.parse::<i64>().ok())
    {
        if Utc::now().timestamp() - auth_time > max_age {
            return Ok(error_or_json(&state, json_mode, 
                &redirect_uri,
                "login_required",
                "the authentication is older than max_age",
                state_param.as_deref(),
            ));
        }
    }
    if prompts.contains(&"login") {
        return Ok(error_or_json(&state, json_mode, 
            &redirect_uri,
            "login_required",
            "the client asked for a fresh authentication",
            state_param.as_deref(),
        ));
    }

    let existing = repo::grant_for_user_app(&state.db, user.id, app.id).await?;
    let consented = existing
        .as_ref()
        .map(|grant| scope.iter().all(|s| grant.scopes.iter().any(|g| g == s)))
        .unwrap_or(false);
    let force_consent = prompts.contains(&"consent");

    if prompts.contains(&"none") && !consented {
        return Ok(error_or_json(&state, json_mode, 
            &redirect_uri,
            "consent_required",
            "the user has not granted these scopes",
            state_param.as_deref(),
        ));
    }

    if consented && !force_consent {
        let grant = existing.expect("checked above");
        let code = issue_code(
            &state,
            &app,
            &user,
            &grant,
            &redirect_uri,
            &scope,
            &params.0,
            &resources,
            params.get("nonce").map(|v| v.to_string()),
            auth_time,
            Some(&response_mode),
        )
        .await?;
        let mut query = vec![("code", code), ("iss", issuer_of(&state))];
        if let Some(state_param) = state_param {
            query.push(("state", state_param));
        }
        return Ok(authorize_or_json(json_mode, &redirect_uri, &response_mode, &query));
    }

    let sid = uuid::Uuid::new_v4().to_string();
    let pending = PendingAuthorization {
        auth_time,
        response_mode: Some(response_mode.clone()),
        client_id: app.client_id.clone(),
        app_id: app.id,
        group_id: match app.owner_kind() {
            OwnerType::Group => Some(app.owner_id),
            OwnerType::User => None,
        },
        redirect_uri: redirect_uri.clone(),
        scope: scope.clone(),
        state: state_param,
        nonce: params.get("nonce").map(|v| v.to_string()),
        code_challenge: params.get("code_challenge").map(|v| v.to_string()),
        code_challenge_method: params.get("code_challenge_method").map(|v| v.to_string()),
        user_id: user.id,
        response_type,
        resources: resources.clone(),
    };
    state
        .store
        .store_pending(&sid, &pending, state.cfg.token.authorize_ttl * 1000)
        .await?;

    let app_model = repo::to_app(&state.db, &app).await?;
    let mut response = json_response(json!({
        "consent_required": true,
        "sid": sid,
        "app": app_model,
        "scopes": scope,
        "resources": resources,
        "redirect_uri": redirect_uri,
        "user": user.to_user(None, principal.is_platform_admin),
        "response_mode": response_mode,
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

/// When the user authenticated, taken from the access token itself.
async fn session_auth_time(_state: &SharedState, principal: &Principal) -> i64 {
    principal.token.auth_time
}

#[allow(clippy::too_many_arguments)]
async fn issue_code(
    state: &AppState,
    app: &AppRow,
    user: &repo::UserRow,
    grant: &repo::GrantRow,
    redirect_uri: &str,
    scope: &[String],
    params: &BTreeMap<String, String>,
    resources: &[String],
    nonce: Option<String>,
    auth_time: i64,
    response_mode: Option<&str>,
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
        auth_time,
        response_mode: response_mode.map(|value| value.to_string()),
        resources: resources.to_vec(),
    };
    state
        .store
        .store_code(&code, &stored, state.cfg.token.code_ttl * 1000)
        .await?;
    Ok(code)
}

/// `POST /oauth/authorize` with `{"approved": bool}`; the pending request comes from the cookie.
pub async fn authorize_post(
    State(state): State<SharedState>,
    principal: Principal,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Response> {
    let user = principal.require_user()?.clone();
    let is_json = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.starts_with("application/json"))
        .unwrap_or(false);
    let mut approved_from_body = false;
    let mut sid_from_body: Option<String> = None;
    if is_json {
        if let Ok(value) = serde_json::from_slice::<Value>(&body) {
            approved_from_body = value
                .get("approved")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            sid_from_body = value
                .get("sid")
                .and_then(|v| v.as_str())
                .map(|v| v.to_string());
        }
    } else {
        for (key, value) in url::form_urlencoded::parse(&body) {
            match key.as_ref() {
                "approved" => approved_from_body = value == "true" || value == "1",
                "sid" => sid_from_body = Some(value.into_owned()),
                _ => {}
            }
        }
    }
    let sid = sid_from_body
        .or_else(|| cookie_value(&headers, SESSION_COOKIE))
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

    let approved = approved_from_body;

    let response_mode = pending
        .response_mode
        .clone()
        .unwrap_or_else(|| "query".to_string());
    let wants_json = is_json;
    if !approved {
        if wants_json {
            let mut params = vec![
                ("error", "access_denied".to_string()),
                (
                    "error_description",
                    "the user denied the request".to_string(),
                ),
            ];
            params.push(("iss", issuer_of(&state)));
            if let Some(state_param) = pending.state.clone() {
                params.push(("state", state_param));
            }
            return Ok(json_response(json!({
                "approved": false,
                "redirect": append_query(&pending.redirect_uri, &params),
            })));
        }
        let mut denied = append_query(
            &pending.redirect_uri,
            &[
                ("error", "access_denied".to_string()),
                (
                    "error_description",
                    "the user denied the request".to_string(),
                ),
                ("iss", issuer_of(&state)),
            ],
        );
        if let Some(state_param) = pending.state.clone() {
            denied = append_query(&denied, &[("state", state_param)]);
        }
        return Ok(redirect_to(&denied, &[]));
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
    let mut params = BTreeMap::new();
    if let Some(challenge) = pending.code_challenge.clone() {
        params.insert("code_challenge".into(), challenge);
    }
    if let Some(method) = pending.code_challenge_method.clone() {
        params.insert("code_challenge_method".into(), method);
    }
    let code = issue_code(
        &state,
        &app,
        &user,
        &grant,
        &pending.redirect_uri,
        &pending.scope,
        &params,
        &pending.resources,
        pending.nonce.clone(),
        pending.auth_time,
        Some(&response_mode),
    )
    .await?;
    let mut query = vec![("code", code), ("iss", issuer_of(&state))];
    if let Some(state_param) = pending.state.clone() {
        query.push(("state", state_param));
    }
    if wants_json {
        return Ok(json_response(json!({
            "approved": true,
            "redirect": append_query(&pending.redirect_uri, &query),
            "response_mode": response_mode,
        })));
    }
    Ok(authorize_response(
        &pending.redirect_uri,
        &response_mode,
        &query,
    ))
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
        // client_secret_post, and `none` for public clients (PKCE protects the exchange)
        let Some(client_id) = params.get("client_id").map(|v| v.to_string()) else {
            return Err(ApiError::details(
                code::UNAUTHORIZED,
                "Client authentication required",
            ));
        };
        let app = repo::app_by_client_id(&state.db, &client_id)
            .await?
            .ok_or_else(|| invalid_request("Unknown client"))?;
        if app.is_public {
            app
        } else {
            let secret = params.get("client_secret").map(|v| v.to_string());
            match (app.client_secret_hash.as_deref(), secret) {
                (Some(hash), Some(secret)) if authn::verify_password(&secret, hash) => app,
                _ => return Err(invalid_request("Invalid client credentials")),
            }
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
                if !(43..=128).contains(&verifier.len()) {
                    return Err(invalid_request(
                        "code_verifier must be between 43 and 128 characters",
                    ));
                }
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
            let requested = resource_list(&params.0)?;
            if !requested.is_empty()
                && !requested
                    .iter()
                    .all(|item| stored.resources.iter().any(|granted| granted == item))
            {
                return Err(invalid_request(
                    "invalid_target: resource was not granted at authorization",
                ));
            }
            let resources = if requested.is_empty() {
                stored.resources.clone()
            } else {
                requested
            };
            if let Some(resource) = resource_denied(&state, Some(user.id), &resources).await? {
                return Err(invalid_request(format!(
                    "access_denied: you are not a member of the organization that owns {resource}"
                )));
            }
            let record = issue_tokens(
                &state,
                &app,
                Some(user.id),
                stored.scope.clone(),
                None,
                stored.grant_id,
                resources,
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
                    record.session_id.as_deref(),
                    stored.auth_time,
                    Some(&code_value),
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
            let existing = match state.store.read_refresh(&refresh).await? {
                Some(record) => record,
                None => {
                    // Two tabs can refresh at the same moment; the second one still carries the
                    // token the first one just consumed. Replay the first answer for a short while.
                    if let Some(replayed) = state.store.read_refresh_reuse(&refresh).await? {
                        if let Ok(value) = serde_json::from_str::<Value>(&replayed) {
                            if let Some(session_id) = value.get("session_id").and_then(Value::as_str) {
                                if state.store.is_session_revoked(session_id).await.unwrap_or(false) {
                                    return Err(invalid_request(
                                        "The session of this refresh token was revoked",
                                    ));
                                }
                            }
                            if let Some(grant_id) = value.get("grant_id").and_then(Value::as_i64) {
                                if !repo::grant_is_active(&state.db, grant_id).await? {
                                    return Err(invalid_request("The user revoked this client"));
                                }
                            }
                            if let Some(body) = value.get("body") {
                                return Ok(json_response(body.clone()));
                            }
                        }
                    }
                    tracing::warn!(
                        client_id = %app.client_id,
                        token = %&refresh[..refresh.len().min(8)],
                        "refresh token rejected"
                    );
                    return Err(invalid_request("Invalid refresh token"));
                }
            };
            if existing.client_id != app.client_id {
                return Err(invalid_request(
                    "Refresh token was issued to another client",
                ));
            }
            if let Some(session_id) = existing.session_id.as_deref() {
                if state.store.is_session_revoked(session_id).await.unwrap_or(false) {
                    let _ = state.store.remove_access(&existing.access_token).await;
                    let _ = state.store.remove_refresh(&refresh).await;
                    return Err(invalid_request("The session of this refresh token was revoked"));
                }
            }
            // The Redis key TTL is the refresh token's real lifetime (`refresh_token_ttl`, 30 days
            // by default). `TokenRecord::expiration` tracks the *access* token, so it must not be
            // consulted here - doing so made every refresh fail once the access token expired.
            if let Some(grant_id) = existing.grant_id {
                if !repo::grant_is_active(&state.db, grant_id).await? {
                    let _ = state.store.remove_access(&existing.access_token).await;
                    let _ = state.store.remove_refresh(&refresh).await;
                    return Err(invalid_request("The user revoked this client"));
                }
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
            let requested = resource_list(&params.0)?;
            if !requested.is_empty()
                && !requested
                    .iter()
                    .all(|item| existing.resources.iter().any(|granted| granted == item))
            {
                return Err(invalid_request(
                    "invalid_target: resource was not granted at authorization",
                ));
            }
            let resources = if requested.is_empty() {
                existing.resources.clone()
            } else {
                requested
            };
            if let Some(resource) = resource_denied(&state, existing.user_id, &resources).await? {
                return Err(invalid_request(format!(
                    "access_denied: you are not a member of the organization that owns {resource}"
                )));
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
                resources,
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
                let token = id_token(
                    &state,
                    &record,
                    &user,
                    &issuer,
                    None,
                    record.session_id.as_deref(),
                    Utc::now().timestamp(),
                    None,
                )
                .await?;
                response.extra.insert("id_token".into(), json!(token));
            }
            let value = serde_json::to_value(&response)?;
            let reuse = json!({
                "session_id": existing.session_id,
                "grant_id": existing.grant_id,
                "body": value,
            });
            if let Ok(body) = serde_json::to_string(&reuse) {
                let _ = state
                    .store
                    .store_refresh_reuse(&refresh, &body, 60_000)
                    .await;
            }
            Ok(json_response(value))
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
            let resources = resource_list(&params.0)?;
            if let Some(resource) = resource_denied(&state, None, &resources).await? {
                return Err(invalid_request(format!(
                    "invalid_target: {resource} is restricted to organisation members"
                )));
            }
            let record = issue_tokens(&state, &app, None, scope, None, None, resources).await?;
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
    headers: axum::http::HeaderMap,
    params: crate::api::Params,
) -> Result<Json<Value>> {
    // RFC 7662 section 2.1: the endpoint is protected and the caller must authenticate.
    let basic = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok());
    crate::authn::authenticate_client(&state, basic)
        .await
        .map_err(|_| ApiError::details(crate::error::code::UNAUTHORIZED, "Client authentication required for introspection"))?;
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
        "aud": match record.resources.len() {
            0 => json!(record.client_id),
            1 => json!(record.resources[0]),
            _ => json!(record.resources),
        },
        "resource": record.resources,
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
    // v1 returned the username as `sub` here (the id_token keeps the numeric id). Rancher maps
    // its `genericoidc_user://<sub>` principals from userinfo, so this keeps existing users.
    claims.insert("sub".into(), json!(user.username));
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
        "registration_endpoint": format!("{base}/oauth/register"),
        "end_session_endpoint": format!("{base}/oauth/logout"),
        "scopes_supported": ["openid", "profile", "email", "phone"],
        "response_types_supported": ["code"],
        "response_modes_supported": ["query", "form_post"],
        "grant_types_supported": ["authorization_code", "refresh_token", "client_credentials"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["RS256"],
        "token_endpoint_auth_methods_supported": ["client_secret_basic", "client_secret_post", "none"],
        "revocation_endpoint_auth_methods_supported": ["client_secret_basic", "client_secret_post", "none"],
        "introspection_endpoint_auth_methods_supported": ["client_secret_basic", "client_secret_post", "none"],
        "code_challenge_methods_supported": ["S256"],
        "prompt_values_supported": ["none", "login", "consent", "select_account"],
        "claims_parameter_supported": false,
        "request_parameter_supported": false,
        "request_uri_parameter_supported": false,
        "authorization_response_iss_parameter_supported": true,
        "frontchannel_logout_supported": false,
        "backchannel_logout_supported": false,
        "claims_supported": ["sub", "iss", "aud", "exp", "iat", "auth_time", "nonce", "at_hash", "c_hash",
                             "azp", "sid", "name", "preferred_username", "picture", "email", "email_verified",
                             "phone_number", "phone_number_verified", "updated_at"],
    }))
}
/// `GET /oauth/logout` -- OpenID Connect RP-initiated logout.
///
/// Revokes the session referenced by `id_token_hint`'s `sid` and redirects back to a
/// `post_logout_redirect_uri` that must be registered for the same client.
pub async fn end_session(
    State(state): State<SharedState>,
    params: crate::api::Params,
) -> Result<Response> {
    let state_param = params.get("state").map(|value| value.to_string());
    let post_logout = params
        .get("post_logout_redirect_uri")
        .map(|value| value.to_string());
    let mut client_id: Option<String> = None;

    if let Some(hint) = params.get("id_token_hint") {
        if let Some(claims) = state.jwt.verify(hint) {
            client_id = claims
                .get("azp")
                .or_else(|| claims.get("aud"))
                .and_then(|value| value.as_str())
                .map(|value| value.to_string());
            if let Some(sid) = claims.get("sid").and_then(|value| value.as_str()) {
                if let Ok(uuid) = uuid::Uuid::parse_str(sid) {
                    let _ = sqlx::query(
                        "UPDATE sessions SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL",
                    )
                    .bind(uuid)
                    .execute(&state.db)
                    .await;
                    // cached access tokens must die with the session
                    let _ = state
                        .store
                        .mark_session_revoked(&uuid.to_string(), 24 * 60 * 60 * 1000)
                        .await;
                }
            }
        }
    }

    match post_logout {
        Some(uri) => {
            let allowed = match client_id.as_deref() {
                Some(client_id) => match repo::app_by_client_id(&state.db, client_id).await? {
                    Some(app) => app
                        .redirect_uris
                        .iter()
                        .any(|registered| registered == &uri),
                    None => false,
                },
                None => false,
            };
            if !allowed {
                return Err(ApiError::input_invalid(
                    "post_logout_redirect_uri is not registered for this client",
                ));
            }
            let mut query: Vec<(&str, String)> = Vec::new();
            if let Some(state_param) = state_param {
                query.push(("state", state_param));
            }
            Ok(redirect_to(&uri, &query))
        }
        None => Ok(json_response(json!({ "ok": true }))),
    }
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
        // RFC 6749 section 3.1 defines the authorization response parameters as
        // application/x-www-form-urlencoded, where a space becomes '+'.
        assert_eq!(
            append_query("https://a/cb", &[("code", "x y".to_string())]),
            "https://a/cb?code=x+y"
        );
        assert_eq!(
            append_query("https://a/cb?x=1", &[("code", "1".to_string())]),
            "https://a/cb?x=1&code=1"
        );
    }
}

// ------------------------------------------------------------------ dynamic client registration

#[derive(Debug, serde::Deserialize)]
pub struct RegisterRequest {
    #[serde(default)]
    pub redirect_uris: Vec<String>,
    #[serde(default)]
    pub grant_types: Option<Vec<String>>,
    #[serde(default)]
    pub response_types: Option<Vec<String>>,
    #[serde(default)]
    pub client_name: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
    #[serde(default)]
    pub token_endpoint_auth_method: Option<String>,
    #[serde(default)]
    pub software_id: Option<String>,
    #[serde(default)]
    pub software_version: Option<String>,
}

fn dcr_error(error: &str, description: &str) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "error": error, "error_description": description })),
    )
        .into_response()
}

fn valid_dcr_redirect(uri: &str) -> bool {
    if uri.len() > 1024 {
        return false;
    }
    let Ok(parsed) = url::Url::parse(uri) else {
        return false;
    };
    if parsed.fragment().is_some() || parsed.username() != "" || parsed.password().is_some() {
        return false;
    }
    match parsed.scheme() {
        "https" => true,
        "http" => matches!(
            parsed.host_str(),
            Some("localhost" | "127.0.0.1" | "[::1]")
        ),
        _ => false,
    }
}

/// `POST /oauth/register` -- RFC 7591 dynamic client registration.
pub async fn register_client(
    State(state): State<SharedState>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Response> {
    let ip = headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| headers.get("x-real-ip").and_then(|v| v.to_str().ok()))
        .unwrap_or("unknown")
        .to_string();
    let count = state
        .store
        .incr_window(&format!("v2:dcr:{ip}"), 60 * 60 * 1000)
        .await?;
    if count > 30 {
        return Ok((
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({
                "error": "too_many_requests",
                "error_description": "too many registrations from this address",
            })),
        )
            .into_response());
    }

    let req: RegisterRequest = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(_) => {
            return Ok(dcr_error(
                "invalid_client_metadata",
                "request body must be a JSON object",
            ))
        }
    };
    if req.redirect_uris.is_empty() || req.redirect_uris.len() > 10 {
        return Ok(dcr_error(
            "invalid_redirect_uri",
            "one to ten redirect_uris are required",
        ));
    }
    if req.redirect_uris.iter().any(|uri| !valid_dcr_redirect(uri)) {
        return Ok(dcr_error(
            "invalid_redirect_uri",
            "redirect_uris must be https URLs (http is allowed for localhost only)",
        ));
    }
    let grant_types = req
        .grant_types
        .unwrap_or_else(|| vec!["authorization_code".into(), "refresh_token".into()]);
    if grant_types.is_empty()
        || grant_types.iter().any(|item| {
            !matches!(item.as_str(), "authorization_code" | "refresh_token")
        })
        || !grant_types.iter().any(|item| item == "authorization_code")
    {
        return Ok(dcr_error(
            "invalid_client_metadata",
            "grant_types must be authorization_code and optionally refresh_token",
        ));
    }
    if let Some(response_types) = req.response_types.as_ref() {
        if response_types.len() != 1 || response_types[0] != "code" {
            return Ok(dcr_error(
                "invalid_client_metadata",
                "only response_types=[\"code\"] is supported",
            ));
        }
    }
    let method = req
        .token_endpoint_auth_method
        .clone()
        .unwrap_or_else(|| "none".into());
    if !matches!(
        method.as_str(),
        "none" | "client_secret_basic" | "client_secret_post"
    ) {
        return Ok(dcr_error(
            "invalid_client_metadata",
            "token_endpoint_auth_method must be none, client_secret_basic or client_secret_post",
        ));
    }
    let mut scopes: Vec<String> = req
        .scope
        .as_deref()
        .map(|value| value.split_whitespace().map(str::to_string).collect())
        .filter(|value: &Vec<String>| !value.is_empty())
        .unwrap_or_else(|| {
            vec![
                "openid".into(),
                "profile".into(),
                "email".into(),
            ]
        });
    scopes.sort();
    scopes.dedup();
    if scopes.iter().any(|item| {
        !matches!(
            item.as_str(),
            "openid" | "profile" | "email" | "phone" | "offline_access"
        )
    }) {
        return Ok(dcr_error(
            "invalid_client_metadata",
            "unsupported scope requested",
        ));
    }
    let name = req
        .client_name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty() && value.chars().count() <= 64)
        .unwrap_or("MCP client")
        .to_string();
    let is_public = method == "none";
    let secret = if is_public {
        None
    } else {
        Some(state.ids.client_secret())
    };
    let hash = match secret.as_ref() {
        Some(value) => Some(crate::authn::hash_password(value)?),
        None => None,
    };
    let client_id = state.ids.next_client_id();
    // `apps.name` is unique (it predates DCR); keep the requested name visible but suffix it
    // with a stable slice of the client id so two "MCP client" registrations do not collide.
    let short = client_id.chars().rev().take(6).collect::<String>().chars().rev().collect::<String>();
    let base_name: String = name.chars().take(48).collect();
    let stored_name = format!("{base_name} ({short})");
    let mut extra = json!({
        "dcr": true,
        "jwt_access_tokens": true,
        "token_endpoint_auth_method": method,
    });
    if let Some(software_id) = req.software_id.as_deref() {
        extra["software_id"] = json!(software_id);
    }
    if let Some(version) = req.software_version.as_deref() {
        extra["software_version"] = json!(version);
    }
    let row = repo::insert_app(
        &state.db,
        state.ids.next_long(),
        &client_id,
        hash.as_deref(),
        OwnerType::User,
        0,
        &stored_name,
        Some("dynamically registered client"),
        &req.redirect_uris,
        &grant_types,
        &scopes,
        is_public,
        0,
    )
    .await?;
    // keep the extra metadata (insert_app does not take additional_information)
    let _ = sqlx::query("UPDATE apps SET additional_information = $2 WHERE id = $1")
        .bind(row.id)
        .bind(extra)
        .execute(&state.db)
        .await?;
    let _ = repo::audit(
        &state.db,
        state.ids.next_long(),
        None,
        "app.registered",
        Some("app"),
        Some(row.id),
        None,
        Some(json!({ "client_id": client_id, "ip": ip })),
    )
    .await;
    let mut payload = json!({
        "client_id": client_id,
        "client_id_issued_at": Utc::now().timestamp(),
        "redirect_uris": req.redirect_uris,
        "grant_types": grant_types,
        "response_types": ["code"],
        "token_endpoint_auth_method": method,
        "scope": scopes.join(" "),
        "client_name": name,
    });
    if let Some(secret) = secret {
        payload["client_secret"] = json!(secret);
        payload["client_secret_expires_at"] = json!(0);
    }
    Ok((StatusCode::CREATED, Json(payload)).into_response())
}
