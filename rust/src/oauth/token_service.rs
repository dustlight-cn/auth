//! Token issuance, validation and refresh.
//!
//! Faithful port of `AuthTokenService` + the token granters from Spring Security OAuth2:
//!   * `AuthorizationCodeTokenGranter` (with the OAuth 2.1 PKCE extension)
//!   * `RefreshTokenGranter`
//!   * `ClientCredentialsTokenGranter`
//!   * `ResourceOwnerPasswordTokenGranter`
//!   * `ImplicitTokenGranter` (used by the authorization endpoint)

use std::collections::BTreeMap;

use chrono::{Duration, Utc};
use sqlx::PgPool;

use crate::error::{ApiError, Result};
use crate::models::{AuthUser, Authentication, Client, TokenRecord};
use crate::security::load_auth as _;
use crate::state::AppState;
use crate::store::StoredCode;

/// A parsed token request (`OAuth2RequestFactory#createTokenRequest`).
#[derive(Debug, Clone, Default)]
pub struct TokenRequest {
    pub grant_type: String,
    pub client_id: String,
    pub scope: Option<Vec<String>>,
    pub code: Option<String>,
    pub redirect_uri: Option<String>,
    pub refresh_token: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub params: BTreeMap<String, String>,
}

impl TokenRequest {
    pub fn new(client_id: &str, params: &BTreeMap<String, String>) -> Self {
        let scope = params.get("scope").map(|value| {
            value
                .split_whitespace()
                .map(|item| item.to_string())
                .collect::<Vec<_>>()
        });
        Self {
            grant_type: params.get("grant_type").cloned().unwrap_or_default(),
            client_id: params
                .get("client_id")
                .cloned()
                .unwrap_or_else(|| client_id.to_string()),
            scope,
            code: params.get("code").cloned(),
            redirect_uri: params.get("redirect_uri").cloned(),
            refresh_token: params.get("refresh_token").cloned(),
            username: params.get("username").cloned(),
            password: params.get("password").cloned(),
            params: params.clone(),
        }
    }
}

/// `DefaultOAuth2RequestValidator#validateScope`.
pub fn validate_scope(client: &Client, scope: &[String]) -> Result<()> {
    if !client.is_scoped() {
        if scope.is_empty() {
            return Err(ApiError::oauth(
                "Empty scope (either the client or the user is not allowed access to the requested scope)",
            ));
        }
        return Ok(());
    }
    let valid = client.scope_names();
    for item in scope {
        if !valid.iter().any(|s| s == item) {
            return Err(ApiError::oauth(format!(
                "Invalid scope: {item}. Expected e.g. {}",
                valid.join(",")
            )));
        }
    }
    Ok(())
}

fn client_default_scope(client: &Client) -> Vec<String> {
    client.scope_names()
}

/// Build the principal snapshot persisted with the token.
pub async fn user_snapshot(db: &PgPool, uid: i64, client_id: &str) -> Result<AuthUser> {
    let user = crate::repo::users::load_by_uid_with_client(db, uid, client_id)
        .await?
        .ok_or_else(|| ApiError::new(crate::error::code::USER_NOT_FOUND))?;
    let roles = user.roles.clone().unwrap_or_default();
    let authorities = crate::models::User::collect_authorities(&roles);
    Ok(AuthUser {
        uid,
        username: user.username_str().to_string(),
        nickname: user.nickname.clone(),
        email: user.email.clone(),
        phone: user.phone.clone(),
        avatar: None,
        gender: user.gender.unwrap_or(0),
        updated_at: user.updated_at,
        authorities,
        roles,
    })
}

/// Authenticate a user with username/email/phone + password (`DaoAuthenticationProvider`).
pub async fn authenticate_user(
    db: &PgPool,
    account: &str,
    password: &str,
) -> Result<AuthUser> {
    let row = crate::repo::users::row_by_account(db, account)
        .await?
        .ok_or_else(|| ApiError::oauth("Could not authenticate user: bad credentials"))?;
    let matched = bcrypt::verify(password, &row.password).unwrap_or(false);
    if !matched {
        return Err(ApiError::oauth(format!(
            "Could not authenticate user: {}",
            row.username
        )));
    }
    if !row.enabled {
        return Err(ApiError::oauth(format!("User is disabled: {}", row.username)));
    }
    let now = Utc::now();
    if row.account_expired_at.map(|t| t <= now).unwrap_or(false) {
        return Err(ApiError::oauth(format!(
            "User account has expired: {}",
            row.username
        )));
    }
    if row.unlocked_at.map(|t| t > now).unwrap_or(false) {
        return Err(ApiError::oauth(format!("User account is locked: {}", row.username)));
    }
    if row
        .credentials_expired_at
        .map(|t| t <= now)
        .unwrap_or(false)
    {
        return Err(ApiError::oauth(format!(
            "User credentials have expired: {}",
            row.username
        )));
    }
    user_snapshot(db, row.uid, "default").await
}

