//! Redis storage: access/refresh tokens, authorization codes and pending authorizations.

use redis::AsyncCommands;

use crate::error::Result;
use crate::models::{PendingAuthorization, StoredCode, TokenRecord};

pub async fn connect(url: &str) -> std::result::Result<redis::Client, redis::RedisError> {
    let client = redis::Client::open(url)?;
    // fail fast at startup when the URL is wrong or Redis is unreachable for a long time
    let _ = client.get_multiplexed_tokio_connection().await?;
    Ok(client)
}

#[derive(Clone)]
pub struct Store {
    // A connection that outlived a Redis restart can stay wedged (commands queue forever and the
    // readiness probe never recovers). Opening a short-lived connection per call is cheap on a
    // local Redis and always talks to the server that is running now.
    client: redis::Client,
}

impl Store {
    pub fn new(client: redis::Client) -> Self {
        Self { client }
    }

    async fn conn(&self) -> Result<redis::aio::MultiplexedConnection> {
        use std::time::Duration;
        let config = redis::AsyncConnectionConfig::new()
            .set_response_timeout(Duration::from_secs(2))
            .set_connection_timeout(Duration::from_secs(2));
        self.client
            .get_multiplexed_async_connection_with_config(&config)
            .await
            .map_err(Into::into)
    }

    async fn set_json(
        &self,
        key: String,
        value: &impl serde::Serialize,
        ttl_ms: i64,
    ) -> Result<()> {
        let mut conn = self.conn().await?;
        let payload = serde_json::to_string(value)?;
        if ttl_ms > 0 {
            redis::cmd("SET")
                .arg(key)
                .arg(payload)
                .arg("PX")
                .arg(ttl_ms)
                .query_async::<()>(&mut conn)
                .await?;
        } else {
            redis::cmd("SET")
                .arg(key)
                .arg(payload)
                .query_async::<()>(&mut conn)
                .await?;
        }
        Ok(())
    }

    async fn get_json<T: serde::de::DeserializeOwned>(&self, key: String) -> Result<Option<T>> {
        let mut conn = self.conn().await?;
        let raw: Option<String> = conn.get(key).await?;
        Ok(raw.and_then(|raw| serde_json::from_str(&raw).ok()))
    }

    async fn del(&self, key: String) -> Result<()> {
        let mut conn = self.conn().await?;
        let _: i64 = redis::cmd("DEL").arg(key).query_async(&mut conn).await?;
        Ok(())
    }

    /// Round-trip a PING to Redis; used by the readiness probe.
    pub async fn ping(&self) -> Result<()> {
        let mut conn = self.conn().await?;
        let _: String = redis::cmd("PING").query_async(&mut conn).await?;
        Ok(())
    }

    pub async fn set_text(&self, key: String, value: &str, ttl_ms: i64) -> Result<()> {
        let mut conn = self.conn().await?;
        if ttl_ms > 0 {
            redis::cmd("SET")
                .arg(key)
                .arg(value)
                .arg("PX")
                .arg(ttl_ms)
                .query_async::<()>(&mut conn)
                .await?;
        } else {
            redis::cmd("SET")
                .arg(key)
                .arg(value)
                .query_async::<()>(&mut conn)
                .await?;
        }
        Ok(())
    }

    pub async fn get_text(&self, key: String) -> Result<Option<String>> {
        let mut conn = self.conn().await?;
        Ok(conn.get(key).await?)
    }

    pub async fn del_key(&self, key: String) -> Result<()> {
        self.del(key).await
    }

    /// Increment a counter, setting the TTL on first use. Returns the new value.
    pub async fn incr_with_ttl(&self, key: String, ttl_ms: i64) -> Result<i64> {
        let mut conn = self.conn().await?;
        let count: i64 = redis::cmd("INCR").arg(&key).query_async(&mut conn).await?;
        if count == 1 && ttl_ms > 0 {
            let _: i64 = redis::cmd("PEXPIRE")
                .arg(&key)
                .arg(ttl_ms)
                .query_async(&mut conn)
                .await?;
        }
        Ok(count)
    }

