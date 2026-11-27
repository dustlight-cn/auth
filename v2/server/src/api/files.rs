//! Avatar and application logo endpoints.

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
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

fn image_response(bytes: Vec<u8>, key: &str) -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, storage::mime_for_key(key)),
            (header::CACHE_CONTROL, "public, max-age=300"),
        ],
        bytes,
    )
        .into_response()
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
    Ok(image_response(
        storage::load(&state.cfg.storage, &key).await?,
        &key,
    ))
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

/// `GET /v2/apps/{aid}/logo`
pub async fn get_logo(State(state): State<SharedState>, Path(aid): Path<i64>) -> Result<Response> {
    let app = repo::app_by_id(&state.db, aid)
        .await?
        .ok_or_else(|| ApiError::new(code::RESOURCE_NOT_FOUND))?;
    let key = app
        .logo_key
        .ok_or_else(|| ApiError::new(code::RESOURCE_NOT_FOUND))?;
    Ok(image_response(
        storage::load(&state.cfg.storage, &key).await?,
        &key,
    ))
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
