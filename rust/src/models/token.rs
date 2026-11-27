//! OAuth2 token payloads plus the authentication record persisted in Redis / encoded in JWTs.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::user::UserRole;

/// The authenticated principal snapshot stored with a token (`DefaultUser` at creation time).
/// Keeping the snapshot makes `userinfo` work for stateless JWT access tokens too.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct AuthUser {
    pub uid: i64,
    pub username: String,
    #[serde(default)]
    pub nickname: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub gender: i32,
    #[serde(default)]
    pub updated_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub authorities: Vec<String>,
    #[serde(default)]
    pub roles: Vec<UserRole>,
}

/// `OAuth2Request` + user authentication: the persisted authentication of an access token.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Authentication {
    pub client_id: String,
    #[serde(default)]
    pub scope: Vec<String>,
    #[serde(default)]
    pub client_authorities: Vec<String>,
    #[serde(default)]
    pub resource_ids: Vec<String>,
    #[serde(default)]
    pub user: Option<AuthUser>,
    /// Original request parameters (needed for the OIDC `nonce` claim).
    #[serde(default)]
    pub request_params: std::collections::BTreeMap<String, String>,
}

impl Authentication {
    pub fn is_client_only(&self) -> bool {
        self.user.is_none()
    }

    pub fn username(&self) -> Option<&str> {
        self.user.as_ref().map(|u| u.username.as_str())
    }

    pub fn uid(&self) -> Option<i64> {
        self.user.as_ref().map(|u| u.uid)
    }
}

/// An issued access token together with its authentication record.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct TokenRecord {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    /// Expiration as epoch milliseconds (0 = non-expiring).
    #[serde(default)]
    pub expiration: i64,
    pub auth: Authentication,
    #[serde(default)]
    pub additional: Map<String, Value>,
}

impl TokenRecord {
    pub fn expires_in(&self) -> i64 {
        if self.expiration <= 0 {
            return -1;
        }
        let left = self.expiration - Utc::now().timestamp_millis();
        if left < 0 { 0 } else { left / 1000 }
    }

    pub fn is_expired(&self) -> bool {
        self.expiration > 0 && self.expiration <= Utc::now().timestamp_millis()
    }
}

/// Wire format of `POST /v1/oauth/token`, `POST /v1/token`, `POST /v1/jws`
/// (`OAuth2AccessTokenJackson2Serializer`: snake_case, space separated scopes,
/// additional information flattened inline).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct OAuth2AccessToken {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl OAuth2AccessToken {
    pub fn from_record(record: &TokenRecord) -> Self {
        let mut extra = record.additional.clone();
        extra.remove("access_token");
        Self {
            access_token: record.access_token.clone(),
            token_type: "bearer".to_string(),
            expires_in: record.expires_in(),
            refresh_token: record.refresh_token.clone(),
            scope: if record.auth.scope.is_empty() {
                None
            } else {
                Some(record.auth.scope.join(" "))
            },
            extra,
        }
    }
}

/// `TokenForm` for `POST /v1/token/validity` (application/x-www-form-urlencoded).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct TokenForm {
    pub token: Option<String>,
}

