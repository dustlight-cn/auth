//! Liveness and readiness endpoints.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::state::SharedState;

/// `GET /healthz` -- the process is up (no dependency checks).
pub async fn healthz() -> StatusCode {
    StatusCode::OK
}

/// `GET /readyz` -- the service can serve traffic: database and Redis are reachable.
pub async fn readyz(State(state): State<SharedState>) -> Response {
    // never let the probe hang: a stuck dependency must surface as "not ready" quickly
    let db = tokio::time::timeout(
        std::time::Duration::from_secs(3),
        sqlx::query_scalar::<_, i32>("SELECT 1").fetch_one(&state.db),
    )
    .await
    .unwrap_or_else(|_| Err(sqlx::Error::PoolTimedOut));
    let redis = tokio::time::timeout(std::time::Duration::from_secs(3), state.store.ping())
        .await
        .unwrap_or_else(|_| Err(crate::error::ApiError::internal("redis ping timed out")));
    match (db.is_ok(), redis.is_ok()) {
        (true, true) => (StatusCode::OK, axum::Json(json!({ "status": "ready" }))).into_response(),
        (db_ok, redis_ok) => (
            StatusCode::SERVICE_UNAVAILABLE,
            axum::Json(json!({ "status": "not ready", "database": db_ok, "redis": redis_ok })),
        )
            .into_response(),
    }
}
