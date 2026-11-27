//! Redis-backed persistence for tokens, authorization codes, approvals and the
//! pending-authorization session.
//!
//! Key layout is intentionally close to Spring's `RedisTokenStore` so operations that walk
//! over keys (revoking every token of a user, counting the tokens of a client) behave the same.

use redis::aio::ConnectionManager;
use redis::AsyncCommands;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::error::Result;
use crate::models::{Authentication, TokenRecord};

pub const ACCESS: &str = "access:";
pub const REFRESH: &str = "refresh:";
pub const AUTH_TO_ACCESS: &str = "auth_to_access:";
pub const CLIENT_ID_TO_ACCESS: &str = "client_id_to_access:";
pub const USERNAME_TO_ACCESS: &str = "uname_to_access:";
pub const REFRESH_TO_ACCESS: &str = "refresh_to_access:";
pub const APPROVAL: &str = "approval:";
pub const SESSION: &str = "auth_session:";

pub async fn connect(url: &str) -> std::result::Result<ConnectionManager, redis::RedisError> {
    let client = redis::Client::open(url)?;
    client.get_connection_manager().await
}

/// Authorization code with its optional PKCE challenge (`PkceAuthorizationCodeService`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredCode {
    pub auth: Authentication,
    #[serde(default)]
    pub code_challenge: Option<String>,
    #[serde(default)]
    pub code_challenge_method: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ApprovalEntry {
    /// `APPROVED` or `DENIED`.
    pub status: String,
    pub expires_at: i64,
    pub last_updated_at: i64,
}

impl ApprovalEntry {
    pub fn is_approved(&self) -> bool {
        self.status.eq_ignore_ascii_case("APPROVED") && self.expires_at > now_ms()
    }
}

/// Pending authorization request kept between `GET` and `POST /v1/oauth/authorization`
/// (the legacy service stored it in the servlet `HttpSession`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PendingAuthorization {
    pub client_id: String,
    /// `code` or `token`
    pub response_type: String,
    pub redirect_uri: String,
    pub scope: Vec<String>,
    pub state: Option<String>,
    pub approved: bool,
    pub uid: Option<i64>,
    pub username: Option<String>,
    /// Original request parameters, forwarded to the token claims (`nonce` etc.).
    pub request_params: BTreeMap<String, String>,
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

#[derive(Clone)]
pub struct RedisStore {
    conn: ConnectionManager,
    code_prefix: String,
}

impl RedisStore {
    pub fn new(conn: ConnectionManager, code_prefix: impl Into<String>) -> Self {
        Self {
            conn,
            code_prefix: code_prefix.into(),
        }
    }

    /// Clone of the underlying multiplexed connection.
    pub fn connection(&self) -> ConnectionManager {
        self.conn.clone()
    }

    fn client(&self) -> ConnectionManager {
        self.conn.clone()
    }

    // ------------------------------------------------------------------ tokens

    fn auth_key(auth: &Authentication) -> String {
        let principal = auth
            .user
            .as_ref()
            .map(|u| u.username.clone())
            .unwrap_or_else(|| auth.client_id.clone());
        let mut scope = auth.scope.clone();
        scope.sort();
        format!(
            "{AUTH_TO_ACCESS}{}:{}:{}",
            principal,
            auth.client_id,
            scope.join(",")
        )
    }

    pub async fn store_access_token(&self, record: &TokenRecord) -> Result<()> {
        let mut conn = self.client();
        let payload = serde_json::to_string(record)?;
        let ttl = record.expiration - now_ms();
        if ttl > 0 {
            redis::cmd("SET")
                .arg(format!("{ACCESS}{}", record.access_token))
                .arg(&payload)
                .arg("PX")
                .arg(ttl)
                .query_async::<()>(&mut conn)
                .await?;
        } else {
            redis::cmd("SET")
                .arg(format!("{ACCESS}{}", record.access_token))
                .arg(&payload)
                .query_async::<()>(&mut conn)
                .await?;
        }

        redis::cmd("SADD")
            .arg(format!("{CLIENT_ID_TO_ACCESS}{}", record.auth.client_id))
            .arg(&record.access_token)
            .query_async::<i64>(&mut conn)
            .await?;

        if let Some(user) = record.auth.user.as_ref() {
            redis::cmd("SADD")
                .arg(format!(
                    "{USERNAME_TO_ACCESS}{}:{}",
                    record.auth.client_id, user.username
                ))
                .arg(&record.access_token)
                .query_async::<i64>(&mut conn)
                .await?;
        }

        if let Some(refresh) = record.refresh_token.as_ref() {
            redis::cmd("SADD")
                .arg(format!("{REFRESH_TO_ACCESS}{refresh}"))
                .arg(&record.access_token)
                .query_async::<i64>(&mut conn)
                .await?;
        }

        redis::cmd("SET")
            .arg(Self::auth_key(&record.auth))
            .arg(&record.access_token)
            .arg("PX")
            .arg(if ttl > 0 { ttl } else { 86_400_000 })
            .query_async::<()>(&mut conn)
            .await?;

        Ok(())
    }

