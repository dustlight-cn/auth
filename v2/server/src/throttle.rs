//! Simple Redis-backed rate limiting for the unauthenticated endpoints.

use axum::http::HeaderMap;

use crate::error::{code, ApiError, Result};
use crate::state::SharedState;

/// Best-effort client address: the ingress sets `x-forwarded-for`, direct calls fall back to `x-real-ip`.
pub fn client_ip(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|v| v.trim().to_string())
        .or_else(|| {
            headers
                .get("x-real-ip")
                .and_then(|v| v.to_str().ok())
                .map(|v| v.trim().to_string())
        })
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

/// Count a hit against `bucket` and fail with 429 once `limit` is exceeded inside the window.
pub async fn hit(
    state: &SharedState,
    bucket: &str,
    key: &str,
    limit: i64,
    window_seconds: i64,
) -> Result<()> {
    let redis_key = format!("v2:rl:{bucket}:{key}");
    let count = state
        .store
        .incr_with_ttl(redis_key, window_seconds * 1000)
        .await?;
    if count > limit {
        return Err(ApiError::details(
            code::TOO_MANY_REQUESTS,
            "Too many requests, slow down",
        ));
    }
    Ok(())
}

/// Convenience: limit by client address.
pub async fn hit_ip(
    state: &SharedState,
    bucket: &str,
    headers: &HeaderMap,
    limit: i64,
    window_seconds: i64,
) -> Result<()> {
    // The ingress appends its own address, so the first x-forwarded-for entry is not the real
    // client unless the proxy chain is configured to preserve it. Only apply IP based limits
    // when the deployment is known to run behind a trusted proxy (AUTH_TRUSTED_PROXY=1).
    if std::env::var("AUTH_TRUSTED_PROXY").ok().as_deref() != Some("1") {
        return Ok(());
    }
    let ip = client_ip(headers);
    if ip == "unknown" {
        // no proxy header: this is an in-cluster caller (the ingress always sets x-forwarded-for),
        // the public NodePort is closed, so do not throttle internal traffic
        return Ok(());
    }
    hit(state, bucket, &ip, limit, window_seconds).await
}
