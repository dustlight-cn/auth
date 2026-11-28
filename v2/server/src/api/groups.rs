//! Organization endpoints (`/v2/groups`).

use axum::Json;

use crate::api::AppJson;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::authn::Principal;
use crate::authz;
use crate::error::{code, ApiError, Result};
use crate::models::MemberRole;
use crate::repo;
use crate::state::SharedState;

#[derive(Debug, Deserialize)]
pub struct CreateGroupRequest {
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
    #[serde(default)]
    pub is_public: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateGroupRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub is_public: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct AddMemberRequest {
    /// Member to add: either `username` or `uid` must be provided.
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub uid: Option<i64>,
    #[serde(default)]
    pub role: Option<MemberRole>,
}

fn check_slug(slug: &str) -> Result<()> {
    let re = regex::Regex::new(r"^[a-z0-9][a-z0-9-]{1,47}$").expect("valid regex");
    if re.is_match(slug) {
        Ok(())
    } else {
        Err(ApiError::input_invalid(
            "slug must be 2-48 characters of lowercase letters, digits and dashes",
        ))
    }
}

/// `GET /v2/groups`
pub async fn list_groups(
    State(state): State<SharedState>,
    principal: Principal,
) -> Result<Json<Value>> {
    let items: Vec<Value> = if principal.is_platform_admin {
        let (rows, _) = repo::list_groups(&state.db, None, 200, None).await?;
        rows.into_iter()
            .map(|row| {
                let role = Some(MemberRole::Owner);
                serde_json::to_value(row.to_group(role)).unwrap_or(Value::Null)
            })
            .collect()
    } else {
        let user = principal.require_user()?;
        let rows = repo::groups_for_user(&state.db, user.id).await?;
        rows.into_iter()
            .map(|(group, role)| {
                serde_json::to_value(group.to_group(Some(role))).unwrap_or(Value::Null)
            })
            .collect()
    };
    Ok(Json(json!({ "items": items })))
}

/// `POST /v2/groups`
pub async fn create_group(
    State(state): State<SharedState>,
    principal: Principal,
    AppJson(req): AppJson<CreateGroupRequest>,
) -> Result<Json<Value>> {
    let user = principal.require_user()?;
    check_slug(&req.slug)?;
    if req.name.trim().is_empty() || req.name.chars().count() > 64 {
        return Err(ApiError::input_invalid("name must be 1..64 characters"));
    }
    let group = repo::insert_group(
        &state.db,
        state.ids.next_long(),
        &req.slug,
        req.name.trim(),
        req.description.as_deref(),
        req.is_public,
        user.id,
    )
    .await?;
    let _ = repo::audit(
        &state.db,
        state.ids.next_long(),
        Some(user.id),
        "group.created",
        Some("group"),
        Some(group.id),
        Some(group.id),
        None,
    )
    .await;
    Ok(Json(serde_json::to_value(
        group.to_group(Some(MemberRole::Owner)),
    )?))
}

/// `GET /v2/groups/{gid}`
pub async fn get_group(
    State(state): State<SharedState>,
    principal: Principal,
    Path(gid): Path<i64>,
) -> Result<Json<Value>> {
    let group = repo::group_by_id(&state.db, gid)
        .await?
        .ok_or_else(|| ApiError::new(code::RESOURCE_NOT_FOUND))?;
    let role = authz::require_group_visible(&state.db, Some(&principal), &group).await?;
    Ok(Json(serde_json::to_value(group.to_group(role))?))
}

/// `PATCH /v2/groups/{gid}`
pub async fn update_group(
    State(state): State<SharedState>,
    principal: Principal,
    Path(gid): Path<i64>,
    AppJson(req): AppJson<UpdateGroupRequest>,
) -> Result<Json<Value>> {
    authz::require_group_manage(&state.db, &principal, gid).await?;
    repo::update_group(
        &state.db,
        gid,
        req.name.as_deref().map(str::trim).filter(|n| !n.is_empty()),
        req.description.as_deref(),
        req.is_public,
    )
    .await?;
    let _ = repo::audit(
        &state.db,
        state.ids.next_long(),
        principal.user_id(),
        "group.updated",
        Some("group"),
        Some(gid),
        None,
        None,
    )
    .await;
    let group = repo::group_by_id(&state.db, gid)
        .await?
        .ok_or_else(|| ApiError::new(code::RESOURCE_NOT_FOUND))?;
    Ok(Json(serde_json::to_value(
        group.to_group(Some(MemberRole::Owner)),
    )?))
}

/// `DELETE /v2/groups/{gid}`
pub async fn delete_group(
    State(state): State<SharedState>,
    principal: Principal,
    Path(gid): Path<i64>,
) -> Result<Json<Value>> {
    authz::require_group_manage(&state.db, &principal, gid).await?;
    let group = repo::group_by_id(&state.db, gid)
        .await?
        .ok_or_else(|| ApiError::new(code::RESOURCE_NOT_FOUND))?;
    if group.app_count > 0 {
        return Err(ApiError::details(
            code::INPUT_INVALID,
            "delete or transfer the applications owned by this group first",
        ));
    }
    repo::delete_group(&state.db, gid).await?;
    let _ = repo::audit(
        &state.db,
        state.ids.next_long(),
        principal.user_id(),
        "group.deleted",
        Some("group"),
        Some(gid),
        None,
        None,
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}

/// `GET /v2/groups/{gid}/members`
pub async fn list_members(
    State(state): State<SharedState>,
    principal: Principal,
    Path(gid): Path<i64>,
) -> Result<Json<Value>> {
    authz::require_group_read(&state.db, &principal, gid).await?;
    let members = repo::group_members(&state.db, gid).await?;
    Ok(Json(serde_json::to_value(members)?))
}

/// `PUT /v2/groups/{gid}/members/{uid}`
pub async fn add_member(
    State(state): State<SharedState>,
    principal: Principal,
    Path((gid, path_uid)): Path<(i64, i64)>,
    AppJson(req): AppJson<AddMemberRequest>,
) -> Result<Json<Value>> {
    authz::require_group_manage(&state.db, &principal, gid).await?;
    let uid = if let Some(uid) = req.uid {
        uid
    } else if let Some(username) = req.username.as_deref().filter(|u| !u.trim().is_empty()) {
        repo::user_by_username(&state.db, username.trim())
            .await?
            .ok_or_else(|| ApiError::new(code::USER_NOT_FOUND))?
            .id
    } else if path_uid > 0 {
        path_uid
    } else {
        return Err(ApiError::input_invalid("username or uid is required"));
    };
    if repo::user_by_id(&state.db, uid).await?.is_none() {
        return Err(ApiError::new(code::USER_NOT_FOUND));
    }
    let role = req.role.unwrap_or(MemberRole::Member);
    repo::add_group_member(&state.db, gid, uid, role).await?;
    if let Some(owner) = principal.user_id() {
        let _ = repo::audit(
            &state.db,
            state.ids.next_long(),
            Some(owner),
            "group.member_added",
            Some("user"),
            Some(uid),
            Some(gid),
            Some(json!({ "role": role })),
        )
        .await;
    }
    Ok(Json(json!({ "ok": true })))
}

/// `DELETE /v2/groups/{gid}/members/{uid}`
pub async fn remove_member(
    State(state): State<SharedState>,
    principal: Principal,
    Path((gid, uid)): Path<(i64, i64)>,
) -> Result<Json<Value>> {
    authz::require_group_manage(&state.db, &principal, gid).await?;
    let members = repo::group_members(&state.db, gid).await?;
    let target_owner = members
        .iter()
        .any(|m| m.user.uid == Some(uid) && m.role == MemberRole::Owner);
    let owners = members
        .iter()
        .filter(|m| m.role == MemberRole::Owner)
        .count();
    if target_owner && owners <= 1 {
        return Err(ApiError::input_invalid(
            "a group must keep at least one owner",
        ));
    }
    repo::remove_group_member(&state.db, gid, uid).await?;
    let _ = repo::audit(
        &state.db,
        state.ids.next_long(),
        principal.user_id(),
        "group.member_removed",
        Some("group"),
        Some(gid),
        None,
        None,
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}