    pub async fn store_refresh_token(&self, record: &TokenRecord, ttl_ms: i64) -> Result<()> {
        let Some(refresh) = record.refresh_token.as_ref() else {
            return Ok(());
        };
        let mut conn = self.client();
        let payload = serde_json::to_string(record)?;
        if ttl_ms > 0 {
            redis::cmd("SET")
                .arg(format!("{REFRESH}{refresh}"))
                .arg(&payload)
                .arg("PX")
                .arg(ttl_ms)
                .query_async::<()>(&mut conn)
                .await?;
        } else {
            redis::cmd("SET")
                .arg(format!("{REFRESH}{refresh}"))
                .arg(&payload)
                .query_async::<()>(&mut conn)
                .await?;
        }
        Ok(())
    }

    pub async fn read_access_token(&self, token: &str) -> Result<Option<TokenRecord>> {
        let mut conn = self.client();
        let raw: Option<String> = conn.get(format!("{ACCESS}{token}")).await?;
        match raw {
            Some(raw) => Ok(serde_json::from_str(&raw).ok()),
            None => Ok(None),
        }
    }

    pub async fn read_refresh_token(&self, token: &str) -> Result<Option<TokenRecord>> {
        let mut conn = self.client();
        let raw: Option<String> = conn.get(format!("{REFRESH}{token}")).await?;
        match raw {
            Some(raw) => Ok(serde_json::from_str(&raw).ok()),
            None => Ok(None),
        }
    }

    pub async fn get_access_token_by_auth(&self, auth: &Authentication) -> Result<Option<String>> {
        let mut conn = self.client();
        let token: Option<String> = conn.get(Self::auth_key(auth)).await?;
        Ok(token)
    }

    pub async fn remove_access_token(&self, record: &TokenRecord) -> Result<()> {
        let mut conn = self.client();
        redis::cmd("DEL")
            .arg(format!("{ACCESS}{}", record.access_token))
            .query_async::<i64>(&mut conn)
            .await?;
        redis::cmd("SREM")
            .arg(format!("{CLIENT_ID_TO_ACCESS}{}", record.auth.client_id))
            .arg(&record.access_token)
            .query_async::<i64>(&mut conn)
            .await?;
        if let Some(user) = record.auth.user.as_ref() {
            redis::cmd("SREM")
                .arg(format!(
                    "{USERNAME_TO_ACCESS}{}:{}",
                    record.auth.client_id, user.username
                ))
                .arg(&record.access_token)
                .query_async::<i64>(&mut conn)
                .await?;
        }
        if let Some(refresh) = record.refresh_token.as_ref() {
            redis::cmd("SREM")
                .arg(format!("{REFRESH_TO_ACCESS}{refresh}"))
                .arg(&record.access_token)
                .query_async::<i64>(&mut conn)
                .await?;
        }
        redis::cmd("DEL")
            .arg(Self::auth_key(&record.auth))
            .query_async::<i64>(&mut conn)
            .await?;
        Ok(())
    }

    pub async fn remove_refresh_token(&self, refresh: &str) -> Result<()> {
        let mut conn = self.client();
        redis::cmd("DEL")
            .arg(format!("{REFRESH}{refresh}"))
            .query_async::<i64>(&mut conn)
            .await?;
        Ok(())
    }

    /// Remove every access token issued for the given refresh token
    /// (`removeAccessTokenUsingRefreshToken`).
    pub async fn remove_access_token_using_refresh_token(&self, refresh: &str) -> Result<()> {
        let mut conn = self.client();
        let key = format!("{REFRESH_TO_ACCESS}{refresh}");
        let members: Vec<String> = conn.smembers(&key).await?;
        for token in members {
            if let Some(record) = self.read_access_token(&token).await? {
                self.remove_access_token(&record).await?;
            } else {
                let mut c = self.client();
                let _: i64 = redis::cmd("SREM")
                    .arg(&key)
                    .arg(&token)
                    .query_async(&mut c)
                    .await?;
            }
        }
        let _: i64 = redis::cmd("DEL").arg(&key).query_async(&mut conn).await?;
        Ok(())
    }

    pub async fn count_client_token(&self, client_id: &str) -> Result<i64> {
        let mut conn = self.client();
        let count: i64 = conn
            .scard(format!("{CLIENT_ID_TO_ACCESS}{client_id}"))
            .await?;
        Ok(count)
    }

