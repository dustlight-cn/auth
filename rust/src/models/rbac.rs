//! RBAC payloads: `Role`, `Authority`, `Scope`, `GrantType`, `Resource`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{id_opt, time};

/// Role (`roles` table).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Role {
    #[serde(default, with = "id_opt")]
    pub rid: Option<i64>,
    pub role_name: Option<String>,
    pub role_description: Option<String>,
    #[serde(default, with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}

impl Role {
    pub fn name_str(&self) -> &str {
        self.role_name.as_deref().unwrap_or_default()
    }
}

/// Authority (`authorities` table).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Authority {
    #[serde(default, with = "id_opt")]
    pub aid: Option<i64>,
    pub authority_name: Option<String>,
    pub authority_description: Option<String>,
    #[serde(default, with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}

impl Authority {
    pub fn name_str(&self) -> &str {
        self.authority_name.as_deref().unwrap_or_default()
    }
}

/// OAuth2 scope (`scopes` table).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Scope {
    #[serde(default, with = "id_opt")]
    pub sid: Option<i64>,
    pub name: Option<String>,
    pub subtitle: Option<String>,
    pub description: Option<String>,
    #[serde(default, with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}

impl Scope {
    pub fn name_str(&self) -> &str {
        self.name.as_deref().unwrap_or_default()
    }
}

/// OAuth2 grant type (`types` table).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct GrantType {
    #[serde(default, with = "id_opt")]
    pub tid: Option<i64>,
    pub name: Option<String>,
    pub description: Option<String>,
    #[serde(default, with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}

impl GrantType {
    pub fn name_str(&self) -> &str {
        self.name.as_deref().unwrap_or_default()
    }
}

/// Resource server (`resources` table). `rid` is a string, unlike the other identifiers.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Resource {
    pub rid: Option<String>,
    pub name: Option<String>,
    #[serde(default, with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}