fn access_validity(state: &AppState, client: &Client) -> i64 {
    client
        .access_token_validity
        .map(|v| v as i64)
        .unwrap_or(state.cfg.auth.token.access_token_validity)
}

fn refresh_validity(state: &AppState, client: &Client) -> i64 {
    client
        .refresh_token_validity
        .map(|v| v as i64)
        .unwrap_or(state.cfg.auth.token.refresh_token_validity)
}

fn supports_refresh(client: &Client) -> bool {
    client.grant_type_names().iter().any(|t| t == "refresh_token")
}

/// `AuthTokenService#createAccessToken`.
pub async fn create_access_token(state: &AppState, auth: Authentication) -> Result<TokenRecord> {
    let client = crate::repo::clients::load_or_err(&state.db, &auth.client_id).await?;

    let mut refresh_token: Option<String> = None;
    if let Some(existing_value) = state.store.get_access_token_by_auth(&auth).await? {
        if let Some(existing) = state.store.read_access_token(&existing_value).await? {
            if !existing.is_expired() {
                state.store.store_access_token(&existing).await?;
                return Ok(existing);
            }
            refresh_token = existing.refresh_token.clone();
            if let Some(refresh) = refresh_token.as_deref() {
                state.store.remove_refresh_token(refresh).await?;
            }
            state.store.remove_access_token(&existing).await?;
        }
    }

    let mut refresh_expires_at = 0i64;
    if refresh_token.is_none() && supports_refresh(&client) {
        let value = state.ids.uuid();
        refresh_expires_at = Utc::now().timestamp_millis() + refresh_validity(state, &client) * 1000;
        refresh_token = Some(value);
    } else if let Some(refresh) = refresh_token.clone() {
        // Reuse the refresh token unless it already expired.
        if let Some(existing) = state.store.read_refresh_token(&refresh).await? {
            refresh_expires_at = existing.expiration;
        }
    }

    let now = Utc::now();
    let validity = access_validity(state, &client);
    let expiration = if validity > 0 {
        (now + Duration::seconds(validity)).timestamp_millis()
    } else {
        0
    };

    let record = TokenRecord {
        access_token: state.ids.uuid(),
        refresh_token,
        expiration,
        auth,
        additional: serde_json::Map::new(),
    };
    state.store.store_access_token(&record).await?;
    if record.refresh_token.is_some() {
        let ttl = if refresh_expires_at > 0 {
            refresh_expires_at - crate::store::now_ms()
        } else {
            0
        };
        state.store.store_refresh_token(&record, ttl).await?;
    }
    Ok(record)
}

/// `AuthTokenService#refreshAccessToken`.
pub async fn refresh_access_token(
    state: &AppState,
    refresh_value: &str,
    request: &TokenRequest,
) -> Result<TokenRecord> {
    let Some(existing) = state.store.read_refresh_token(refresh_value).await? else {
        return Err(ApiError::oauth(format!(
            "Invalid refresh token: {refresh_value}"
        )));
    };

    if existing.auth.client_id != request.client_id {
        return Err(ApiError::oauth(format!(
            "Wrong client for this refresh token: {refresh_value}"
        )));
    }

    state
        .store
        .remove_access_token_using_refresh_token(refresh_value)
        .await?;

    if existing.is_expired() {
        state.store.remove_refresh_token(refresh_value).await?;
        return Err(ApiError::oauth("Invalid refresh token (expired)"));
    }

    let mut auth = existing.auth.clone();
    // Re-load the user so that role changes are picked up.
    if let Some(user) = auth.user.clone() {
        if let Ok(updated) = user_snapshot(&state.db, user.uid, &auth.client_id).await {
            auth.user = Some(updated);
        }
    }

    // Narrow the scope when requested.
    if let Some(scope) = request.scope.as_ref().filter(|s| !s.is_empty()) {
        if !auth.scope.iter().any(|s| scope.contains(s)) || !scope.iter().all(|s| auth.scope.contains(s)) {
            return Err(ApiError::oauth(format!(
                "Unable to narrow the scope of the client authentication to {}.",
                scope.join(" ")
            )));
        }
        auth.scope = scope.clone();
    }

    let client = crate::repo::clients::load_or_err(&state.db, &auth.client_id).await?;
    let validity = access_validity(state, &client);
    let expiration = if validity > 0 {
        (Utc::now() + Duration::seconds(validity)).timestamp_millis()
    } else {
        0
    };

    let record = TokenRecord {
        access_token: state.ids.uuid(),
        refresh_token: Some(refresh_value.to_string()),
        expiration,
        auth,
        additional: serde_json::Map::new(),
    };
    state.store.store_access_token(&record).await?;

    if !state.cfg.auth.token.reuse_refresh_token {
        state.store.remove_refresh_token(refresh_value).await?;
        let new_refresh = state.ids.uuid();
        let mut updated = record.clone();
        updated.refresh_token = Some(new_refresh);
        state.store.store_refresh_token(&updated, 0).await?;
        return Ok(updated);
    }

    Ok(record)
}

