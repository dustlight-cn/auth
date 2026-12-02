//! Protected resource (RFC 8707 audience) <-> organisation mapping.

use axum::extract::State;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::{AppJson, Params};
use crate::authn::Principal;
use crate::error::{code, ApiError, Result};
use crate::repo;
use crate::state::SharedState;

#[derive(Debug, Deserialize)]
pub struct UpsertResourceRequest {
    pub resource: String,
    pub group_id: i64,
}

fn validate_resource(value: &str) -> Result<String> {
    let parsed = url::Url::parse(value)
        .map_err(|_| ApiError::input_invalid("resource must be an absolute URL"))?;
    if !matches!(parsed.scheme(), "https" | "http") || parsed.fragment().is_some() {
        return Err(ApiError::input_invalid(
            "resource must be an http(s) URL without a fragment",
        ));
    }
    Ok(parsed.to_string())
}

/// `GET /v2/admin/resources`
pub async fn list_resources(
    State(state): State<SharedState>,
    principal: Principal,
) -> Result<Json<Value>> {
    principal.require_platform_admin()?;
    let rows = repo::list_protected_resources(&state.db).await?;
    let mut items = Vec::with_capacity(rows.len());
    for (resource, group_id) in rows {
        let group = repo::group_by_id(&state.db, group_id).await?;
        items.push(json!({
            "resource": resource,
            "group_id": group_id.to_string(),
            "group_name": group.as_ref().map(|g| g.name.clone()),
            "group_slug": group.as_ref().map(|g| g.slug.clone()),
        }));
    }
    Ok(Json(json!({ "items": items })))
}

/// `PUT /v2/admin/resources`
pub async fn upsert_resource(
    State(state): State<SharedState>,
    principal: Principal,
    AppJson(req): AppJson<UpsertResourceRequest>,
) -> Result<Json<Value>> {
    principal.require_platform_admin()?;
    let resource = validate_resource(req.resource.trim())?;
    let group = repo::group_by_id(&state.db, req.group_id)
        .await?
        .ok_or_else(|| ApiError::input_invalid("unknown group"))?;
    repo::upsert_protected_resource(&state.db, &resource, req.group_id).await?;
    let _ = repo::audit(
        &state.db,
        state.ids.next_long(),
        principal.user_id(),
        "resource.upserted",
        Some("resource"),
        None,
        None,
        Some(json!({ "resource": resource, "group_id": req.group_id })),
    )
    .await;
    Ok(Json(json!({
        "resource": resource,
        "group_id": req.group_id.to_string(),
        "group_name": group.name,
        "group_slug": group.slug,
    })))
}

/// `DELETE /v2/admin/resources?resource=...`
pub async fn delete_resource(
    State(state): State<SharedState>,
    principal: Principal,
    params: Params,
) -> Result<Json<Value>> {
    principal.require_platform_admin()?;
    let resource = params
        .get("resource")
        .map(|value| value.to_string())
        .ok_or_else(|| ApiError::new(code::INPUT_INVALID))?;
    let removed = repo::delete_protected_resource(&state.db, &resource).await?;
    let _ = repo::audit(
        &state.db,
        state.ids.next_long(),
        principal.user_id(),
        "resource.deleted",
        Some("resource"),
        None,
        None,
        Some(json!({ "resource": resource, "removed": removed })),
    )
    .await;
    Ok(Json(json!({ "ok": true, "removed": removed })))
}
