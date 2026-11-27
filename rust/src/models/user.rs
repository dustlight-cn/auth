//! User related payloads (`User`, `PublicUser`, `UserRole`, `QueryResults`).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{id_opt, time};

/// Full user details -- `UserResource#getUser` / `UserController#getTokenUser`.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct User {
    #[serde(default, with = "id_opt")]
    pub uid: Option<i64>,
    pub username: Option<String>,
    pub nickname: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub avatar: Option<String>,
    pub gender: Option<i32>,
    pub enabled: Option<bool>,
    #[serde(default, with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub account_expired_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub credentials_expired_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub unlocked_at: Option<DateTime<Utc>>,
    pub roles: Option<Vec<UserRole>>,
    pub authorities: Option<Vec<String>>,
    pub account_non_expired: Option<bool>,
    pub account_non_locked: Option<bool>,
    pub credentials_non_expired: Option<bool>,
}

impl User {
    pub fn uid(&self) -> i64 {
        self.uid.unwrap_or_default()
    }

    pub fn username_str(&self) -> &str {
        self.username.as_deref().unwrap_or_default()
    }

    /// Nickname falls back to the username, exactly like the web client after sign-in.
    pub fn effective_nickname(&self) -> String {
        self.nickname
            .clone()
            .filter(|n| !n.is_empty())
            .or_else(|| self.username.clone())
            .unwrap_or_default()
    }

    /// Granted authorities derived from the roles, matching `DefaultUser#getAuthorities`.
    pub fn collect_authorities(roles: &[UserRole]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for role in roles {
            if role.is_expired() {
                continue;
            }
            for a in &role.authorities {
                if !out.iter().any(|x| x == a) {
                    out.push(a.clone());
                }
            }
            if let Some(name) = role.role_name.as_deref() {
                if name.is_empty() {
                    continue;
                }
                let granted = if name.starts_with("ROLE_") {
                    name.to_string()
                } else {
                    format!("ROLE_{name}")
                };
                if !out.iter().any(|x| x == &granted) {
                    out.push(granted);
                }
            }
        }
        out
    }
}

/// Public projection -- `PublicUser` hides credentials, contact data and roles.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct PublicUser {
    #[serde(default, with = "id_opt")]
    pub uid: Option<i64>,
    pub username: Option<String>,
    pub nickname: Option<String>,
    pub avatar: Option<String>,
    pub gender: Option<i32>,
    pub enabled: Option<bool>,
    #[serde(default, with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub unlocked_at: Option<DateTime<Utc>>,
    pub account_non_expired: Option<bool>,
    pub account_non_locked: Option<bool>,
    pub credentials_non_expired: Option<bool>,
}

impl From<&User> for PublicUser {
    fn from(u: &User) -> Self {
        Self {
            uid: u.uid,
            username: u.username.clone(),
            nickname: u.nickname.clone(),
            avatar: u.avatar.clone(),
            gender: u.gender,
            enabled: u.enabled,
            created_at: u.created_at,
            unlocked_at: u.unlocked_at,
            account_non_expired: u.account_non_expired,
            account_non_locked: u.account_non_locked,
            credentials_non_expired: u.credentials_non_expired,
        }
    }
}

/// Role granted to a user (`UserRole`). `authorities` is `@JsonIgnore` in the legacy model.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct UserRole {
    #[serde(default, with = "id_opt")]
    pub rid: Option<i64>,
    pub role_name: Option<String>,
    pub role_description: Option<String>,
    #[serde(default, with = "time::opt")]
    pub expired_at: Option<DateTime<Utc>>,
    pub expired: Option<bool>,
    #[serde(skip)]
    pub authorities: Vec<String>,
}

impl UserRole {
    pub fn new(rid: i64, role_name: impl Into<String>) -> Self {
        Self {
            rid: Some(rid),
            role_name: Some(role_name.into()),
            ..Default::default()
        }
    }

    pub fn is_expired(&self) -> bool {
        self.expired_at.map(|t| t < Utc::now()).unwrap_or(false)
    }
}

/// `UserRoleClient` -- a client the user holds roles in, with the role count.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct UserRoleClient {
    #[serde(default, with = "id_opt")]
    pub uid: Option<i64>,
    pub cid: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub logo: Option<String>,
    pub status: Option<i32>,
    #[serde(with = "super::id_vec_opt")]
    pub members: Option<Vec<i64>>,
    pub scopes: Option<Vec<super::client::ClientScope>>,
    pub count: Option<i32>,
    #[serde(default, with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}

/// `QueryResults<T>` wrapper: `{count, data}`.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct QueryResults<T> {
    pub count: i32,
    pub data: Vec<T>,
}

impl<T> QueryResults<T> {
    pub fn new(data: Vec<T>, count: i32) -> Self {
        Self { count, data }
    }
}