fn pkce_matches(challenge: &str, method: Option<&str>, verifier: &str) -> bool {
    match method.unwrap_or("plain") {
        "S256" => {
            use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
            use sha2::{Digest, Sha256};
            let digest = Sha256::digest(verifier.as_bytes());
            URL_SAFE_NO_PAD.encode(digest) == challenge
        }
        _ => challenge == verifier,
    }
}

/// Grant dispatch, mirroring `CompositeTokenGranter`.
pub async fn grant(
    state: &AppState,
    client: &Client,
    request: &TokenRequest,
) -> Result<TokenRecord> {
    if !request.scope.as_ref().map(|s| s.is_empty()).unwrap_or(true) {
        validate_scope(client, request.scope.as_deref().unwrap_or_default())?;
    }
    if request.grant_type.trim().is_empty() {
        return Err(ApiError::oauth("Missing grant type"));
    }
    if request.grant_type == "implicit" {
        return Err(ApiError::oauth(
            "Implicit grant type not supported from token endpoint",
        ));
    }

    match request.grant_type.as_str() {
        "authorization_code" => {
            let code = request
                .code
                .as_deref()
                .ok_or_else(|| ApiError::oauth("Missing authorization code"))?;
            let stored = state.store.take_code(code).await?.ok_or_else(|| {
                ApiError::oauth("Invalid authorization code: code was not found or expired")
            })?;
            authorization_code_grant(state, client, request, stored).await
        }
        "refresh_token" => {
            let refresh = request
                .refresh_token
                .as_deref()
                .ok_or_else(|| ApiError::oauth("Missing refresh token"))?;
            refresh_access_token(state, refresh, request).await
        }
        "client_credentials" => {
            let scope = request
                .scope
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| client_default_scope(client));
            validate_scope(client, &scope)?;
            let auth = Authentication {
                client_id: client.cid_str().to_string(),
                scope,
                client_authorities: client.authorities.clone().unwrap_or_default(),
                resource_ids: client.resources.clone().unwrap_or_default(),
                user: None,
                request_params: request.params.clone().into_iter().collect(),
            };
            create_access_token(state, auth).await
        }
        "password" => {
            let username = request
                .username
                .as_deref()
                .ok_or_else(|| ApiError::oauth("Missing username"))?;
            let password = request
                .password
                .as_deref()
                .ok_or_else(|| ApiError::oauth("Missing password"))?;
            let mut user = authenticate_user(&state.db, username, password).await?;
            user = user_snapshot(&state.db, user.uid, client.cid_str()).await?;
            let scope = request
                .scope
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| client_default_scope(client));
            validate_scope(client, &scope)?;
            let auth = Authentication {
                client_id: client.cid_str().to_string(),
                scope,
                client_authorities: client.authorities.clone().unwrap_or_default(),
                resource_ids: client.resources.clone().unwrap_or_default(),
                user: Some(user),
                request_params: request.params.clone().into_iter().collect(),
            };
            create_access_token(state, auth).await
        }
        other => Err(ApiError::oauth(format!("Unsupported grant type: {other}"))),
    }
}

async fn authorization_code_grant(
    state: &AppState,
    client: &Client,
    request: &TokenRequest,
    stored: StoredCode,
) -> Result<TokenRecord> {
    if stored.auth.client_id != client.cid_str() {
        return Err(ApiError::oauth(
            "Invalid client id for this authorization code",
        ));
    }
    if let Some(redirect) = request.redirect_uri.as_deref() {
        let expected = stored
            .auth
            .request_params
            .get("redirect_uri")
            .cloned()
            .unwrap_or_default();
        if !expected.is_empty() && expected != redirect {
            return Err(ApiError::oauth(format!(
                "Redirect URI mismatch: {redirect}"
            )));
        }
    }

    if let Some(challenge) = stored.code_challenge.as_deref() {
        let verifier = request.params.get("code_verifier").cloned().ok_or_else(|| {
            ApiError::oauth("Missing code_verifier for PKCE authorization code")
        })?;
        if !pkce_matches(challenge, stored.code_challenge_method.as_deref(), &verifier) {
            return Err(ApiError::oauth("Invalid code_verifier"));
        }
    }

    let mut auth = stored.auth;
    // Refresh the user snapshot for the requesting client.
    if let Some(user) = auth.user.clone() {
        if let Ok(updated) = user_snapshot(&state.db, user.uid, client.cid_str()).await {
            auth.user = Some(updated);
        }
    }
    create_access_token(state, auth).await
}

/// Introspection helper used by `GET /v1/token/validity`.
pub async fn load_authentication(state: &AppState, token: &str) -> Result<TokenRecord> {
    let auth = crate::security::load_auth(state, token).await?;
    Ok(auth.record)
}