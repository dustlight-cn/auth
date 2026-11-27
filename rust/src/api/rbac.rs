//! RBAC endpoints: roles, authorities, scopes and grant types.

use axum::Json;
use axum::extract::{Path, State};
use serde_json::Value;

use crate::api::extract::{Ctx, with_client_logo};
use crate::error::{ApiError, Result, code};
use crate::models::{Authority, GrantType, Role, Scope, UserRole, UserRoleClient};
use crate::security::Auth;
use crate::state::SharedState;

async fn require_client_or_member(
    state: &SharedState,
    auth: &Auth,
    client_id: &str,
    authority: &str,
) -> Result<()> {
    if !auth.client_has(authority) {
        return Err(ApiError::access_denied(format!(
            "Missing authority `{authority}`"
        )));
    }
    if auth.is_client_only() || auth.user_has(authority) {
        return Ok(());
    }
    if let Some(uid) = auth.uid() {
        if crate::repo::clients::is_owner_or_member(&state.db, client_id, uid).await? {
            return Ok(());
        }
    }
    Err(ApiError::access_denied(format!(
        "Missing authority `{authority}`"
    )))
}

fn client_id_of(auth: &Auth, ctx: &Ctx) -> String {
    ctx.params
        .optional("clientId")
        .unwrap_or_else(|| auth.client_id().to_string())
}

// ------------------------------------------------------------------------------- roles

/// `GET /v1/roles`
pub async fn list_roles(
    State(state): State<SharedState>,
    auth: Auth,
    ctx: Ctx,
) -> Result<Json<Vec<Role>>> {
    let client_id = client_id_of(&auth, &ctx);
    if let Some(ids) = ctx.params.optional_ids("id")? {
        return Ok(Json(crate::repo::rbac::roles_by_ids(&state.db, &ids).await?));
    }
    Ok(Json(
        crate::repo::rbac::list_roles_by_client(&state.db, &client_id).await?,
    ))
}

/// `PUT /v1/roles`
pub async fn set_roles(
    State(state): State<SharedState>,
    auth: Auth,
    ctx: Ctx,
) -> Result<Json<Vec<Role>>> {
    let client_id = client_id_of(&auth, &ctx);
    require_client_or_member(&state, &auth, &client_id, "WRITE_ROLE").await?;
    let mut roles: Vec<Role> = ctx.json()?;
    for role in roles.iter_mut() {
        if role.rid.is_none() {
            role.rid = Some(state.ids.next_long());
        }
    }
    let rows: Vec<(Option<i64>, Option<String>, Option<String>)> = roles
        .iter()
        .map(|r| (r.rid, r.role_name.clone(), r.role_description.clone()))
        .collect();
    crate::repo::rbac::upsert_roles(&state.db, &client_id, &rows)
        .await
        .map_err(|e| ApiError::details(code::CREATE_ROLE_FAIL, e.to_string()))?;
    Ok(Json(roles))
}

/// `DELETE /v1/roles`
pub async fn delete_roles(
    State(state): State<SharedState>,
    auth: Auth,
    ctx: Ctx,
) -> Result<()> {
    let client_id = client_id_of(&auth, &ctx);
    require_client_or_member(&state, &auth, &client_id, "WRITE_ROLE").await?;
    let ids = ctx.params.ids("id")?;
    crate::repo::rbac::delete_roles(&state.db, &ids, Some(&client_id))
        .await
        .map_err(|e| ApiError::details(code::DELETE_ROLE_FAIL, e.to_string()))?;
    Ok(())
}

/// `GET /v1/users/{uid}/roles`
pub async fn list_user_roles(
    State(state): State<SharedState>,
    auth: Auth,
    Path(uid): Path<i64>,
) -> Result<Json<Vec<UserRole>>> {
    auth.require_self_or_authority(uid, "READ_USER")?;
    Ok(Json(crate::repo::rbac::user_roles(&state.db, uid).await?))
}

/// `PUT /v1/users/{uid}/roles`
pub async fn set_user_roles(
    State(state): State<SharedState>,
    auth: Auth,
    Path(uid): Path<i64>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("GRANT_USER")?;
    let roles: Vec<UserRole> = ctx.json()?;
    let rows: Vec<(Option<i64>, Option<String>, Option<chrono::DateTime<chrono::Utc>>)> = roles
        .iter()
        .map(|r| (r.rid, r.role_name.clone(), r.expired_at))
        .collect();
    crate::repo::users::add_roles(&state.db, uid, auth.client_id(), &rows).await?;
    Ok(())
}

/// `DELETE /v1/users/{uid}/roles`
pub async fn delete_user_roles(
    State(state): State<SharedState>,
    auth: Auth,
    Path(uid): Path<i64>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("GRANT_USER")?;
    let ids = ctx.params.ids("id")?;
    crate::repo::users::remove_roles(&state.db, uid, &ids).await?;
    Ok(())
}

