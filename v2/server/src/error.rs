//! API error type mirroring the legacy Java `ErrorEnum` + `ExceptionController` mapping.
//!
//! Every error serializes as `{"message": "...", "code": N, "details": "..."}` and the HTTP
//! status is derived from the numeric code exactly like the legacy `ExceptionController`.

use axum::{
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;

/// Error codes, kept identical to `cn.dustlight.auth.ErrorEnum`.
pub mod code {
    pub const NO_ERRORS: i32 = -1;
    pub const UNKNOWN: i32 = 0;
    pub const UNAUTHORIZED: i32 = 1;
    pub const ACCESS_DENIED: i32 = 2;
    pub const SIGN_IN_FAIL: i32 = 3;
    pub const REGISTER_FAIL: i32 = 4;
    pub const VERIFY_FAIL: i32 = 5;
    pub const OAUTH_ERROR: i32 = 10;

    pub const INPUT_INVALID: i32 = 1000;
    pub const EMAIL_INVALID: i32 = 1001;
    pub const USERNAME_INVALID: i32 = 1002;
    pub const PASSWORD_INVALID: i32 = 1003;
    pub const PHONE_INVALID: i32 = 1004;
    pub const CODE_INVALID: i32 = 1005;
    pub const CAPTCHA_INVALID: i32 = 1006;
    pub const TOO_MANY_REQUESTS: i32 = 9000;

    pub const RESOURCE_NOT_FOUND: i32 = 2000;
    pub const EMAIL_NOT_FOUND: i32 = 2001;
    pub const USER_NOT_FOUND: i32 = 2002;
    pub const CLIENT_NOT_FOUND: i32 = 2003;
    pub const PHONE_NOT_FOUND: i32 = 2004;

    pub const RESOURCE_EXISTS: i32 = 3000;
    pub const EMAIL_EXISTS: i32 = 3001;
    pub const USER_EXISTS: i32 = 3002;
    pub const CLIENT_EXISTS: i32 = 3003;
    pub const PHONE_EXISTS: i32 = 3004;

    pub const CREATE_RESOURCE_FAIL: i32 = 4000;
    pub const CREATE_USER_FAIL: i32 = 4001;
    pub const CREATE_ROLE_FAIL: i32 = 4002;
    pub const CREATE_AUTHORITY_FAIL: i32 = 4003;
    pub const CREATE_SCOPE_FAIL: i32 = 4004;
    pub const CREATE_CLIENT_FAIL: i32 = 4005;
    pub const CREATE_GRANT_TYPE_FAIL: i32 = 4006;

    pub const UPDATE_RESOURCE_FAIL: i32 = 5000;
    pub const UPDATE_USER_FAIL: i32 = 5001;
    pub const UPDATE_ROLE_FAIL: i32 = 5002;
    pub const UPDATE_AUTHORITY_FAIL: i32 = 5003;
    pub const UPDATE_SCOPE_FAIL: i32 = 5004;
    pub const UPDATE_CLIENT_FAIL: i32 = 5005;
    pub const UPDATE_GRANT_TYPE_FAIL: i32 = 5006;
    pub const UPDATE_PASSWORD_FAIL_EMAIL_OR_PHONE_NOT_EXIST: i32 = 5007;
    pub const UPDATE_PASSWORD_FAIL_ORIGINAL_PASSWORD: i32 = 5008;

    pub const DELETE_RESOURCE_FAIL: i32 = 6000;
    pub const DELETE_USER_FAIL: i32 = 6001;
    pub const DELETE_ROLE_FAIL: i32 = 6002;
    pub const DELETE_AUTHORITY_FAIL: i32 = 6003;
    pub const DELETE_SCOPE_FAIL: i32 = 6004;
    pub const DELETE_CLIENT_FAIL: i32 = 6005;
    pub const DELETE_GRANT_TYPE_FAIL: i32 = 6006;
    pub const DELETE_USER_AVATAR_FAIL: i32 = 6007;
    pub const DELETE_USER_TOKEN_FAIL: i32 = 6008;
    pub const DELETE_CLIENT_LOGO_FAIL: i32 = 6009;
}

/// Default English messages, identical to `ErrorEnum` in the Java implementation.
pub fn code_message(code: i32) -> &'static str {
    use code::*;
    match code {
        NO_ERRORS => "No errors",
        UNKNOWN => "Unknown error",
        UNAUTHORIZED => "Unauthorized",
        ACCESS_DENIED => "Access denied",
        SIGN_IN_FAIL => "Sign in fail",
        REGISTER_FAIL => "Register fail",
        VERIFY_FAIL => "Verify fail",
        OAUTH_ERROR => "OAuth2 Error",
        INPUT_INVALID => "Input invalid",
        EMAIL_INVALID => "Email invalid",
        USERNAME_INVALID => "Username invalid",
        PASSWORD_INVALID => "Password invalid",
        PHONE_INVALID => "Phone invalid",
        CODE_INVALID => "Code invalid",
        CAPTCHA_INVALID => "Captcha invalid",
        TOO_MANY_REQUESTS => "Too many requests",
        RESOURCE_NOT_FOUND => "Resource not found",
        EMAIL_NOT_FOUND => "Email not found",
        USER_NOT_FOUND => "User not found",
        CLIENT_NOT_FOUND => "Client not found",
        PHONE_NOT_FOUND => "Phone not found",
        RESOURCE_EXISTS => "Resource already exists",
        EMAIL_EXISTS => "Email already exists",
        USER_EXISTS => "User already exists",
        CLIENT_EXISTS => "Client already exists",
        PHONE_EXISTS => "Phone already exists",
        CREATE_RESOURCE_FAIL => "Fail to create resource",
        CREATE_USER_FAIL => "Fail to create user",
        CREATE_ROLE_FAIL => "Fail to create role",
        CREATE_AUTHORITY_FAIL => "Fail to create authority",
        CREATE_SCOPE_FAIL => "Fail to create scope",
        CREATE_CLIENT_FAIL => "Fail to create client",
        CREATE_GRANT_TYPE_FAIL => "Fail to create grant type",
        UPDATE_RESOURCE_FAIL => "Fail to update resource",
        UPDATE_USER_FAIL => "Fail to update user",
        UPDATE_ROLE_FAIL => "Fail to update role",
        UPDATE_AUTHORITY_FAIL => "Fail to update authority",
        UPDATE_SCOPE_FAIL => "Fail to update scope",
        UPDATE_CLIENT_FAIL => "Fail to update client",
        UPDATE_GRANT_TYPE_FAIL => "Fail to update grant type",
        UPDATE_PASSWORD_FAIL_EMAIL_OR_PHONE_NOT_EXIST => "Fail to update password",
        UPDATE_PASSWORD_FAIL_ORIGINAL_PASSWORD => "Fail to update password",
        DELETE_RESOURCE_FAIL => "Fail to delete resource",
        DELETE_USER_FAIL => "Fail to delete user",
        DELETE_ROLE_FAIL => "Fail to delete role",
        DELETE_AUTHORITY_FAIL => "Fail to delete authority",
        DELETE_SCOPE_FAIL => "Fail to delete scope",
        DELETE_CLIENT_FAIL => "Fail to delete client",
        DELETE_GRANT_TYPE_FAIL => "Fail to delete grant type",
        DELETE_USER_AVATAR_FAIL => "Fail to delete user's avatar",
        DELETE_USER_TOKEN_FAIL => "Fail to delete user's token",
        DELETE_CLIENT_LOGO_FAIL => "Fail to delete client's logo",
        _ => "Unknown error",
    }
}

