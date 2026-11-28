//! Platform administration: users, groups and the audit trail. Every endpoint requires
//! `platform_admins` membership.

use axum::extract::{Path, State};
use axum::Json;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::FromRow;

use crate::api::Params;
use crate::authn::Principal;
use crate::error::{code, ApiError, Result};
use crate::models::{USER_ACTIVE, USER_DISABLED};
use crate::repo;
use crate::state::SharedState;

#[derive(Debug, Deserialize)]
pub struct SetStatusRequest {
    /// `active` or `disabled`.
    pub status: String,
}

#[derive(Debug, FromRow, serde::Serialize)]
pub struct AuditEntry {
    pub id: String,
    pub at: DateTime<Utc>,
    pub actor_id: Option<String>,
    pub actor_name: Option<String>,
    pub action: String,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    pub group_id: Option<String>,
    pub data: Option<Value>,
}

/// `GET /v2/admin/users?q=&limit=`
pub async fn list_users(
    State(state): State<SharedState>,
    principal: Principal,
    params: Params,
) -> Result<Json<Value>> {
    principal.require_platform_admin()?;
    let limit = params
        .get("limit")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(50)
        .clamp(1, 200);
    let search = params.get("q").filter(|q| !q.trim().is_empty());
    let (rows, more) = repo::list_users(&state.db, None, limit, search).await?;
    let admins: std::collections::HashSet<i64> =
        sqlx::query_scalar::<_, i64>("SELECT user_id FROM platform_admins")
            .fetch_all(&state.db)
            .await?
            .into_iter()
            .collect();
    let items: Vec<Value> = rows
        .iter()
        .map(|row| {
            let is_admin = admins.contains(&row.id);
            serde_json::to_value(row.to_user(None, is_admin)).unwrap_or(Value::Null)
        })
        .collect();
    Ok(Json(json!({ "items": items, "has_more": more })))
}

/// `PATCH /v2/admin/users/{uid}` -- `{"status": "active" | "disabled"}`
pub async fn set_user_status(
    State(state): State<SharedState>,
    principal: Principal,
    Path(uid): Path<i64>,
    axum::Json(req): axum::Json<SetStatusRequest>,
) -> Result<Json<Value>> {
    principal.require_platform_admin()?;
    let actor = principal.user_id();
    if Some(uid) == actor && req.status != "active" {
        return Err(ApiError::input_invalid(
            "you cannot disable your own account",
        ));
    }
    let status = match req.status.as_str() {
        "active" => USER_ACTIVE,
        "disabled" => USER_DISABLED,
        other => return Err(ApiError::input_invalid(format!("unknown status: {other}"))),
    };
    if repo::user_by_id(&state.db, uid).await?.is_none() {
        return Err(ApiError::new(code::USER_NOT_FOUND));
    }
    repo::set_user_status(&state.db, uid, status).await?;
    if let Some(actor) = actor {
        let _ = repo::audit(
            &state.db,
            state.ids.next_long(),
            Some(actor),
            if status == USER_ACTIVE {
                "user.enabled"
            } else {
                "user.disabled"
            },
            Some("user"),
            Some(uid),
            None,
            None,
        )
        .await;
    }
    Ok(Json(json!({ "ok": true })))
}

/// `DELETE /v2/admin/users/{uid}`
pub async fn delete_user(
    State(state): State<SharedState>,
    principal: Principal,
    Path(uid): Path<i64>,
) -> Result<Json<Value>> {
    principal.require_platform_admin()?;
    if Some(uid) == principal.user_id() {
        return Err(ApiError::input_invalid(
            "you cannot delete your own account",
        ));
    }
    let user = repo::user_by_id(&state.db, uid)
        .await?
        .ok_or_else(|| ApiError::new(code::USER_NOT_FOUND))?;
    let owned = repo::owned_group_count(&state.db, uid).await?;
    if owned > 0 {
        return Err(ApiError::details(
            code::INPUT_INVALID,
            format!("the user still owns {owned} group(s); transfer or delete them first"),
        ));
    }
    repo::delete_user(&state.db, uid).await?;
    if let Some(actor) = principal.user_id() {
        let _ = repo::audit(
            &state.db,
            state.ids.next_long(),
            Some(actor),
            "user.deleted",
            Some("user"),
            Some(uid),
            None,
            Some(serde_json::json!({ "username": user.username })),
        )
        .await;
    }
    Ok(Json(json!({ "ok": true })))
}

/// `GET /v2/admin/groups?q=`
pub async fn list_groups(
    State(state): State<SharedState>,
    principal: Principal,
    params: Params,
) -> Result<Json<Value>> {
    principal.require_platform_admin()?;
    let limit = params
        .get("limit")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(100)
        .clamp(1, 200);
    let search = params.get("q").filter(|q| !q.trim().is_empty());
    let (rows, more) = repo::list_groups(&state.db, None, limit, search).await?;
    let items: Vec<Value> = rows
        .iter()
        .map(|row| serde_json::to_value(row.to_group(None)).unwrap_or(Value::Null))
        .collect();
    Ok(Json(json!({ "items": items, "has_more": more })))
}

/// `GET /v2/admin/audit-logs?group_id=&action=&limit=`
pub async fn audit_logs(
    State(state): State<SharedState>,
    principal: Principal,
    params: Params,
) -> Result<Json<Value>> {
    principal.require_platform_admin()?;
    let limit = params
        .get("limit")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(100)
        .clamp(1, 500);
    // cursor pagination: pass the last id of the previous page to get older entries
    let before_id = params.get("before_id").and_then(|v| v.parse::<i64>().ok());
    let action = params.get("action").filter(|a| !a.trim().is_empty());
    let group_id = params.get("group_id").and_then(|v| v.parse::<i64>().ok());
    let rows: Vec<(i64, DateTime<Utc>, Option<i64>, Option<String>, String, Option<String>, Option<i64>, Option<i64>, Option<Value>)> =
        sqlx::query_as(
            "SELECT l.id, l.at, l.actor_id, u.username, l.action, l.target_type, l.target_id, l.group_id, l.data \
             FROM audit_logs l LEFT JOIN users u ON u.id = l.actor_id \
             WHERE ($1::text IS NULL OR l.action = $1) \
               AND ($2::bigint IS NULL OR l.group_id = $2) \
               AND ($4::bigint IS NULL OR l.id < $4) \
             ORDER BY l.id DESC LIMIT $3",
        )
        .bind(action)
        .bind(group_id)
        .bind(limit)
        .bind(before_id)
        .fetch_all(&state.db)
        .await?;
    let items: Vec<AuditEntry> = rows
        .into_iter()
        .map(
            |(id, at, actor_id, actor_name, action, target_type, target_id, group_id, data)| {
                AuditEntry {
                    id: id.to_string(),
                    at,
                    actor_id: actor_id.map(|v| v.to_string()),
                    actor_name,
                    action,
                    target_type,
                    target_id: target_id.map(|v| v.to_string()),
                    group_id: group_id.map(|v| v.to_string()),
                    data,
                }
            },
        )
        .collect();
    Ok(Json(json!({ "items": items })))
}
