//! Application (`client`) endpoints: CRUD, secrets, members, logo and the per-user variants.

use axum::Json;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::Value;

use crate::api::extract::{Ctx, with_client_logo};
use crate::error::{ApiError, Result, code};
use crate::models::{Client, QueryResults};
use crate::security::Auth;
use crate::state::SharedState;

async fn load_client(state: &SharedState, cid: &str) -> Result<Client> {
    crate::repo::clients::load_or_err(&state.db, cid).await
}

fn ensure_owner_or_member(state: &SharedState, cid: &str, uid: i64) -> Result<()>
where
    SharedState: Sized,
{
    futures::executor::block_on(async { Ok::<(), ApiError>(()) }).unwrap();
    let _ = (state, cid, uid);
    Ok(())
}

async fn check_owner_or_member(state: &SharedState, cid: &str, uid: i64) -> Result<()> {
    if !crate::repo::clients::is_owner_or_member(&state.db, cid, uid).await? {
        return Err(ApiError::new(code::CLIENT_NOT_FOUND));
    }
    Ok(())
}

async fn check_owner(state: &SharedState, cid: &str, uid: i64) -> Result<()> {
    if !crate::repo::clients::is_owner(&state.db, cid, uid).await? {
        return Err(ApiError::new(code::CLIENT_NOT_FOUND));
    }
    Ok(())
}

/// `GET /v1/clients`
pub async fn list_clients(
    State(state): State<SharedState>,
    auth: Auth,
    ctx: Ctx,
) -> Result<Json<QueryResults<Client>>> {
    auth.require_authority("READ_CLIENT")?;
    let base = ctx.base_url(&state);
    let offset = ctx.params.optional_i32("offset")?;
    let limit = Some(ctx.params.optional_i32("limit")?.unwrap_or(10));
    let order = ctx.params.list("order");
    let result = match ctx.params.optional("q") {
        Some(keywords) => {
            crate::repo::clients::search(&state.db, &keywords, &order, offset, limit).await?
        }
        None => crate::repo::clients::list(&state.db, &order, offset, limit).await?,
    };
    Ok(Json(map_clients(&base, result)))
}

fn map_clients(base: &str, result: QueryResults<Client>) -> QueryResults<Client> {
    QueryResults::new(
        result
            .data
            .into_iter()
            .map(|client| with_client_logo(base, client))
            .collect(),
        result.count,
    )
}

/// `GET /v1/users/{uid}/clients`
pub async fn list_user_clients(
    State(state): State<SharedState>,
    auth: Auth,
    Path(uid): Path<i64>,
    ctx: Ctx,
) -> Result<Json<QueryResults<Client>>> {
    auth.require_self_or_authority(uid, "READ_CLIENT")?;
    let base = ctx.base_url(&state);
    let offset = ctx.params.optional_i32("offset")?;
    let limit = Some(ctx.params.optional_i32("limit")?.unwrap_or(10));
    let order = ctx.params.list("order");
    let result = match ctx.params.optional("q") {
        Some(keywords) => {
            crate::repo::clients::search_by_user(&state.db, uid, &keywords, &order, offset, limit)
                .await?
        }
        None => crate::repo::clients::list_by_user(&state.db, uid, &order, offset, limit).await?,
    };
    Ok(Json(map_clients(&base, result)))
}

/// `GET /v1/clients/{cid}`
pub async fn get_client(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
    ctx: Ctx,
) -> Result<Json<Client>> {
    auth.require_authority("READ_CLIENT")?;
    Ok(Json(with_client_logo(
        &ctx.base_url(&state),
        load_client(&state, &cid).await?,
    )))
}

/// `GET /v1/users/{uid}/clients/{cid}`
pub async fn get_user_client(
    State(state): State<SharedState>,
    auth: Auth,
    Path((uid, cid)): Path<(i64, String)>,
    ctx: Ctx,
) -> Result<Json<Client>> {
    auth.require_self_or_authority(uid, "READ_CLIENT")?;
    check_owner_or_member(&state, &cid, uid).await?;
    Ok(Json(with_client_logo(
        &ctx.base_url(&state),
        load_client(&state, &cid).await?,
    )))
}

