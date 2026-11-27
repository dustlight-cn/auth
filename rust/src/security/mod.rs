//! Bearer-token authentication and the method level authorization rules.
//!
//! The legacy service expressed its rules with Spring Security's SpEL:
//!   * `#oauth2.clientHasRole('X')`  -> the *client* must own authority `X`
//!   * `hasAuthority('X')`           -> the *user* must own authority `X`
//!   * `#oauth2.client`              -> the token is client-only (client credentials)
//!   * `#user.matchUid(#uid)`        -> the caller is the same user
//!   * `#oauth2.hasAnyScope('s')`    -> the token scope contains `s`
//!
//! [`Auth`] reproduces those helpers so each handler can state its rule in one line.

use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;

use crate::error::{ApiError, Result, code};
use crate::models::{AuthUser, TokenRecord};
use crate::state::{AppState, SharedState};

#[derive(Debug, Clone)]
pub struct Auth {
    pub token: String,
    pub record: TokenRecord,
}

/// Load and validate an access token (opaque Redis token or stateless JWT).
pub async fn load_auth(state: &AppState, token: &str) -> Result<Auth> {
    let record = if token.len() > 36 {
        // JWT access token (`AuthTokenService#isJwt` uses the same heuristic).
        let claims = state
            .jwt
            .verify(token)
            .ok_or_else(|| ApiError::unauthenticated("Invalid access token"))?;
        crate::models::record_from_claims(&claims)
            .ok_or_else(|| ApiError::unauthenticated("Invalid access token"))?
    } else {
        let record = state
            .store
            .read_access_token(token)
            .await
            .map_err(|_| ApiError::unauthenticated("Invalid access token"))?;
        match record {
            Some(record) => {
                if record.is_expired() {
                    let _ = state.store.remove_access_token(&record).await;
                    return Err(ApiError::unauthenticated("Access token expired"));
                }
                record
            }
            None => return Err(ApiError::unauthenticated("Invalid access token")),
        }
    };

    // The client must still exist (legacy `AuthTokenService#loadAuthentication`).
    let client_id = record.auth.client_id.clone();
    let exists: Option<(String,)> = sqlx::query_as("SELECT cid FROM clients WHERE cid = $1")
        .bind(&client_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| ApiError::internal(format!("database error: {e}")))?;
    if exists.is_none() {
        return Err(ApiError::unauthenticated(format!(
            "Client not valid: {client_id}"
        )));
    }

    Ok(Auth {
        token: token.to_string(),
        record,
    })
}

impl Auth {
    pub fn client_id(&self) -> &str {
        &self.record.auth.client_id
    }

    pub fn scopes(&self) -> &[String] {
        &self.record.auth.scope
    }

    pub fn user(&self) -> Option<&AuthUser> {
        self.record.auth.user.as_ref()
    }

    pub fn uid(&self) -> Option<i64> {
        self.user().map(|u| u.uid)
    }

    pub fn username(&self) -> Option<&str> {
        self.user().map(|u| u.username.as_str())
    }

    pub fn is_client_only(&self) -> bool {
        self.record.auth.user.is_none()
    }

    pub fn client_has(&self, authority: &str) -> bool {
        self.record
            .auth
            .client_authorities
            .iter()
            .any(|a| a == authority)
    }

    pub fn user_has(&self, authority: &str) -> bool {
        self.user()
            .map(|u| u.authorities.iter().any(|a| a == authority))
            .unwrap_or(false)
    }

    pub fn user_has_any(&self, authorities: &[&str]) -> bool {
        authorities.iter().any(|a| self.user_has(a))
    }

    pub fn has_scope(&self, scope: &str) -> bool {
        self.scopes().iter().any(|s| s == scope)
    }

    /// `#oauth2.clientHasRole('X')` -- only checks the client.
    pub fn require_client_role(&self, authority: &str) -> Result<()> {
        if self.client_has(authority) {
            Ok(())
        } else {
            Err(ApiError::access_denied(format!(
                "Client lacks the `{authority}` authority"
            )))
        }
    }

    /// `(#oauth2.client or hasAuthority('X')) and #oauth2.clientHasRole('X')`
    pub fn require_authority(&self, authority: &str) -> Result<()> {
        if self.client_has(authority) && (self.is_client_only() || self.user_has(authority)) {
            Ok(())
        } else {
            Err(ApiError::access_denied(format!(
                "Missing authority `{authority}`"
            )))
        }
    }

    /// `(#oauth2.client or #user.matchUid(#uid) or hasAuthority('X')) and #oauth2.clientHasRole('X')`
    pub fn require_self_or_authority(&self, uid: i64, authority: &str) -> Result<()> {
        let is_self = self.uid() == Some(uid);
        if self.client_has(authority) && (self.is_client_only() || is_self || self.user_has(authority)) {
            Ok(())
        } else {
            Err(ApiError::access_denied(format!(
                "Missing authority `{authority}`"
            )))
        }
    }

    /// `#oauth2.hasAnyScope('s')`
    pub fn require_scope(&self, scope: &str) -> Result<()> {
        if self.has_scope(scope) {
            Ok(())
        } else {
            Err(ApiError::access_denied(format!("Missing scope `{scope}`")))
        }
    }

    pub fn require_user(&self) -> Result<i64> {
        self.uid()
            .ok_or_else(|| ApiError::unauthenticated("Client-only token cannot act as a user"))
    }
}

impl FromRequestParts<SharedState> for Auth {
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
            .ok_or_else(|| ApiError::unauthenticated("Full authentication is required to access this resource"))?;

        load_auth(state, &token).await
    }
}

/// Optional authentication, used by endpoints that behave differently when a token is present.
pub struct MaybeAuth(pub Option<Auth>);

impl FromRequestParts<SharedState> for MaybeAuth {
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
            .map(|value| value.trim().to_string());
        match token {
            Some(token) if !token.is_empty() => match load_auth(state, &token).await {
                Ok(auth) => Ok(MaybeAuth(Some(auth))),
                Err(_) => Ok(MaybeAuth(None)),
            },
            _ => Ok(MaybeAuth(None)),
        }
    }
}

/// Helper used by handlers that must answer `403 / code 1` when no token is supplied.
pub fn unauthorized() -> ApiError {
    ApiError {
        message: crate::error::code_message(code::UNAUTHORIZED).to_string(),
        code: code::UNAUTHORIZED,
        details: Some("Full authentication is required to access this resource".into()),
        status_override: Some(403),
    }
}