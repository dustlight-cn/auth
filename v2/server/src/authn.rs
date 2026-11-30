//! Authentication: password hashing, bearer tokens and OAuth client credentials.

use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use base64::{engine::general_purpose::STANDARD as B64, Engine};

use crate::error::{ApiError, Result};
use crate::models::{TokenRecord, USER_ACTIVE};
use crate::repo::{self, AppRow, UserRow};
use crate::state::{AppState, SharedState};

pub fn hash_password(password: &str) -> Result<String> {
    bcrypt::hash(password, 12).map_err(|e| ApiError::internal(format!("cannot hash password: {e}")))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    bcrypt::verify(password, hash).unwrap_or(false)
}

/// Very common passwords rejected even when they satisfy the length policy.
const COMMON_PASSWORDS: &[&str] = &[
    "password",
    "password1",
    "password12",
    "passw0rd",
    "passw0rd!",
    "12345678",
    "123456789",
    "1234567890",
    "qwertyui",
    "qwerty123",
    "abc12345",
    "11111111",
    "00000000",
    "iloveyou",
    "admin123",
    "letmein1",
    "welcome1",
    "monkey12",
    "dragon12",
    "football",
    "baseball",
    "sunshine",
    "princess",
    "shadow12",
    "superman",
    "trustno1",
    "qazwsx12",
    "1qaz2wsx",
    "zaq12wsx",
    "asdfghjk",
    "woaini1314",
    "5201314520",
    "a1234567",
    "1234567a",
];

/// Returns a reason when the password is too weak, independently of the length policy.
pub fn weak_password(password: &str, username: &str) -> Option<&'static str> {
    let length = password.chars().count();
    if length < 8 {
        return Some("Password must be at least 8 characters");
    }
    let lower = password.to_lowercase();
    if COMMON_PASSWORDS.contains(&lower.as_str()) {
        return Some("This password is too common");
    }
    let user = username.trim().to_lowercase();
    if !user.is_empty() && (lower.contains(&user) || user.contains(&lower)) {
        return Some("Password must not contain the username");
    }
    let distinct: std::collections::HashSet<char> = password.chars().collect();
    if distinct.len() < 3 {
        return Some("Password is too simple");
    }
    None
}

/// Authenticated caller: an access token plus the loaded user (if the token is not client-only).
#[derive(Clone)]
pub struct Principal {
    pub token: TokenRecord,
    pub user: Option<UserRow>,
    pub is_platform_admin: bool,
}

impl Principal {
    pub fn user_id(&self) -> Option<i64> {
        self.user.as_ref().map(|u| u.id)
    }

    pub fn require_user(&self) -> Result<&UserRow> {
        self.user.as_ref().ok_or_else(|| {
            ApiError::unauthenticated("This endpoint requires a user token, not a client token")
        })
    }

    pub fn require_platform_admin(&self) -> Result<()> {
        if self.is_platform_admin {
            Ok(())
        } else {
            Err(ApiError::access_denied("Platform administrator required"))
        }
    }
}

pub async fn load_principal(state: &AppState, token: &str) -> Result<Principal> {
    let record = state
        .store
        .read_access(token)
        .await?
        .ok_or_else(|| ApiError::unauthenticated("Invalid access token"))?;
    if record.is_expired() {
        let _ = state.store.remove_access(token).await;
        return Err(ApiError::unauthenticated("Access token expired"));
    }
    if let Some(session_id) = record.session_id.as_deref() {
        if state.store.is_session_revoked(session_id).await.unwrap_or(false) {
            let _ = state.store.remove_access(token).await;
            return Err(ApiError::unauthenticated("Session was revoked"));
        }
    }
    let app = repo::app_by_id(&state.db, record.app_id)
        .await?
        .ok_or_else(|| ApiError::unauthenticated("Application no longer exists"))?;
    if app.status != 0 {
        return Err(ApiError::unauthenticated("Application is disabled"));
    }
    let user = match record.user_id {
        Some(id) => Some(
            repo::user_by_id(&state.db, id)
                .await?
                .ok_or_else(|| ApiError::unauthenticated("User no longer exists"))?,
        ),
        None => None,
    };
    if let Some(user) = user.as_ref() {
        if user.status != USER_ACTIVE {
            return Err(ApiError::unauthenticated("User is disabled"));
        }
    }
    let is_platform_admin = match user.as_ref() {
        Some(user) => repo::is_platform_admin(&state.db, user.id).await?,
        None => false,
    };
    Ok(Principal {
        token: record,
        user,
        is_platform_admin,
    })
}

impl FromRequestParts<SharedState> for Principal {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &SharedState,
    ) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .ok_or_else(|| ApiError::unauthenticated("Missing bearer token"))?;
        load_principal(state, &token).await
    }
}

/// `client_id:secret` from the HTTP Basic header.
pub fn parse_basic(header: Option<&str>) -> Option<(String, Option<String>)> {
    let value = header?;
    let encoded = value
        .strip_prefix("Basic ")
        .or_else(|| value.strip_prefix("basic "))?;
    let decoded = B64.decode(encoded.trim()).ok()?;
    let text = String::from_utf8(decoded).ok()?;
    let (user, pass) = match text.split_once(':') {
        Some((user, pass)) => (user.to_string(), Some(pass.to_string())),
        None => (text, None),
    };
    Some((
        percent_encoding::percent_decode_str(&user)
            .decode_utf8_lossy()
            .to_string(),
        pass.map(|pass| {
            percent_encoding::percent_decode_str(&pass)
                .decode_utf8_lossy()
                .to_string()
        }),
    ))
}

/// Authenticate an OAuth client from the `Authorization: Basic` header.
pub async fn authenticate_client(state: &AppState, header: Option<&str>) -> Result<AppRow> {
    let (client_id, secret) = parse_basic(header).ok_or_else(|| {
        ApiError::details(
            crate::error::code::UNAUTHORIZED,
            "Client authentication required",
        )
    })?;
    let app = repo::app_by_client_id(&state.db, &client_id)
        .await?
        .ok_or_else(|| ApiError::details(crate::error::code::UNAUTHORIZED, "Unknown client"))?;
    if app.status != 0 {
        return Err(ApiError::oauth("Client is disabled"));
    }
    match (app.is_public, app.client_secret_hash.as_deref()) {
        (true, _) => Ok(app),
        (false, Some(hash)) => {
            let provided = secret.unwrap_or_default();
            if verify_password(&provided, hash) {
                Ok(app)
            } else {
                Err(ApiError::oauth("Invalid client credentials"))
            }
        }
        (false, None) => Err(ApiError::oauth("Client has no secret configured")),
    }
}

/// Bearer token when present, `None` when the request has none. Used by the authorization
/// endpoint so a browser can be sent to the console instead of getting a 401.
pub struct OptionalPrincipal(pub Option<Principal>);

impl FromRequestParts<SharedState> for OptionalPrincipal {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &SharedState,
    ) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        match token {
            Some(token) => Ok(Self(Some(load_principal(state, &token).await?))),
            None => Ok(Self(None)),
        }
    }
}
