//! v2 domain payloads (REST JSON is snake_case; identifiers travel as strings).

pub mod id;
pub mod time;

pub use id::{id_opt, id_vec_opt};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Helper used by `chrono` conversions in tests and handlers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JsonTime(pub DateTime<Utc>);

/// User status.
pub const USER_ACTIVE: i16 = 0;
pub const USER_DISABLED: i16 = 1;

/// Application status.
pub const APP_ACTIVE: i16 = 0;
pub const APP_DISABLED: i16 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OwnerType {
    User,
    Group,
}

impl OwnerType {
    pub fn as_i16(self) -> i16 {
        match self {
            OwnerType::User => 0,
            OwnerType::Group => 1,
        }
    }

    pub fn from_i16(value: i16) -> Self {
        if value == 1 {
            OwnerType::Group
        } else {
            OwnerType::User
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MemberRole {
    Owner,
    Member,
}

impl MemberRole {
    pub fn as_i16(self) -> i16 {
        match self {
            MemberRole::Owner => 0,
            MemberRole::Member => 1,
        }
    }

    pub fn from_i16(value: i16) -> Self {
        if value == 0 {
            MemberRole::Owner
        } else {
            MemberRole::Member
        }
    }
}

/// Minimal user representation used inside groups/grants.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRef {
    #[serde(with = "id_opt")]
    pub uid: Option<i64>,
    pub username: String,
    pub display_name: String,
    pub avatar: Option<String>,
}

/// `GET /v2/me`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    #[serde(with = "id_opt")]
    pub uid: Option<i64>,
    pub username: String,
    pub display_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub avatar: Option<String>,
    pub email_verified: bool,
    pub phone_verified: bool,
    pub status: i16,
    #[serde(with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
    /// Group memberships (only filled for `/v2/me` and `/v2/me/groups`).
    pub groups: Option<Vec<GroupRef>>,
    pub is_platform_admin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupRef {
    #[serde(with = "id_opt")]
    pub gid: Option<i64>,
    pub slug: String,
    pub name: String,
    pub role: MemberRole,
    /// URL of the organisation logo, when one has been uploaded.
    pub logo: Option<String>,
}

/// Organization.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Group {
    #[serde(with = "id_opt")]
    pub gid: Option<i64>,
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
    pub is_public: bool,
    #[serde(with = "id_opt")]
    pub owner_id: Option<i64>,
    /// Role of the *requesting* user, if a member.
    pub role: Option<MemberRole>,
    /// URL of the organisation logo, when one has been uploaded.
    pub logo: Option<String>,
    pub member_count: i64,
    pub app_count: i64,
    #[serde(with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupMember {
    #[serde(flatten)]
    pub user: UserRef,
    pub role: MemberRole,
    #[serde(with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
}

/// Owner of an application.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppOwner {
    #[serde(rename = "type")]
    pub kind: OwnerType,
    #[serde(with = "id_opt")]
    pub id: Option<i64>,
    pub name: String,
    pub slug: Option<String>,
}

/// OAuth client.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct App {
    #[serde(with = "id_opt")]
    pub aid: Option<i64>,
    pub client_id: String,
    pub name: String,
    pub description: Option<String>,
    /// Free-form metadata carried over from v1 (`additionalInformation`).
    #[serde(default)]
    pub additional_information: serde_json::Value,
    pub owner: AppOwner,
    pub redirect_uris: Vec<String>,
    pub grant_types: Vec<String>,
    pub scopes: Vec<String>,
    pub is_public: bool,
    pub access_token_ttl: i32,
    pub refresh_token_ttl: i32,
    pub status: i16,
    pub logo: Option<String>,
    #[serde(with = "id_opt")]
    pub created_by: Option<i64>,
    /// Whether this client has a secret configured (the secret itself is never returned).
    pub has_secret: bool,
    #[serde(with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}

