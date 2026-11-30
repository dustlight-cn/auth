//! Avatar and application logo endpoints.

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::{json, Value};

use crate::authn::Principal;
use crate::authz;
use crate::error::{code, ApiError, Result};
use crate::repo;
use crate::state::SharedState;
use crate::storage;

const MAX_AVATAR: usize = 2 * 1024 * 1024;

fn check_size(state: &SharedState, bytes: &Bytes) -> Result<()> {
    if bytes.is_empty() {
        return Err(ApiError::input_invalid("empty body"));
    }
    if bytes.len() > MAX_AVATAR || bytes.len() > state.cfg.storage.max_size {
        return Err(ApiError::input_invalid("image is too large (max 2 MiB)"));
    }
    Ok(())
}

/// Images live in object storage. Redirect there instead of streaming through the API, so the
/// CDN/bucket serves them and this process only answers a 307 (what v1 did, too).
async fn image_response(state: &SharedState, key: &str) -> Result<Response> {
    if let Some(url) = storage::redirect_url(&state.cfg.storage, key, 600)? {
        return Ok((
            StatusCode::TEMPORARY_REDIRECT,
            [
                (
                    header::LOCATION,
                    HeaderValue::from_str(&url)
                        .map_err(|_| ApiError::internal("invalid storage url"))?,
                ),
                (header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=300")),
            ],
        )
            .into_response());
    }
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, storage::mime_for_key(key)),
            (header::CACHE_CONTROL, "public, max-age=300"),
        ],
        storage::load(&state.cfg.storage, key).await?,
    )
        .into_response())
}

/// `GET /v2/users/{uid}/avatar`
pub async fn get_avatar(
    State(state): State<SharedState>,
    Path(uid): Path<i64>,
) -> Result<Response> {
    let user = repo::user_by_id(&state.db, uid)
        .await?
        .ok_or_else(|| ApiError::new(code::USER_NOT_FOUND))?;
    let key = user
        .avatar_key
        .ok_or_else(|| ApiError::new(code::RESOURCE_NOT_FOUND))?;
    image_response(&state, &key).await
}