/// `GET /v1/users/{uid}/role-clients`
pub async fn list_user_role_clients(
    State(state): State<SharedState>,
    auth: Auth,
    Path(uid): Path<i64>,
    ctx: Ctx,
) -> Result<Json<Vec<UserRoleClient>>> {
    auth.require_client_role("READ_USER")?;
    let managed = ctx.params.optional_bool("managed")?.unwrap_or(false);
    let rows = if managed {
        crate::repo::rbac::managed_role_clients(&state.db, uid).await?
    } else {
        crate::repo::rbac::user_role_clients(&state.db, uid).await?
    };
    let base = ctx.base_url(&state);
    let rows = rows
        .into_iter()
        .map(|mut row| {
            if let Some(cid) = row.cid.clone() {
                row.logo = Some(crate::api::extract::logo_url(&base, &cid));
            }
            row
        })
        .collect();
    Ok(Json(rows))
}

/// `GET /v1/users/{uid}/clients/{cid}/roles`
pub async fn list_user_client_roles(
    State(state): State<SharedState>,
    auth: Auth,
    Path((uid, cid)): Path<(i64, String)>,
) -> Result<Json<Vec<UserRole>>> {
    auth.require_client_role("READ_USER")?;
    Ok(Json(
        crate::repo::users::roles_of(&state.db, uid, &cid).await?,
    ))
}

/// `PUT /v1/users/{uid}/clients/{cid}/roles`
pub async fn set_user_client_roles(
    State(state): State<SharedState>,
    auth: Auth,
    Path((uid, cid)): Path<(i64, String)>,
    ctx: Ctx,
) -> Result<()> {
    require_client_or_member(&state, &auth, &cid, "GRANT_USER").await?;
    let roles: Vec<UserRole> = ctx.json()?;
    let rows: Vec<(Option<i64>, Option<String>, Option<chrono::DateTime<chrono::Utc>>)> = roles
        .iter()
        .map(|r| (r.rid, r.role_name.clone(), r.expired_at))
        .collect();
    crate::repo::users::add_roles(&state.db, uid, &cid, &rows).await?;
    Ok(())
}

/// `DELETE /v1/users/{uid}/clients/{cid}/roles`
pub async fn delete_user_client_roles(
    State(state): State<SharedState>,
    auth: Auth,
    Path((uid, cid)): Path<(i64, String)>,
    ctx: Ctx,
) -> Result<()> {
    require_client_or_member(&state, &auth, &cid, "GRANT_USER").await?;
    let ids = ctx.params.ids("id")?;
    crate::repo::users::remove_roles(&state.db, uid, &ids).await?;
    Ok(())
}

// ------------------------------------------------------------------------------- authorities

/// `GET /v1/authorities`
pub async fn list_authorities(
    State(state): State<SharedState>,
    auth: Auth,
    ctx: Ctx,
) -> Result<Json<Vec<Authority>>> {
    let client_id = client_id_of(&auth, &ctx);
    if let Some(ids) = ctx.params.optional_ids("id")? {
        return Ok(Json(
            crate::repo::rbac::authorities_by_ids(&state.db, &ids).await?,
        ));
    }
    Ok(Json(
        crate::repo::rbac::list_authorities(&state.db, &client_id).await?,
    ))
}

/// `PUT /v1/authorities`
pub async fn set_authorities(
    State(state): State<SharedState>,
    auth: Auth,
    ctx: Ctx,
) -> Result<Json<Vec<Authority>>> {
    let client_id = client_id_of(&auth, &ctx);
    require_client_or_member(&state, &auth, &client_id, "WRITE_AUTHORITY").await?;
    let mut list: Vec<Authority> = ctx.json()?;
    for authority in list.iter_mut() {
        if authority.aid.is_none() {
            authority.aid = Some(state.ids.next_long());
        }
    }
    let rows: Vec<(Option<i64>, Option<String>, Option<String>)> = list
        .iter()
        .map(|a| (a.aid, a.authority_name.clone(), a.authority_description.clone()))
        .collect();
    crate::repo::rbac::upsert_authorities(&state.db, &client_id, &rows)
        .await
        .map_err(|e| ApiError::details(code::CREATE_AUTHORITY_FAIL, e.to_string()))?;
    Ok(Json(list))
}

/// `DELETE /v1/authorities`
pub async fn delete_authorities(
    State(state): State<SharedState>,
    auth: Auth,
    ctx: Ctx,
) -> Result<()> {
    let client_id = client_id_of(&auth, &ctx);
    require_client_or_member(&state, &auth, &client_id, "WRITE_AUTHORITY").await?;
    let ids: Vec<i64> = ctx.json()?;
    crate::repo::rbac::delete_authorities(&state.db, &ids, Some(&client_id))
        .await
        .map_err(|e| ApiError::details(code::DELETE_AUTHORITY_FAIL, e.to_string()))?;
    Ok(())
}

