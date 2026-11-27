//! Domain payloads shared by the HTTP layer and the persistence layer.
//!
//! Field names and nullability follow the legacy Jackson models, including the
//! `ToStringSerializer` behaviour that renders every `Long` identifier as a JSON string.

pub mod client;
pub mod id;
pub mod rbac;
pub mod time;
pub mod token;
pub mod user;

pub use client::{
    AuthorizationClient, AuthorizationClientScope, AuthorizationResponse, Client, ClientScope,
};
pub use id::{id_opt, id_vec, id_vec_opt};
pub use rbac::{Authority, GrantType, Resource, Role, Scope};
pub use token::{
    record_from_claims, token_claims, AuthUser, Authentication, OAuth2AccessToken, TokenForm,
    TokenRecord,
};
pub use user::{PublicUser, QueryResults, User, UserRole, UserRoleClient};

use chrono::{DateTime, Utc};

/// A timestamp wrapper that accepts epoch milliseconds or RFC3339 strings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JsonTime(pub DateTime<Utc>);

impl JsonTime {
    pub fn now() -> Self {
        Self(Utc::now())
    }

    pub fn into_inner(self) -> DateTime<Utc> {
        self.0
    }
}

impl From<DateTime<Utc>> for JsonTime {
    fn from(v: DateTime<Utc>) -> Self {
        Self(v)
    }
}