/// `PUT /v2/users/{uid}/avatar` -- raw image body (png/jpeg/webp)
pub async fn put_avatar(
    State(state): State<SharedState>,
    principal: Principal,
    Path(uid): Path<i64>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>> {
    let caller = principal.require_user()?;
    if caller.id != uid && !principal.is_platform_admin {
        return Err(ApiError::access_denied(
            "You can only change your own avatar",
        ));
    }
    check_size(&state, &body)?;
    let (_, ext) = storage::detect_image(&body)
        .ok_or_else(|| ApiError::input_invalid("only PNG, JPEG or WebP images are accepted"))?;
    let key = storage::save(&state.cfg.storage, "avatars", uid, ext, &body).await?;
    sqlx::query("UPDATE users SET avatar_key = $2 WHERE id = $1")
        .bind(uid)
        .bind(&key)
        .execute(&state.db)
        .await?;
    let _ = headers;
    Ok(Json(json!({ "avatar": format!("/v2/users/{uid}/avatar") })))
}

/// `DELETE /v2/users/{uid}/avatar`
pub async fn delete_avatar(
    State(state): State<SharedState>,
    principal: Principal,
    Path(uid): Path<i64>,
) -> Result<Json<Value>> {
    let caller = principal.require_user()?;
    if caller.id != uid && !principal.is_platform_admin {
        return Err(ApiError::access_denied(
            "You can only change your own avatar",
        ));
    }
    let user = repo::user_by_id(&state.db, uid)
        .await?
        .ok_or_else(|| ApiError::new(code::USER_NOT_FOUND))?;
    if let Some(key) = user.avatar_key {
        storage::remove(&state.cfg.storage, &key).await;
    }
    sqlx::query("UPDATE users SET avatar_key = NULL WHERE id = $1")
        .bind(uid)
        .execute(&state.db)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

/// `GET /v2/groups/{gid}/logo`
pub async fn get_group_logo(
    State(state): State<SharedState>,
    Path(gid): Path<i64>,
) -> Result<Response> {
    let key: String = sqlx::query_scalar("SELECT logo_key FROM groups WHERE id = $1")
        .bind(gid)
        .fetch_optional(&state.db)
        .await?
        .flatten()
        .ok_or_else(|| ApiError::new(code::RESOURCE_NOT_FOUND))?;
    image_response(&state, &key).await
}

/// `PUT /v2/groups/{gid}/logo` -- raw image body (png/jpeg/webp)
pub async fn put_group_logo(
    State(state): State<SharedState>,
    principal: Principal,
    Path(gid): Path<i64>,
    body: Bytes,
) -> Result<Json<Value>> {
    authz::require_group_manage(&state.db, &principal, gid).await?;
    check_size(&state, &body)?;
    let (_, ext) = storage::detect_image(&body)
        .ok_or_else(|| ApiError::input_invalid("only PNG, JPEG or WebP images are accepted"))?;
    let key = storage::save(&state.cfg.storage, "group-logos", gid, ext, &body).await?;
    sqlx::query("UPDATE groups SET logo_key = $2, updated_at = now() WHERE id = $1")
        .bind(gid)
        .bind(&key)
        .execute(&state.db)
        .await?;
    Ok(Json(json!({ "logo": format!("/v2/groups/{gid}/logo") })))
}

/// `DELETE /v2/apps/{aid}/logo`
pub async fn delete_logo(
    State(state): State<SharedState>,
    principal: Principal,
    Path(aid): Path<i64>,
) -> Result<Json<Value>> {
    let (app, _) = authz::require_app_manage(&state.db, &principal, aid).await?;
    if let Some(key) = app.logo_key {
        storage::remove(&state.cfg.storage, &key).await;
    }
    sqlx::query("UPDATE apps SET logo_key = NULL, updated_at = now() WHERE id = $1")
        .bind(aid)
        .execute(&state.db)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

/// `DELETE /v2/groups/{gid}/logo`
pub async fn delete_group_logo(
    State(state): State<SharedState>,
    principal: Principal,
    Path(gid): Path<i64>,
) -> Result<Json<Value>> {
    authz::require_group_manage(&state.db, &principal, gid).await?;
    sqlx::query("UPDATE groups SET logo_key = NULL, updated_at = now() WHERE id = $1")
        .bind(gid)
        .execute(&state.db)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

/// `GET /v2/apps/{aid}/logo`
pub async fn get_logo(State(state): State<SharedState>, Path(aid): Path<i64>) -> Result<Response> {
    let app = repo::app_by_id(&state.db, aid)
        .await?
        .ok_or_else(|| ApiError::new(code::RESOURCE_NOT_FOUND))?;
    let key = app
        .logo_key
        .ok_or_else(|| ApiError::new(code::RESOURCE_NOT_FOUND))?;
    image_response(&state, &key).await
}

/// `PUT /v2/apps/{aid}/logo` -- raw image body (png/jpeg/webp)
pub async fn put_logo(
    State(state): State<SharedState>,
    principal: Principal,
    Path(aid): Path<i64>,
    body: Bytes,
) -> Result<Json<Value>> {
    authz::require_app_manage(&state.db, &principal, aid).await?;
    check_size(&state, &body)?;
    let (_, ext) = storage::detect_image(&body)
        .ok_or_else(|| ApiError::input_invalid("only PNG, JPEG or WebP images are accepted"))?;
    let key = storage::save(&state.cfg.storage, "logos", aid, ext, &body).await?;
    sqlx::query("UPDATE apps SET logo_key = $2 WHERE id = $1")
        .bind(aid)
        .bind(&key)
        .execute(&state.db)
        .await?;
    Ok(Json(json!({ "logo": format!("/v2/apps/{aid}/logo") })))
}
