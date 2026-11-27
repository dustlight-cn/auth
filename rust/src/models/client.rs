//! Client (application) payloads: `Client`, `ClientScope`, `AuthorizationResponse`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{id_opt, id_vec_opt, time};

/// Full application details (`DefaultClient`).
///
/// `secret` is intentionally absent: `DefaultClient#getClientSecret()` is `@JsonIgnore`d in the
/// legacy model, so secrets are only ever returned by the "regenerate secret" endpoints.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Client {
    #[serde(default, with = "id_opt")]
    pub uid: Option<i64>,
    pub cid: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub logo: Option<String>,
    pub status: Option<i32>,
    #[serde(default, with = "id_vec_opt")]
    pub members: Option<Vec<i64>>,
    pub scopes: Option<Vec<ClientScope>>,
    pub authorities: Option<Vec<String>>,
    pub resources: Option<Vec<String>>,
    pub redirect_uri: Option<Vec<String>>,
    pub grant_types: Option<Vec<String>>,
    pub access_token_validity: Option<i32>,
    pub refresh_token_validity: Option<i32>,
    pub extra: Option<serde_json::Map<String, serde_json::Value>>,
    #[serde(default, with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}

impl Client {
    pub fn cid_str(&self) -> &str {
        self.cid.as_deref().unwrap_or_default()
    }

    pub fn has_authority(&self, authority: &str) -> bool {
        self.authorities
            .as_ref()
            .map(|list| list.iter().any(|a| a == authority))
            .unwrap_or(false)
    }

    pub fn scope_names(&self) -> Vec<String> {
        self.scopes
            .as_ref()
            .map(|scopes| scopes.iter().map(|s| s.name_str().to_string()).collect())
            .unwrap_or_default()
    }

    pub fn is_scoped(&self) -> bool {
        self.scopes.as_ref().map(|s| !s.is_empty()).unwrap_or(false)
    }

    /// `DefaultClient#isAutoApprove(String)`
    pub fn is_auto_approve(&self, scope: &str) -> bool {
        self.scopes
            .as_ref()
            .map(|scopes| {
                scopes
                    .iter()
                    .find(|s| s.name_str() == scope)
                    .map(|s| s.auto_approve_bool())
                    .unwrap_or(false)
            })
            .unwrap_or(false)
    }

    pub fn redirect_uris(&self) -> Vec<String> {
        self.redirect_uri.clone().unwrap_or_default()
    }

    pub fn grant_type_names(&self) -> Vec<String> {
        self.grant_types.clone().unwrap_or_default()
    }
}

/// A scope attached to an application (`ClientScope`): `{sid, name, subtitle, description, autoApprove}`.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct ClientScope {
    #[serde(default, with = "id_opt")]
    pub sid: Option<i64>,
    pub name: Option<String>,
    pub subtitle: Option<String>,
    pub description: Option<String>,
    pub auto_approve: Option<bool>,
}

impl ClientScope {
    pub fn name_str(&self) -> &str {
        self.name.as_deref().unwrap_or_default()
    }

    pub fn auto_approve_bool(&self) -> bool {
        self.auto_approve.unwrap_or(false)
    }
}

/// Scope entry of the authorization screen (`AuthorizationClientScope`):
/// `{name, subtitle, description, approved}`.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct AuthorizationClientScope {
    pub name: Option<String>,
    pub subtitle: Option<String>,
    pub description: Option<String>,
    pub approved: Option<bool>,
}

impl From<&ClientScope> for AuthorizationClientScope {
    fn from(s: &ClientScope) -> Self {
        Self {
            name: s.name.clone(),
            subtitle: s.subtitle.clone(),
            description: s.description.clone(),
            approved: Some(false),
        }
    }
}

/// Application entry of the authorization screen (`AuthorizationClient`); most `DefaultClient`
/// properties are `@JsonIgnore`d there, leaving identity, branding and the approved scopes.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct AuthorizationClient {
    pub cid: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub logo: Option<String>,
    pub status: Option<i32>,
    #[serde(default, with = "id_vec_opt")]
    pub members: Option<Vec<i64>>,
    pub scopes: Option<Vec<AuthorizationClientScope>>,
    #[serde(default, with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}

impl From<&Client> for AuthorizationClient {
    fn from(c: &Client) -> Self {
        Self {
            cid: c.cid.clone(),
            name: c.name.clone(),
            description: c.description.clone(),
            logo: c.logo.clone(),
            status: c.status,
            members: c.members.clone(),
            scopes: None,
            created_at: c.created_at,
            updated_at: c.updated_at,
        }
    }
}

/// Response of `GET/POST /v1/oauth/authorization`.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct AuthorizationResponse {
    pub client: Option<AuthorizationClient>,
    pub owner: Option<super::user::PublicUser>,
    pub redirect: Option<String>,
    pub count: Option<i64>,
    pub approved: bool,
}