/// The single error type used across the application.
#[derive(Debug, Clone, Serialize)]
pub struct ApiError {
    pub message: String,
    pub code: i32,
    pub details: Option<String>,
    #[serde(skip)]
    pub status_override: Option<u16>,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.details {
            Some(d) => write!(f, "{} (code={}): {}", self.message, self.code, d),
            None => write!(f, "{} (code={})", self.message, self.code),
        }
    }
}

impl std::error::Error for ApiError {}

impl ApiError {
    pub fn new(code: i32) -> Self {
        Self {
            message: code_message(code).to_string(),
            code,
            details: None,
            status_override: None,
        }
    }

    pub fn details(code: i32, details: impl Into<String>) -> Self {
        Self {
            details: Some(details.into()),
            ..Self::new(code)
        }
    }

    /// `ErrorEnum.UNAUTHORIZED.throwException()` -- HTTP 401 via the exception controller.
    pub fn unauthorized() -> Self {
        Self::new(code::UNAUTHORIZED)
    }

    /// Missing / invalid bearer token produced by the security filter. The legacy security
    /// handlers always answered `403 Forbidden` for this case (`HandlerConfiguration`).
    /// 401: missing, expired or invalid credentials. The console relies on this status to
    /// refresh the token or send the user back to the sign-in page.
    pub fn unauthenticated(details: impl Into<String>) -> Self {
        Self::details(code::UNAUTHORIZED, details)
    }

    pub fn access_denied(details: impl Into<String>) -> Self {
        Self::details(code::ACCESS_DENIED, details)
    }

    pub fn oauth(details: impl Into<String>) -> Self {
        Self::details(code::OAUTH_ERROR, details)
    }

    pub fn not_found() -> Self {
        Self::new(code::RESOURCE_NOT_FOUND)
    }

    pub fn user_not_found() -> Self {
        Self::new(code::USER_NOT_FOUND)
    }

    pub fn client_not_found() -> Self {
        Self::new(code::CLIENT_NOT_FOUND)
    }

    pub fn input_invalid(details: impl Into<String>) -> Self {
        Self::details(code::INPUT_INVALID, details)
    }

