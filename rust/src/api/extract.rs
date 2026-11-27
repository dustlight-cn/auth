//! Request helpers: parameter parsing (query string **and** form body, like Spring's
//! `@RequestParam`), cookie access, base URL derivation and avatar/logo URL helpers.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{FromRequest, Request};
use axum::http::{HeaderMap, header};
use chrono::{DateTime, Utc};

use crate::error::{ApiError, Result, code};
use crate::models::{Client, User};
use crate::state::SharedState;

/// Multi-value request parameters.
#[derive(Debug, Default, Clone)]
pub struct Params(pub HashMap<String, Vec<String>>);

impl Params {
    pub fn from_query(query: Option<&str>) -> Self {
        let mut map: HashMap<String, Vec<String>> = HashMap::new();
        if let Some(query) = query {
            for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
                map.entry(key.into_owned())
                    .or_default()
                    .push(value.into_owned());
            }
        }
        Self(map)
    }

    pub fn merge(&mut self, other: Params) {
        for (key, values) in other.0 {
            self.0.entry(key).or_default().extend(values);
        }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.0
            .get(key)
            .and_then(|values| values.last().map(|v| v.as_str()))
    }

    pub fn has(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }

    pub fn required(&self, key: &str) -> Result<String> {
        match self.get(key) {
            Some(value) if !value.is_empty() => Ok(value.to_string()),
            _ => Err(ApiError::details(
                code::INPUT_INVALID,
                format!("Required parameter '{key}' is not present"),
            )),
        }
    }

    pub fn optional(&self, key: &str) -> Option<String> {
        self.get(key)
            .filter(|value| !value.is_empty())
            .map(|value| value.to_string())
    }

    /// All values, splitting comma separated lists and repeating keys.
    pub fn list(&self, key: &str) -> Vec<String> {
        let mut result = Vec::new();
        if let Some(values) = self.0.get(key) {
            for value in values {
                for item in value.split(',') {
                    let item = item.trim();
                    if !item.is_empty() {
                        result.push(item.to_string());
                    }
                }
            }
        }
        result
    }

    pub fn ids(&self, key: &str) -> Result<Vec<i64>> {
        let mut result = Vec::new();
        for item in self.list(key) {
            let id = item.parse::<i64>().map_err(|_| {
                ApiError::details(code::INPUT_INVALID, format!("Invalid id '{item}' in '{key}'"))
            })?;
            result.push(id);
        }
        Ok(result)
    }

    pub fn optional_ids(&self, key: &str) -> Result<Option<Vec<i64>>> {
        let list = self.list(key);
        if list.is_empty() {
            return Ok(None);
        }
        Ok(Some(self.ids(key)?))
    }

    pub fn i32(&self, key: &str) -> Result<i32> {
        let value = self.required(key)?;
        value.parse::<i32>().map_err(|_| {
            ApiError::details(code::INPUT_INVALID, format!("Invalid integer '{value}' for '{key}'"))
        })
    }

    pub fn optional_i32(&self, key: &str) -> Result<Option<i32>> {
        match self.optional(key) {
            Some(value) => value.parse::<i32>().map(Some).map_err(|_| {
                ApiError::details(
                    code::INPUT_INVALID,
                    format!("Invalid integer '{value}' for '{key}'"),
                )
            }),
            None => Ok(None),
        }
    }

    pub fn boolean(&self, key: &str) -> Result<bool> {
        let value = self.required(key)?;
        parse_bool(&value).ok_or_else(|| {
            ApiError::details(code::INPUT_INVALID, format!("Invalid boolean '{value}' for '{key}'"))
        })
    }

    pub fn optional_bool(&self, key: &str) -> Result<Option<bool>> {
        match self.optional(key) {
            Some(value) => parse_bool(&value).map(Some).ok_or_else(|| {
                ApiError::details(
                    code::INPUT_INVALID,
                    format!("Invalid boolean '{value}' for '{key}'"),
                )
            }),
            None => Ok(None),
        }
    }

    pub fn datetime(&self, key: &str) -> Result<Option<DateTime<Utc>>> {
        match self.optional(key) {
            Some(value) => crate::models::time::parse_value(&value).map(Some),
            None => Ok(None),
        }
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// Everything a handler needs from the raw request: headers, query parameters and the body.
pub struct Ctx {
    pub headers: HeaderMap,
    pub params: Params,
    pub body: Bytes,
}

impl Ctx {
    pub fn content_type(&self) -> String {
        self.headers
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_ascii_lowercase()
    }

    /// Parse the body as a JSON value.
    pub fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T> {
        serde_json::from_slice(&self.body).map_err(|e| {
            ApiError::details(code::INPUT_INVALID, format!("Invalid JSON body: {e}"))
        })
    }

    /// Header value as string.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|value| value.to_str().ok())
    }

    /// Cookie value.
    pub fn cookie(&self, name: &str) -> Option<String> {
        let raw = self.header("cookie")?;
        for part in raw.split(';') {
            let mut split = part.trim().splitn(2, '=');
            let key = split.next()?;
            if key == name {
                return split.next().map(|value| value.to_string());
            }
        }
        None
    }

    /// Base URL of this request (`OidcDiscoveryController#getBaseUrl`), honouring proxies.
    pub fn base_url(&self, state: &SharedState) -> String {
        state.base_url(
            self.header("x-forwarded-proto"),
            self.header("x-forwarded-host"),
            self.header("host"),
        )
    }

    pub fn remote_ip(&self) -> Option<String> {
        self.header("x-forwarded-for")
            .and_then(|value| value.split(',').next())
            .map(|value| value.trim().to_string())
            .or_else(|| self.header("x-real-ip").map(|v| v.to_string()))
    }
}

impl FromRequest<SharedState> for Ctx {
    type Rejection = ApiError;

    async fn from_request(req: Request, _state: &SharedState) -> Result<Self, Self::Rejection> {
        let (parts, body) = req.into_parts();
        let mut params = Params::from_query(parts.uri.query());
        let bytes = axum::body::to_bytes(body, 32 * 1024 * 1024)
            .await
            .map_err(|e| ApiError::input_invalid(format!("Cannot read request body: {e}")))?;
        let content_type = parts
            .headers
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if content_type.starts_with("application/x-www-form-urlencoded") && !bytes.is_empty() {
            params.merge(Params::from_query(Some(
                std::str::from_utf8(&bytes).unwrap_or_default(),
            )));
        }
        Ok(Self {
            headers: parts.headers,
            params,
            body: bytes,
        })
    }
}

/// `UserResource#setAvatar`: the avatar URL is derived from the request origin.
pub fn avatar_url(base: &str, uid: i64) -> String {
    format!("{}/v1/users/{}/avatar", base.trim_end_matches('/'), uid)
}

/// `ClientResource#setLogo`
pub fn logo_url(base: &str, cid: &str) -> String {
    format!("{}/v1/clients/{}/logo", base.trim_end_matches('/'), cid)
}

pub fn with_user_avatar(base: &str, mut user: User) -> User {
    if let Some(uid) = user.uid {
        user.avatar = Some(avatar_url(base, uid));
    }
    user
}

pub fn with_client_logo(base: &str, mut client: Client) -> Client {
    if let Some(cid) = client.cid.clone() {
        client.logo = Some(logo_url(base, &cid));
    }
    client
}