/// `POST /v1/clients`
pub async fn create_client(
    State(state): State<SharedState>,
    auth: Auth,
    ctx: Ctx,
) -> Result<Json<Client>> {
    auth.require_authority("WRITE_CLIENT")?;
    let uid = ctx.params.required("uid")?.parse::<i64>().map_err(|_| {
        ApiError::input_invalid("invalid uid")
    })?;
    let client = create(
        &state,
        uid,
        ctx.params.required("name")?,
        ctx.params.optional("description").unwrap_or_default(),
        ctx.params.optional("redirectUri").unwrap_or_default(),
        ctx.params.optional_ids("scopes")?.unwrap_or_default(),
        ctx.params.optional_ids("grantTypes")?.unwrap_or_default(),
        ctx.params.optional_i32("accessTokenValidity")?,
        ctx.params.optional_i32("refreshTokenValidity")?,
        ctx.params.optional("additionalInformation"),
        ctx.params.optional_i32("status")?.unwrap_or(0),
    )
    .await?;
    Ok(Json(with_client_logo(
        &ctx.base_url(&state),
        client,
    )))
}

/// `POST /v1/users/{uid}/clients`
pub async fn create_user_client(
    State(state): State<SharedState>,
    auth: Auth,
    Path(uid): Path<i64>,
    ctx: Ctx,
) -> Result<Json<Client>> {
    auth.require_self_or_authority(uid, "WRITE_CLIENT")?;
    let client = create(
        &state,
        uid,
        ctx.params.required("name")?,
        ctx.params.optional("description").unwrap_or_default(),
        ctx.params.optional("redirectUri").unwrap_or_default(),
        ctx.params.optional_ids("scopes")?.unwrap_or_default(),
        ctx.params.optional_ids("grantTypes")?.unwrap_or_default(),
        None,
        None,
        None,
        0,
    )
    .await?;
    Ok(Json(with_client_logo(
        &ctx.base_url(&state),
        client,
    )))
}

#[allow(clippy::too_many_arguments)]
async fn create(
    state: &SharedState,
    uid: i64,
    name: String,
    description: String,
    redirect_uri: String,
    scopes: Vec<i64>,
    grant_types: Vec<i64>,
    access_validity: Option<i32>,
    refresh_validity: Option<i32>,
    additional: Option<String>,
    status: i32,
) -> Result<Client> {
    let cid = state.ids.next_client_id();
    let secret = state.ids.client_secret();
    let hashed = bcrypt::hash(&secret, 10)
        .map_err(|e| ApiError::internal(format!("cannot hash secret: {e}")))?;
    let inserted = crate::repo::clients::insert(
        &state.db,
        &cid,
        uid,
        Some(&hashed),
        &name,
        &description,
        &redirect_uri,
        access_validity,
        refresh_validity,
        additional.as_deref(),
        status,
    )
    .await?;
    if !inserted {
        return Err(ApiError::new(code::CREATE_CLIENT_FAIL));
    }
    if !scopes.is_empty() {
        crate::repo::clients::add_scopes(&state.db, &cid, &scopes, false).await?;
    }
    if !grant_types.is_empty() {
        crate::repo::clients::add_grant_types(&state.db, &cid, &grant_types).await?;
    }
    load_client(state, &cid).await
}

/// `DELETE /v1/clients` and `DELETE /v1/clients/{cid}`
pub async fn delete_clients(
    State(state): State<SharedState>,
    auth: Auth,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("WRITE_CLIENT")?;
    let cids = ctx.params.list("cids");
    if cids.is_empty() {
        return Err(ApiError::input_invalid("cids is required"));
    }
    delete_clients_impl(&state, &cids).await
}

pub async fn delete_client(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
) -> Result<()> {
    auth.require_authority("WRITE_CLIENT")?;
    delete_clients_impl(&state, &[cid]).await
}

async fn delete_clients_impl(state: &SharedState, cids: &[String]) -> Result<()> {
    for cid in cids {
        let _ = state
            .storage
            .remove(&format!("clients/{cid}/logo"))
            .await;
    }
    if !crate::repo::clients::delete_many(&state.db, cids).await? {
        return Err(ApiError::new(code::DELETE_CLIENT_FAIL));
    }
    Ok(())
}