    /// Remember that a session was revoked, so its still cached access tokens are refused.
    pub async fn mark_session_revoked(&self, session_id: &str, ttl_ms: i64) -> Result<()> {
        let mut conn = self.conn().await?;
        let key = "v2:revoked_sessions";
        let _: i64 = redis::cmd("SADD")
            .arg(key)
            .arg(session_id)
            .query_async(&mut conn)
            .await?;
        if ttl_ms > 0 {
            let _: i64 = redis::cmd("PEXPIRE")
                .arg(key)
                .arg(ttl_ms)
                .query_async(&mut conn)
                .await?;
        }
        Ok(())
    }

    pub async fn is_session_revoked(&self, session_id: &str) -> Result<bool> {
        let mut conn = self.conn().await?;
        let member: i64 = redis::cmd("SISMEMBER")
            .arg("v2:revoked_sessions")
            .arg(session_id)
            .query_async(&mut conn)
            .await?;
        Ok(member == 1)
    }

    pub async fn store_access(&self, record: &TokenRecord, ttl_ms: i64) -> Result<()> {
        self.set_json(format!("v2:access:{}", record.access_token), record, ttl_ms)
            .await
    }

    pub async fn store_refresh(&self, record: &TokenRecord, ttl_ms: i64) -> Result<()> {
        let Some(refresh) = record.refresh_token.as_ref() else {
            return Ok(());
        };
        self.set_json(format!("v2:refresh:{refresh}"), record, ttl_ms)
            .await
    }

    pub async fn read_access(&self, token: &str) -> Result<Option<TokenRecord>> {
        self.get_json(format!("v2:access:{token}")).await
    }

    pub async fn read_refresh(&self, token: &str) -> Result<Option<TokenRecord>> {
        self.get_json(format!("v2:refresh:{token}")).await
    }

    /// Remember the token response a refresh token produced, so a second tab that still holds the
    /// old (single-use) token gets the same answer instead of `invalid_grant`.
    pub async fn store_refresh_reuse(
        &self,
        token: &str,
        body: &str,
        ttl_ms: i64,
    ) -> Result<()> {
        self.set_json(format!("v2:refresh-reuse:{token}"), &body, ttl_ms)
            .await
    }

    pub async fn read_refresh_reuse(&self, token: &str) -> Result<Option<String>> {
        self.get_json(format!("v2:refresh-reuse:{token}")).await
    }

    pub async fn remove_access(&self, token: &str) -> Result<()> {
        self.del(format!("v2:access:{token}")).await
    }

    pub async fn remove_refresh(&self, token: &str) -> Result<()> {
        self.del(format!("v2:refresh:{token}")).await
    }

    /// Increment a counter and set its TTL on first use (used for coarse rate limiting).
    pub async fn incr_window(&self, key: &str, ttl_ms: i64) -> Result<i64> {
        let mut conn = self.conn().await?;
        let count: i64 = redis::cmd("INCR")
            .arg(key)
            .query_async(&mut conn)
            .await?;
        if count == 1 {
            let _: () = redis::cmd("PEXPIRE")
                .arg(key)
                .arg(ttl_ms)
                .query_async(&mut conn)
                .await?;
        }
        Ok(count)
    }

    pub async fn store_code(&self, code: &str, stored: &StoredCode, ttl_ms: i64) -> Result<()> {
        self.set_json(format!("v2:code:{code}"), stored, ttl_ms)
            .await
    }

    /// Codes are single use: read and delete atomically.
    pub async fn take_code(&self, code: &str) -> Result<Option<StoredCode>> {
        let mut conn = self.conn().await?;
        let raw: Option<String> = redis::cmd("GETDEL")
            .arg(format!("v2:code:{code}"))
            .query_async(&mut conn)
            .await
            .unwrap_or(None);
        Ok(raw.and_then(|raw| serde_json::from_str(&raw).ok()))
    }

    pub async fn store_pending(
        &self,
        sid: &str,
        pending: &PendingAuthorization,
        ttl_ms: i64,
    ) -> Result<()> {
        self.set_json(format!("v2:authz:{sid}"), pending, ttl_ms)
            .await
    }

    pub async fn get_pending(&self, sid: &str) -> Result<Option<PendingAuthorization>> {
        self.get_json(format!("v2:authz:{sid}")).await
    }

    pub async fn del_pending(&self, sid: &str) -> Result<()> {
        self.del(format!("v2:authz:{sid}")).await
    }
}