    /// Captcha failures surfaced as `CODE_INVALID` (HTTP 400), like `CaptchaException`.
    pub fn captcha(details: impl Into<String>) -> Self {
        Self::details(code::CODE_INVALID, details)
    }

    /// Unexpected server-side failure: the legacy `ExceptionController` answered these
    /// through its `Throwable` handler with HTTP 500 and `code = 0`.
    pub fn internal(details: impl Into<String>) -> Self {
        Self {
            status_override: Some(500),
            ..Self::details(code::UNKNOWN, details)
        }
    }

    pub fn method_not_allowed() -> Self {
        Self {
            status_override: Some(405),
            ..Self::details(code::INPUT_INVALID, "method not allowed")
        }
    }

    /// Requests whose JSON body exceeds the configured limit.
    pub fn payload_too_large(details: impl Into<String>) -> Self {
        Self {
            status_override: Some(413),
            ..Self::details(code::INPUT_INVALID, details)
        }
    }

    /// HTTP status derived from the error code, mirroring `ExceptionController#onErrorException`.
    pub fn status(&self) -> StatusCode {
        if let Some(s) = self.status_override {
            return StatusCode::from_u16(s).unwrap_or(StatusCode::BAD_REQUEST);
        }
        match self.code {
            -1 => StatusCode::OK,
            1 => StatusCode::UNAUTHORIZED,
            2 => StatusCode::FORBIDDEN,
            2000..=2999 => StatusCode::NOT_FOUND,
            3000..=3999 => StatusCode::CONFLICT,
            9000 => StatusCode::TOO_MANY_REQUESTS,
            _ => StatusCode::BAD_REQUEST,
        }
    }

    pub fn is_auth_error(&self) -> bool {
        self.code == code::UNAUTHORIZED
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status();
        if self.code == 0 {
            tracing::error!(code = self.code, error = %self, "request failed");
        } else {
            tracing::debug!(code = self.code, error = %self, "request rejected");
        }
        let mut response = (
            status,
            [(header::CONTENT_TYPE, "application/json; charset=UTF-8")],
            Json(self),
        )
            .into_response();
        if status == StatusCode::TOO_MANY_REQUESTS {
            // tell the client how long to wait before retrying (rate limit windows are minutes)
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, "60".parse().expect("static header"));
        }
        if status == StatusCode::UNAUTHORIZED {
            // RFC 6750: tell clients this was a bearer token problem
            response.headers_mut().insert(
                header::WWW_AUTHENTICATE,
                "Bearer error=\"invalid_token\""
                    .parse()
                    .expect("static header"),
            );
        }
        response
    }
}

fn pg_code(e: &sqlx::Error) -> Option<String> {
    match e {
        sqlx::Error::Database(db) => db.code().map(|c| c.to_string()),
        _ => None,
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        Self::internal(format!("database error: {e}"))
    }
}

impl From<redis::RedisError> for ApiError {
    fn from(e: redis::RedisError) -> Self {
        Self::internal(format!("cache error: {e}"))
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(e: serde_json::Error) -> Self {
        Self::internal(format!("json error: {e}"))
    }
}

impl From<std::io::Error> for ApiError {
    fn from(e: std::io::Error) -> Self {
        Self::internal(format!("io error: {e}"))
    }
}

/// True when the error is a unique-violation raised by PostgreSQL.
pub fn is_unique_violation(e: &sqlx::Error) -> bool {
    pg_code(e).as_deref() == Some("23505")
}

/// True when the error is a foreign-key violation raised by PostgreSQL.
pub fn is_foreign_key_violation(e: &sqlx::Error) -> bool {
    pg_code(e).as_deref() == Some("23503")
}

pub type Result<T, E = ApiError> = std::result::Result<T, E>;

/// `bail!(code::USER_NOT_FOUND)` / `bail!(code::INPUT_INVALID, "msg {}", x)`
#[macro_export]
macro_rules! bail {
    ($code:expr) => {
        return Err($crate::error::ApiError::new($code))
    };
    ($code:expr, $($arg:tt)+) => {
        return Err($crate::error::ApiError::details($code, format!($($arg)+)))
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;

    #[test]
    fn status_is_derived_from_the_code() {
        assert_eq!(
            ApiError::new(code::UNAUTHORIZED).status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            ApiError::new(code::ACCESS_DENIED).status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            ApiError::new(code::USER_NOT_FOUND).status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            ApiError::new(code::USER_EXISTS).status(),
            StatusCode::CONFLICT
        );
        assert_eq!(
            ApiError::new(code::TOO_MANY_REQUESTS).status(),
            StatusCode::TOO_MANY_REQUESTS
        );
        assert_eq!(
            ApiError::new(code::INPUT_INVALID).status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            ApiError::internal("boom").status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[test]
    fn messages_match_the_legacy_enum() {
        assert_eq!(code_message(code::CODE_INVALID), "Code invalid");
        assert_eq!(code_message(code::CAPTCHA_INVALID), "Captcha invalid");
    }
}