/// `DELETE /v1/users/{uid}/clients`
pub async fn delete_user_clients(
    State(state): State<SharedState>,
    auth: Auth,
    Path(uid): Path<i64>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_self_or_authority(uid, "WRITE_CLIENT")?;
    let cids = ctx.params.list("cids");
    if cids.is_empty() {
        return Err(ApiError::input_invalid("cids is required"));
    }
    if !crate::repo::clients::delete_user_clients(&state.db, uid, &cids).await? {
        return Err(ApiError::new(code::DELETE_CLIENT_FAIL));
    }
    Ok(())
}

/// `DELETE /v1/users/{uid}/clients/{cid}`
pub async fn delete_user_client(
    State(state): State<SharedState>,
    auth: Auth,
    Path((uid, cid)): Path<(i64, String)>,
) -> Result<()> {
    auth.require_self_or_authority(uid, "WRITE_CLIENT")?;
    if !crate::repo::clients::is_owner_or_member(&state.db, &cid, uid).await? {
        return Err(ApiError::new(code::ACCESS_DENIED));
    }
    if !crate::repo::clients::delete_user_clients(&state.db, uid, &[cid]).await? {
        return Err(ApiError::new(code::DELETE_CLIENT_FAIL));
    }
    Ok(())
}

/// `PUT /v1/clients/{cid}/secret` and the user variant: returns the new plaintext secret.
pub async fn update_secret(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
) -> Result<Json<String>> {
    auth.require_authority("WRITE_CLIENT")?;
    rotate_secret(&state, &cid).await.map(Json)
}

pub async fn update_user_secret(
    State(state): State<SharedState>,
    auth: Auth,
    Path((uid, cid)): Path<(i64, String)>,
) -> Result<Json<String>> {
    auth.require_self_or_authority(uid, "WRITE_CLIENT")?;
    check_owner_or_member(&state, &cid, uid).await?;
    rotate_secret(&state, &cid).await.map(Json)
}

async fn rotate_secret(state: &SharedState, cid: &str) -> Result<String> {
    let secret = state.ids.client_secret();
    let hashed = bcrypt::hash(&secret, 10)
        .map_err(|e| ApiError::internal(format!("cannot hash secret: {e}")))?;
    if !crate::repo::clients::update_secret(&state.db, cid, &hashed).await? {
        return Err(ApiError::details(
            code::UPDATE_CLIENT_FAIL,
            "fail to update client secret",
        ));
    }
    Ok(secret)
}

macro_rules! simple_update {
    ($name:ident, $user_name:ident, $field:literal, $repo:path, $kind:ty, $err:literal) => {
        pub async fn $name(
            State(state): State<SharedState>,
            auth: Auth,
            Path(cid): Path<String>,
            ctx: Ctx,
        ) -> Result<()> {
            auth.require_authority("WRITE_CLIENT")?;
            let value: String = ctx.params.required($field)?;
            if !$repo(&state.db, &cid, &value).await? {
                return Err(ApiError::details(code::UPDATE_CLIENT_FAIL, $err));
            }
            Ok(())
        }

        pub async fn $user_name(
            State(state): State<SharedState>,
            auth: Auth,
            Path((uid, cid)): Path<(i64, String)>,
            ctx: Ctx,
        ) -> Result<()> {
            auth.require_self_or_authority(uid, "WRITE_CLIENT")?;
            check_owner_or_member(&state, &cid, uid).await?;
            let value: String = ctx.params.required($field)?;
            if !$repo(&state.db, &cid, &value).await? {
                return Err(ApiError::details(code::UPDATE_CLIENT_FAIL, $err));
            }
            Ok(())
        }
    };
}

simple_update!(
    update_name,
    update_user_name,
    "name",
    crate::repo::clients::update_name,
    &str,
    "fail to update client name"
);

/// `PUT /v1/clients/{cid}/description`
pub async fn update_description(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("WRITE_CLIENT")?;
    let value = ctx.params.required("description")?;
    if !crate::repo::clients::update_description(&state.db, &cid, &value).await? {
        return Err(ApiError::details(
            code::UPDATE_CLIENT_FAIL,
            "fail to update client description",
        ));
    }
    Ok(())
}