/// Returned exactly once: on creation and on secret rotation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppWithSecret {
    #[serde(flatten)]
    pub app: App,
    pub client_secret: String,
}

/// A user's consent for an app (`/v2/me/grants`, `/v2/apps/{aid}/grants`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Grant {
    #[serde(with = "id_opt")]
    pub id: Option<i64>,
    #[serde(with = "id_opt")]
    pub aid: Option<i64>,
    pub client_id: String,
    pub app_name: String,
    pub owner: AppOwner,
    pub scopes: Vec<String>,
    #[serde(with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(with = "time::opt")]
    pub last_used_at: Option<DateTime<Utc>>,
}

/// Token response (OAuth2 wire format, snake_case by definition).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TokenResponse {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// Persisted token record (Redis).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenRecord {
    pub access_token: String,
    pub refresh_token: Option<String>,
    /// Epoch milliseconds; `0` = non-expiring.
    pub expiration: i64,
    pub app_id: i64,
    pub client_id: String,
    pub user_id: Option<i64>,
    pub session_id: Option<String>,
    pub grant_id: Option<i64>,
    /// Group that owns the app (used for the `gid` claim), if any.
    pub group_id: Option<i64>,
    /// When the user authenticated (seconds since epoch).
    #[serde(default)]
    pub auth_time: i64,
    pub scope: Vec<String>,
    /// RFC 8707 resource indicators this token is bound to.
    #[serde(default)]
    pub resources: Vec<String>,
}

impl TokenRecord {
    pub fn expires_in(&self) -> i64 {
        if self.expiration <= 0 {
            return -1;
        }
        let left = self.expiration - Utc::now().timestamp_millis();
        if left < 0 {
            0
        } else {
            left / 1000
        }
    }

    pub fn is_expired(&self) -> bool {
        self.expiration > 0 && self.expiration <= Utc::now().timestamp_millis()
    }

    pub fn to_response(&self) -> TokenResponse {
        TokenResponse {
            access_token: self.access_token.clone(),
            token_type: "Bearer".to_string(),
            expires_in: self.expires_in(),
            refresh_token: self.refresh_token.clone(),
            scope: if self.scope.is_empty() {
                None
            } else {
                Some(self.scope.join(" "))
            },
            extra: Default::default(),
        }
    }
}

/// Pending authorization request (Redis, keyed by browser session id).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingAuthorization {
    #[serde(default)]
    pub auth_time: i64,
    #[serde(default)]
    pub response_mode: Option<String>,
    pub client_id: String,
    pub app_id: i64,
    pub group_id: Option<i64>,
    pub redirect_uri: String,
    pub scope: Vec<String>,
    pub state: Option<String>,
    pub nonce: Option<String>,
    pub code_challenge: Option<String>,
    pub code_challenge_method: Option<String>,
    pub user_id: i64,
    pub response_type: String,
    /// RFC 8707 resource indicators requested by the client.
    #[serde(default)]
    pub resources: Vec<String>,
}

/// Authorization code (Redis).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredCode {
    pub user_id: i64,
    pub app_id: i64,
    pub client_id: String,
    pub group_id: Option<i64>,
    pub grant_id: Option<i64>,
    pub redirect_uri: String,
    pub scope: Vec<String>,
    pub nonce: Option<String>,
    pub code_challenge: Option<String>,
    pub code_challenge_method: Option<String>,
    /// When the user authenticated (seconds since epoch), used for `auth_time` and `max_age`.
    #[serde(default)]
    pub auth_time: i64,
    /// How the authorization response is delivered: `query` or `form_post`.
    #[serde(default)]
    pub response_mode: Option<String>,
    /// RFC 8707 resource indicators granted with this code.
    #[serde(default)]
    pub resources: Vec<String>,
}

/// Cursor pagination envelope used by every list endpoint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

impl<T> Page<T> {
    pub fn new(items: Vec<T>, next_cursor: Option<String>) -> Self {
        Self { items, next_cursor }
    }
}