    /// Revoke every token of a user (used when deleting or banning a user).
    pub async fn delete_user_tokens(&self, username: &str) -> Result<usize> {
        let mut conn = self.client();
        let pattern = format!("{USERNAME_TO_ACCESS}*:{username}");
        let mut removed = 0usize;
        let mut cursor: u64 = 0;
        loop {
            let (next, keys): (u64, Vec<String>) = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg(&pattern)
                .arg("COUNT")
                .arg(500)
                .query_async(&mut conn)
                .await?;
            for key in keys {
                let tokens: Vec<String> = conn.smembers(&key).await?;
                for token in tokens {
                    if let Some(record) = self.read_access_token(&token).await? {
                        if let Some(refresh) = record.refresh_token.clone() {
                            self.remove_refresh_token(&refresh).await?;
                        }
                        self.remove_access_token(&record).await?;
                        removed += 1;
                    }
                }
                let _: i64 = redis::cmd("DEL").arg(&key).query_async(&mut conn).await?;
            }
            cursor = next;
            if cursor == 0 {
                break;
            }
        }
        Ok(removed)
    }

    // ------------------------------------------------------------------ authorization codes

    pub async fn store_code(&self, code: &str, stored: &StoredCode, ttl_ms: i64) -> Result<()> {
        let mut conn = self.client();
        let payload = serde_json::to_string(stored)?;
        redis::cmd("SET")
            .arg(format!("{}{}", self.code_prefix, code))
            .arg(payload)
            .arg("PX")
            .arg(ttl_ms)
            .query_async::<()>(&mut conn)
            .await?;
        Ok(())
    }

    /// Read and delete the authorization code in one atomic step (`GETDEL`), so a code can
    /// only be redeemed once.
    pub async fn take_code(&self, code: &str) -> Result<Option<StoredCode>> {
        let mut conn = self.client();
        let raw: Option<String> = redis::cmd("GETDEL")
            .arg(format!("{}{}", self.code_prefix, code))
            .query_async(&mut conn)
            .await
            .unwrap_or(None);
        Ok(raw.and_then(|r| serde_json::from_str(&r).ok()))
    }

    // ------------------------------------------------------------------ approvals

    fn approval_key(uid: i64, client_id: &str) -> String {
        format!("{APPROVAL}{uid}:{client_id}")
    }

    pub async fn list_approvals(
        &self,
        uid: i64,
        client_id: &str,
    ) -> Result<BTreeMap<String, ApprovalEntry>> {
        let mut conn = self.client();
        let raw: Option<String> = conn.get(Self::approval_key(uid, client_id)).await?;
        Ok(raw
            .and_then(|r| serde_json::from_str::<BTreeMap<String, ApprovalEntry>>(&r).ok())
            .unwrap_or_default())
    }

    pub async fn store_approval(
        &self,
        uid: i64,
        client_id: &str,
        scope: &str,
        entry: ApprovalEntry,
    ) -> Result<()> {
        let mut approvals = self.list_approvals(uid, client_id).await?;
        approvals.insert(scope.to_string(), entry);
        let max_expiry = approvals
            .values()
            .map(|a| a.expires_at)
            .max()
            .unwrap_or_else(now_ms);
        let mut conn = self.client();
        let payload = serde_json::to_string(&approvals)?;
        let ttl = (max_expiry - now_ms()).max(1_000);
        redis::cmd("SET")
            .arg(Self::approval_key(uid, client_id))
            .arg(payload)
            .arg("PX")
            .arg(ttl)
            .query_async::<()>(&mut conn)
            .await?;
        Ok(())
    }

    // ------------------------------------------------------------------ pending authorization

    pub async fn put_session(&self, sid: &str, pending: &PendingAuthorization, ttl_ms: i64) -> Result<()> {
        let mut conn = self.client();
        let payload = serde_json::to_string(pending)?;
        redis::cmd("SET")
            .arg(format!("{SESSION}{sid}"))
            .arg(payload)
            .arg("PX")
            .arg(ttl_ms)
            .query_async::<()>(&mut conn)
            .await?;
        Ok(())
    }

    pub async fn get_session(&self, sid: &str) -> Result<Option<PendingAuthorization>> {
        let mut conn = self.client();
        let raw: Option<String> = conn.get(format!("{SESSION}{sid}")).await?;
        Ok(raw.and_then(|r| serde_json::from_str(&r).ok()))
    }

    pub async fn del_session(&self, sid: &str) -> Result<()> {
        let mut conn = self.client();
        let _: i64 = redis::cmd("DEL")
            .arg(format!("{SESSION}{sid}"))
            .query_async(&mut conn)
            .await?;
        Ok(())
    }
}