pub async fn update_user_description(
    State(state): State<SharedState>,
    auth: Auth,
    Path((uid, cid)): Path<(i64, String)>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_self_or_authority(uid, "WRITE_CLIENT")?;
    check_owner_or_member(&state, &cid, uid).await?;
    let value = ctx.params.required("description")?;
    if !crate::repo::clients::update_description(&state.db, &cid, &value).await? {
        return Err(ApiError::details(
            code::UPDATE_CLIENT_FAIL,
            "fail to update client description",
        ));
    }
    Ok(())
}

/// `PUT /v1/clients/{cid}/redirect`
pub async fn update_redirect(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("WRITE_CLIENT")?;
    let value = ctx.params.required("redirectUri")?;
    if !crate::repo::clients::update_redirect_uri(&state.db, &cid, &value).await? {
        return Err(ApiError::details(
            code::UPDATE_CLIENT_FAIL,
            "fail to update client redirect uri",
        ));
    }
    Ok(())
}

pub async fn update_user_redirect(
    State(state): State<SharedState>,
    auth: Auth,
    Path((uid, cid)): Path<(i64, String)>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_self_or_authority(uid, "WRITE_CLIENT")?;
    check_owner_or_member(&state, &cid, uid).await?;
    let value = ctx.params.required("redirectUri")?;
    if !crate::repo::clients::update_redirect_uri(&state.db, &cid, &value).await? {
        return Err(ApiError::details(
            code::UPDATE_CLIENT_FAIL,
            "fail to update client redirect uri",
        ));
    }
    Ok(())
}

/// `PUT /v1/clients/{cid}/status`
pub async fn update_status(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("WRITE_CLIENT")?;
    let value = ctx.params.i32("status")?;
    if !crate::repo::clients::update_status(&state.db, &cid, value).await? {
        return Err(ApiError::details(
            code::UPDATE_CLIENT_FAIL,
            "fail to update client status",
        ));
    }
    Ok(())
}

/// `PUT /v1/clients/{cid}/access-token-validity`
pub async fn update_access_token_validity(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("WRITE_CLIENT")?;
    let value = ctx.params.i32("accessTokenValidity")?;
    if !crate::repo::clients::update_access_token_validity(&state.db, &cid, value).await? {
        return Err(ApiError::details(
            code::UPDATE_CLIENT_FAIL,
            "fail to update client access token validity",
        ));
    }
    Ok(())
}

/// `PUT /v1/clients/{cid}/refresh-token-validity`
pub async fn update_refresh_token_validity(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("WRITE_CLIENT")?;
    let value = ctx.params.i32("refreshTokenValidity")?;
    if !crate::repo::clients::update_refresh_token_validity(&state.db, &cid, value).await? {
        return Err(ApiError::details(
            code::UPDATE_CLIENT_FAIL,
            "fail to update client refresh token validity",
        ));
    }
    Ok(())
}

/// `PUT /v1/clients/{cid}/members` and `DELETE`
pub async fn add_members(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("WRITE_CLIENT")?;
    let uids = ctx.params.ids("uids")?;
    crate::repo::clients::add_members(&state.db, &cid, &uids).await?;
    Ok(())
}

pub async fn remove_members(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("WRITE_CLIENT")?;
    let uids = ctx.params.ids("uids")?;
    crate::repo::clients::remove_members(&state.db, &cid, &uids).await?;
    Ok(())
}

pub async fn add_user_members(
    State(state): State<SharedState>,
    auth: Auth,
    Path((uid, cid)): Path<(i64, String)>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_self_or_authority(uid, "WRITE_CLIENT")?;
    check_owner(&state, &cid, uid).await?;
    let uids = ctx.params.ids("uids")?;
    crate::repo::clients::add_members(&state.db, &cid, &uids).await?;
    Ok(())
}

pub async fn remove_user_members(
    State(state): State<SharedState>,
    auth: Auth,
    Path((uid, cid)): Path<(i64, String)>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_self_or_authority(uid, "WRITE_CLIENT")?;
    check_owner(&state, &cid, uid).await?;
    let uids = ctx.params.ids("uids")?;
    crate::repo::clients::remove_members(&state.db, &cid, &uids).await?;
    Ok(())
}