/// Bearer token claims used both by `GET /v1/token/validity` and the JWT encoding.
///
/// Mirrors `DefaultAccessTokenConverter#convertAccessToken` +
/// `AuthUserAuthenticationConverter#convertUserAuthentication` + `OpenIdAccessTokenConverter`.
pub fn token_claims(record: &TokenRecord, is_member: bool) -> Map<String, Value> {
    let mut claims = Map::new();
    let auth = &record.auth;

    if let Some(user) = &auth.user {
        claims.insert("user_name".into(), Value::String(user.username.clone()));
        if !user.authorities.is_empty() {
            claims.insert(
                "authorities".into(),
                Value::Array(
                    user.authorities
                        .iter()
                        .map(|a| Value::String(a.clone()))
                        .collect(),
                ),
            );
        }
        claims.insert("username".into(), Value::String(user.uid.to_string()));
    } else if !auth.client_authorities.is_empty() {
        claims.insert(
            "authorities".into(),
            Value::Array(
                auth.client_authorities
                    .iter()
                    .map(|a| Value::String(a.clone()))
                    .collect(),
            ),
        );
    }

    if !auth.scope.is_empty() {
        claims.insert(
            "scope".into(),
            Value::Array(
                auth.scope
                    .iter()
                    .map(|s| Value::String(s.clone()))
                    .collect(),
            ),
        );
    }

    if record.expiration > 0 {
        claims.insert("exp".into(), Value::from(record.expiration / 1000));
    }

    for (k, v) in record.additional.iter() {
        claims.insert(k.clone(), v.clone());
    }

    claims.insert("client_id".into(), Value::String(auth.client_id.clone()));
    if !auth.resource_ids.is_empty() {
        claims.insert(
            "aud".into(),
            Value::Array(
                auth.resource_ids
                    .iter()
                    .map(|s| Value::String(s.clone()))
                    .collect(),
            ),
        );
    }

    // --- OpenIdAccessTokenConverter ---
    claims.insert("active".into(), Value::Bool(true));
    claims.insert("member".into(), Value::Bool(is_member));

    if auth.scope.iter().any(|s| s == "openid") {
        if let Some(user) = &auth.user {
            claims.insert("sub".into(), Value::String(user.username.clone()));
            if let Some(nonce) = auth.request_params.get("nonce") {
                claims.insert("nonce".into(), Value::String(nonce.clone()));
            }
            if auth.scope.iter().any(|s| s == "profile") {
                if let Some(nickname) = user.nickname.clone().filter(|n| !n.is_empty()) {
                    claims.insert("name".into(), Value::String(nickname));
                }
                claims.insert(
                    "preferred_username".into(),
                    Value::String(user.username.clone()),
                );
                if let Some(avatar) = user.avatar.clone().filter(|a| !a.is_empty()) {
                    claims.insert("picture".into(), Value::String(avatar));
                }
                if user.gender != 0 {
                    let gender = match user.gender {
                        1 => "male",
                        2 => "female",
                        _ => "other",
                    };
                    claims.insert("gender".into(), Value::String(gender.to_string()));
                }
                if let Some(updated) = user.updated_at {
                    claims.insert("updated_at".into(), Value::from(updated.timestamp()));
                }
            }
            if auth.scope.iter().any(|s| s == "email") {
                if let Some(email) = user.email.clone().filter(|e| !e.is_empty()) {
                    claims.insert("email".into(), Value::String(email));
                    claims.insert("email_verified".into(), Value::Bool(true));
                }
            }
            if auth.scope.iter().any(|s| s == "phone") {
                if let Some(phone) = user.phone.clone().filter(|p| !p.is_empty()) {
                    claims.insert("phone_number".into(), Value::String(phone));
                    claims.insert("phone_number_verified".into(), Value::Bool(true));
                }
            }
        }
    }

    if let Some(v) = record.additional.get("iss") {
        claims.insert("iss".into(), v.clone());
    }
    if let Some(v) = record.additional.get("aud") {
        claims.insert("aud".into(), v.clone());
    }
    if let Some(v) = record.additional.get("sub") {
        claims.insert("sub".into(), v.clone());
    }

    claims
}

/// Rebuild a token record from JWT claims (stateless access token path).
pub fn record_from_claims(claims: &Map<String, Value>) -> Option<TokenRecord> {
    // `JwtAccessTokenConverter` stores the opaque token id in the `jti` claim.
    let access_token = claims
        .get("jti")
        .or_else(|| claims.get("access_token"))?
        .as_str()?
        .to_string();
    let client_id = claims
        .get("client_id")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let exp = claims.get("exp").and_then(|v| v.as_i64()).unwrap_or(0);

    let scope = match claims.get("scope") {
        Some(Value::String(s)) => s.split_whitespace().map(|x| x.to_string()).collect(),
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect(),
        _ => Vec::new(),
    };

    let authorities: Vec<String> = claims
        .get("authorities")
        .map(|v| match v {
            Value::Array(a) => a
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect(),
            Value::String(s) => s.split(',').map(|x| x.trim().to_string()).collect(),
            _ => Vec::new(),
        })
        .unwrap_or_default();

    let user = claims.get("user_name").and_then(|v| v.as_str()).map(|name| {
        let uid = claims
            .get("username")
            .and_then(|v| {
                v.as_str()
                    .map(|s| s.to_string())
                    .or_else(|| v.as_i64().map(|n| n.to_string()))
            })
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);
        AuthUser {
            uid,
            username: name.to_string(),
            nickname: claims
                .get("name")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            email: claims
                .get("email")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            phone: claims
                .get("phone_number")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            avatar: claims
                .get("picture")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            gender: match claims.get("gender").and_then(|v| v.as_str()) {
                Some("male") => 1,
                Some("female") => 2,
                Some(_) => 3,
                None => 0,
            },
            updated_at: claims
                .get("updated_at")
                .and_then(|v| v.as_i64())
                .and_then(|secs| DateTime::<Utc>::from_timestamp(secs, 0)),
            authorities,
            roles: Vec::new(),
        }
    });

    let auth = Authentication {
        client_id,
        scope,
        client_authorities: Vec::new(),
        resource_ids: match claims.get("aud") {
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect(),
            Some(Value::String(s)) => vec![s.clone()],
            _ => Vec::new(),
        },
        user,
        request_params: Default::default(),
    };

    Some(TokenRecord {
        access_token,
        refresh_token: None,
        expiration: exp * 1000,
        auth,
        additional: Map::new(),
    })
}