/// `GET /v1/roles/{rid}/authorities`
pub async fn list_role_authorities(
    State(state): State<SharedState>,
    _auth: Auth,
    Path(rid): Path<i64>,
) -> Result<Json<Vec<String>>> {
    Ok(Json(
        crate::repo::rbac::role_authority_names(&state.db, rid).await?,
    ))
}

/// `PUT /v1/roles/{rid}/authorities`
pub async fn set_role_authorities(
    State(state): State<SharedState>,
    auth: Auth,
    Path(rid): Path<i64>,
    ctx: Ctx,
) -> Result<()> {
    let client_id = client_id_of(&auth, &ctx);
    require_client_or_member(&state, &auth, &client_id, "GRANT_ROLE").await?;
    let aids = ctx.params.ids("authorityId")?;
    crate::repo::rbac::add_role_authorities(&state.db, rid, &aids, &client_id)
        .await
        .map_err(|e| ApiError::details(code::CREATE_AUTHORITY_FAIL, e.to_string()))?;
    Ok(())
}

/// `DELETE /v1/roles/{rid}/authorities`
pub async fn delete_role_authorities(
    State(state): State<SharedState>,
    auth: Auth,
    Path(rid): Path<i64>,
    ctx: Ctx,
) -> Result<()> {
    let client_id = client_id_of(&auth, &ctx);
    require_client_or_member(&state, &auth, &client_id, "GRANT_ROLE").await?;
    let aids = ctx.params.ids("authorityId")?;
    crate::repo::rbac::remove_role_authorities(&state.db, rid, &aids)
        .await
        .map_err(|e| ApiError::details(code::DELETE_AUTHORITY_FAIL, e.to_string()))?;
    Ok(())
}

// ------------------------------------------------------------------------------- scopes

/// `GET /v1/scopes`
pub async fn list_scopes(State(state): State<SharedState>, ctx: Ctx) -> Result<Json<Vec<Scope>>> {
    match ctx.params.optional_ids("id")? {
        Some(ids) => Ok(Json(crate::repo::rbac::scopes_by_ids(&state.db, &ids).await?)),
        None => Ok(Json(crate::repo::rbac::list_scopes(&state.db).await?)),
    }
}

/// `PUT /v1/scopes`
pub async fn set_scopes(State(state): State<SharedState>, auth: Auth, ctx: Ctx) -> Result<()> {
    auth.require_authority("WRITE_SCOPE")?;
    let mut list: Vec<Scope> = ctx.json()?;
    for scope in list.iter_mut() {
        if scope.sid.is_none() {
            scope.sid = Some(state.ids.next_long());
        }
    }
    let rows: Vec<(Option<i64>, Option<String>, Option<String>, Option<String>)> = list
        .iter()
        .map(|s| (s.sid, s.name.clone(), s.subtitle.clone(), s.description.clone()))
        .collect();
    crate::repo::rbac::upsert_scopes(&state.db, &rows).await?;
    Ok(())
}

/// `DELETE /v1/scopes`
pub async fn delete_scopes(State(state): State<SharedState>, auth: Auth, ctx: Ctx) -> Result<()> {
    auth.require_authority("WRITE_SCOPE")?;
    let ids = ctx.params.ids("id")?;
    crate::repo::rbac::delete_scopes(&state.db, &ids).await?;
    Ok(())
}

// ------------------------------------------------------------------------------- grant types

/// `GET /v1/types`
pub async fn list_types(
    State(state): State<SharedState>,
    ctx: Ctx,
) -> Result<Json<Vec<GrantType>>> {
    match ctx.params.optional_ids("tid")? {
        Some(ids) => Ok(Json(
            crate::repo::rbac::grant_types_by_ids(&state.db, &ids).await?,
        )),
        None => Ok(Json(crate::repo::rbac::list_grant_types(&state.db).await?)),
    }
}

/// `PUT /v1/types`
pub async fn set_types(State(state): State<SharedState>, auth: Auth, ctx: Ctx) -> Result<()> {
    auth.require_authority("WRITE_TYPE")?;
    let mut list: Vec<GrantType> = ctx.json()?;
    for item in list.iter_mut() {
        if item.tid.is_none() {
            item.tid = Some(state.ids.next_long());
        }
    }
    let rows: Vec<(Option<i64>, Option<String>, Option<String>)> = list
        .iter()
        .map(|t| (t.tid, t.name.clone(), t.description.clone()))
        .collect();
    crate::repo::rbac::upsert_grant_types(&state.db, &rows).await?;
    Ok(())
}

/// `DELETE /v1/types`
pub async fn delete_types(State(state): State<SharedState>, auth: Auth, ctx: Ctx) -> Result<()> {
    auth.require_authority("WRITE_TYPE")?;
    let ids = ctx.params.ids("tid")?;
    crate::repo::rbac::delete_grant_types(&state.db, &ids).await?;
    Ok(())
}

/// Unused helper kept for symmetry with the client module.
pub fn _unused(_: Value) {}