/// `PUT /v1/clients/{cid}/logo` / user variant
pub async fn update_logo(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
    ctx: Ctx,
) -> Result<Response> {
    auth.require_authority("WRITE_CLIENT")?;
    store_logo(&state, ctx, &cid).await
}

pub async fn update_user_logo(
    State(state): State<SharedState>,
    auth: Auth,
    Path((uid, cid)): Path<(i64, String)>,
    ctx: Ctx,
) -> Result<Response> {
    auth.require_self_or_authority(uid, "WRITE_CLIENT")?;
    check_owner_or_member(&state, &cid, uid).await?;
    store_logo(&state, ctx, &cid).await
}

async fn store_logo(state: &SharedState, ctx: Ctx, cid: &str) -> Result<Response> {
    let key = format!("clients/{cid}/logo");
    if state.storage.is_restful() {
        let url = state
            .storage
            .presigned_url(&key, "PUT", ctx.header("content-type"))?;
        return Ok(Response::builder()
            .status(StatusCode::TEMPORARY_REDIRECT)
            .header(header::LOCATION, url)
            .body(Body::empty())
            .unwrap());
    }
    state.storage.put(&key, &ctx.body).await?;
    Ok(StatusCode::OK.into_response())
}

/// `GET /v1/clients/{cid}/logo` / user variant (public)
pub async fn get_logo(
    State(state): State<SharedState>,
    Path(cid): Path<String>,
) -> Result<Response> {
    serve_logo(&state, &cid).await
}

pub async fn get_user_logo(
    State(state): State<SharedState>,
    Path((_uid, cid)): Path<(i64, String)>,
) -> Result<Response> {
    serve_logo(&state, &cid).await
}

async fn serve_logo(state: &SharedState, cid: &str) -> Result<Response> {
    let key = format!("clients/{cid}/logo");
    if state.storage.is_restful() {
        let url = state.storage.presigned_url(&key, "GET", None)?;
        return Ok(Response::builder()
            .status(StatusCode::FOUND)
            .header(header::LOCATION, url)
            .body(Body::empty())
            .unwrap());
    }
    if !state.storage.exists(&key).await {
        return Err(ApiError::details(code::RESOURCE_NOT_FOUND, "logo not found"));
    }
    let bytes = state.storage.get(&key).await?;
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "image/*")
        .body(Body::from(bytes))
        .unwrap())
}

/// `GET /v1/clients/{cid}/authorities` (string list)
pub async fn list_client_authorities(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
) -> Result<Json<Vec<String>>> {
    auth.require_authority("READ_CLIENT")?;
    Ok(Json(
        crate::repo::clients::authority_names(&state.db, &cid).await?,
    ))
}

pub async fn list_user_client_authorities(
    State(state): State<SharedState>,
    auth: Auth,
    Path((uid, cid)): Path<(i64, String)>,
) -> Result<Json<Vec<String>>> {
    auth.require_self_or_authority(uid, "READ_CLIENT")?;
    check_owner_or_member(&state, &cid, uid).await?;
    Ok(Json(
        crate::repo::clients::authority_names(&state.db, &cid).await?,
    ))
}

/// `GET /v1/clients/{cid}/scopes` / `types`
pub async fn list_client_scopes(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
) -> Result<Json<Value>> {
    auth.require_authority("READ_CLIENT")?;
    Ok(Json(serde_json::to_value(
        crate::repo::clients::scope_rows(&state.db, &cid).await?,
    )?))
}

pub async fn list_user_client_scopes(
    State(state): State<SharedState>,
    auth: Auth,
    Path((uid, cid)): Path<(i64, String)>,
) -> Result<Json<Value>> {
    auth.require_self_or_authority(uid, "READ_CLIENT")?;
    check_owner_or_member(&state, &cid, uid).await?;
    Ok(Json(serde_json::to_value(
        crate::repo::clients::scope_rows(&state.db, &cid).await?,
    )?))
}

pub async fn list_client_types(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
) -> Result<Json<Value>> {
    auth.require_authority("READ_CLIENT")?;
    Ok(Json(serde_json::to_value(
        crate::repo::clients::grant_types_of(&state.db, &cid).await?,
    )?))
}

pub async fn list_user_client_types(
    State(state): State<SharedState>,
    auth: Auth,
    Path((uid, cid)): Path<(i64, String)>,
) -> Result<Json<Value>> {
    auth.require_self_or_authority(uid, "READ_CLIENT")?;
    check_owner_or_member(&state, &cid, uid).await?;
    Ok(Json(serde_json::to_value(
        crate::repo::clients::grant_types_of(&state.db, &cid).await?,
    )?))
}

/// Shared helpers for the scope/type relation endpoints.
pub async fn add_scopes(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("WRITE_CLIENT")?;
    let sids = ctx.params.ids("sid")?;
    crate::repo::clients::add_scopes(&state.db, &cid, &sids, false).await?;
    Ok(())
}

pub async fn remove_scopes(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("WRITE_CLIENT")?;
    let sids = ctx.params.ids("sid")?;
    crate::repo::clients::remove_scopes(&state.db, &cid, &sids).await?;
    Ok(())
}

pub async fn add_user_scopes(
    State(state): State<SharedState>,
    auth: Auth,
    Path((uid, cid)): Path<(i64, String)>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_self_or_authority(uid, "WRITE_CLIENT")?;
    check_owner_or_member(&state, &cid, uid).await?;
    let sids = ctx.params.ids("sid")?;
    crate::repo::clients::add_scopes(&state.db, &cid, &sids, false).await?;
    Ok(())
}

pub async fn remove_user_scopes(
    State(state): State<SharedState>,
    auth: Auth,
    Path((uid, cid)): Path<(i64, String)>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_self_or_authority(uid, "WRITE_CLIENT")?;
    check_owner_or_member(&state, &cid, uid).await?;
    let sids = ctx.params.ids("sid")?;
    crate::repo::clients::remove_scopes(&state.db, &cid, &sids).await?;
    Ok(())
}

pub async fn add_types(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("WRITE_CLIENT")?;
    let tids = ctx.params.ids("tid")?;
    crate::repo::clients::add_grant_types(&state.db, &cid, &tids).await?;
    Ok(())
}

pub async fn remove_types(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("WRITE_CLIENT")?;
    let tids = ctx.params.ids("tid")?;
    crate::repo::clients::remove_grant_types(&state.db, &cid, &tids).await?;
    Ok(())
}

pub async fn add_user_types(
    State(state): State<SharedState>,
    auth: Auth,
    Path((uid, cid)): Path<(i64, String)>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_self_or_authority(uid, "WRITE_CLIENT")?;
    check_owner_or_member(&state, &cid, uid).await?;
    let tids = ctx.params.ids("tid")?;
    crate::repo::clients::add_grant_types(&state.db, &cid, &tids).await?;
    Ok(())
}

pub async fn remove_user_types(
    State(state): State<SharedState>,
    auth: Auth,
    Path((uid, cid)): Path<(i64, String)>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_self_or_authority(uid, "WRITE_CLIENT")?;
    check_owner_or_member(&state, &cid, uid).await?;
    let tids = ctx.params.ids("tid")?;
    crate::repo::clients::remove_grant_types(&state.db, &cid, &tids).await?;
    Ok(())
}

pub async fn set_client_authorities(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("GRANT_CLIENT")?;
    let aids = ctx.params.ids("authorityId")?;
    crate::repo::clients::add_authorities(&state.db, &cid, &aids).await?;
    Ok(())
}

pub async fn delete_client_authorities(
    State(state): State<SharedState>,
    auth: Auth,
    Path(cid): Path<String>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("GRANT_CLIENT")?;
    let aids = ctx.params.ids("authorityId")?;
    crate::repo::clients::remove_authorities(&state.db, &cid, &aids).await?;
    Ok(())
}

pub async fn set_user_client_authorities(
    State(state): State<SharedState>,
    auth: Auth,
    _ctx: Ctx,
    Path((_uid, _cid)): Path<(i64, String)>,
) -> Result<()> {
    // There is no PUT variant for the per-user path in the legacy controller.
    auth.require_authority("GRANT_CLIENT")?;
    Err(ApiError::not_found())
}

pub async fn ensure_owner_or_member_check(
    state: &SharedState,
    cid: &str,
    uid: i64,
) -> Result<()> {
    check_owner_or_member(state, cid, uid).await
}