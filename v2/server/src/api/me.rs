//! Current user endpoints (`/v2/me`).

use axum::Json;

use crate::api::AppJson;
use axum::extract::{Path, State};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::authn::{self, Principal};
use crate::error::{code, ApiError, Result};
use crate::models::{Grant, GroupRef};
use crate::repo;
use crate::state::SharedState;

#[derive(Debug, Deserialize)]
pub struct PatchMeRequest {
    pub display_name: Option<String>,
    pub email: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ChangePasswordRequest {
    pub old_password: String,
    pub new_password: String,
}

/// `GET /v2/me`
pub async fn get_me(State(state): State<SharedState>, principal: Principal) -> Result<Json<Value>> {
    let user = principal.require_user()?;
    let groups = repo::groups_for_user(&state.db, user.id)
        .await?
        .into_iter()
        .map(|(group, role)| GroupRef {
            gid: Some(group.id),
            slug: group.slug.clone(),
            name: group.name.clone(),
            role,
            logo: group
                .logo_key
                .as_ref()
                .map(|_| format!("/v2/groups/{}/logo", group.id)),
        })
        .collect::<Vec<_>>();
    Ok(Json(serde_json::to_value(
        user.to_user(Some(groups), principal.is_platform_admin),
    )?))
}

/// `PATCH /v2/me`
pub async fn patch_me(
    State(state): State<SharedState>,
    principal: Principal,
    AppJson(req): AppJson<PatchMeRequest>,
) -> Result<Json<Value>> {
    let user = principal.require_user()?;
    if let Some(display_name) = req.display_name.as_deref() {
        if display_name.trim().is_empty() || display_name.chars().count() > 64 {
            return Err(ApiError::input_invalid(
                "display_name must be 1..64 characters",
            ));
        }
    }
    if let Some(email) = req.email.as_deref().filter(|e| !e.trim().is_empty()) {
        let re = regex::Regex::new(&state.cfg.rules.email)
            .map_err(|e| ApiError::internal(format!("bad email pattern: {e}")))?;
        if !re.is_match(email) {
            return Err(ApiError::new(code::EMAIL_INVALID));
        }
    }
    repo::update_user_profile(
        &state.db,
        user.id,
        req.display_name.as_deref(),
        req.email.as_deref().filter(|e| !e.trim().is_empty()),
    )
    .await?;
    let updated = repo::user_by_id(&state.db, user.id)
        .await?
        .ok_or_else(|| ApiError::new(code::USER_NOT_FOUND))?;
    Ok(Json(serde_json::to_value(
        updated.to_user(None, principal.is_platform_admin),
    )?))
}

/// `PUT /v2/me/password`
pub async fn change_password(
    State(state): State<SharedState>,
    principal: Principal,
    AppJson(req): AppJson<ChangePasswordRequest>,
) -> Result<Json<Value>> {
    let user = principal.require_user()?;
    if !authn::verify_password(&req.old_password, &user.password_hash) {
        return Err(ApiError::new(code::PASSWORD_INVALID));
    }
    if req.old_password == req.new_password {
        return Err(ApiError::details(
            code::UPDATE_PASSWORD_FAIL_ORIGINAL_PASSWORD,
            "New password must differ",
        ));
    }
    let re = regex::Regex::new(&state.cfg.rules.password)
        .map_err(|e| ApiError::internal(format!("bad password pattern: {e}")))?;
    if let Some(reason) = crate::authn::weak_password(&req.new_password, &user.username) {
        return Err(ApiError::input_invalid(reason));
    }
    if !re.is_match(&req.new_password) {
        return Err(ApiError::new(code::PASSWORD_INVALID));
    }
    let hash = authn::hash_password(&req.new_password)?;
    repo::update_user_password(&state.db, user.id, &hash).await?;
    // a password change should sign the user out everywhere else
    let keep = principal
        .token
        .session_id
        .as_deref()
        .and_then(|sid| uuid::Uuid::parse_str(sid).ok());
    if let Ok(revoked) = repo::revoke_other_sessions(&state.db, user.id, keep).await {
        for sid in revoked {
            let _ = state
                .store
                .mark_session_revoked(&sid.to_string(), 24 * 60 * 60 * 1000)
                .await;
        }
    }
    let _ = repo::audit(
        &state.db,
        state.ids.next_long(),
        Some(user.id),
        "user.password_changed",
        Some("user"),
        Some(user.id),
        None,
        None,
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}

/// `GET /v2/me/groups`
pub async fn my_groups(
    State(state): State<SharedState>,
    principal: Principal,
) -> Result<Json<Value>> {
    let user = principal.require_user()?;
    let groups = repo::groups_for_user(&state.db, user.id).await?;
    let items: Vec<Value> = groups
        .into_iter()
        .map(|(group, role)| {
            serde_json::to_value(group.to_group(Some(role))).unwrap_or(Value::Null)
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

/// `GET /v2/me/grants`
pub async fn my_grants(
    State(state): State<SharedState>,
    principal: Principal,
) -> Result<Json<Value>> {
    let user = principal.require_user()?;
    let rows = repo::grants_for_user(&state.db, user.id).await?;
    let mut items: Vec<Grant> = Vec::new();
    for row in rows.iter() {
        if let Some(grant) = repo::grant_to_model(&state.db, row).await? {
            items.push(grant);
        }
    }
    Ok(Json(serde_json::to_value(items)?))
}

/// `DELETE /v2/me/grants/{grant_id}`
pub async fn revoke_grant(
    State(state): State<SharedState>,
    principal: Principal,
    Path(grant_id): Path<i64>,
) -> Result<Json<Value>> {
    let user = principal.require_user()?;
    let rows = repo::grants_for_user(&state.db, user.id).await?;
    if !rows.iter().any(|row| row.id == grant_id) {
        return Err(ApiError::new(code::RESOURCE_NOT_FOUND));
    }
    let app_id = rows.iter().find(|row| row.id == grant_id).map(|row| row.app_id);
    repo::revoke_grant(&state.db, grant_id).await?;
    let _ = repo::audit(
        &state.db,
        state.ids.next_long(),
        Some(user.id),
        "grant.revoked",
        Some("grant"),
        Some(grant_id),
        None,
        None,
    )
    .await;
    // revoking consent also ends the sessions that client opened for this user
    if let Some(app_id) = app_id {
        if let Ok(Some(app)) = repo::app_by_id(&state.db, app_id).await {
            if let Ok(revoked) = repo::revoke_sessions_for_client(&state.db, user.id, &app.client_id).await {
                for sid in revoked {
                    let _ = state
                        .store
                        .mark_session_revoked(&sid.to_string(), 24 * 60 * 60 * 1000)
                        .await;
                }
            }
        }
    }
    Ok(Json(json!({ "ok": true })))
}

#[derive(Debug, serde::Serialize)]
struct SessionInfo {
    sid: String,
    client_id: String,
    ip: Option<String>,
    user_agent: Option<String>,
    created_at: DateTime<Utc>,
    last_seen_at: DateTime<Utc>,
    current: bool,
}

/// `GET /v2/me/sessions`
pub async fn my_sessions(
    State(state): State<SharedState>,
    principal: Principal,
) -> Result<Json<Value>> {
    let user = principal.require_user()?;
    let rows: Vec<(
        uuid::Uuid,
        String,
        Option<String>,
        Option<String>,
        DateTime<Utc>,
        DateTime<Utc>,
    )> = sqlx::query_as(
        "SELECT id, client_id, ip::text, user_agent, created_at, last_seen_at FROM sessions \
             WHERE user_id = $1 AND revoked_at IS NULL ORDER BY last_seen_at DESC",
    )
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    let current = principal.token.session_id.clone();
    let items: Vec<SessionInfo> = rows
        .into_iter()
        .map(
            |(id, client_id, ip, user_agent, created_at, last_seen_at)| SessionInfo {
                sid: id.to_string(),
                current: current.as_deref() == Some(&id.to_string()),
                client_id,
                ip,
                user_agent,
                created_at,
                last_seen_at,
            },
        )
        .collect();
    Ok(Json(serde_json::to_value(items)?))
}

/// `DELETE /v2/me/sessions/{sid}`
pub async fn revoke_session(
    State(state): State<SharedState>,
    principal: Principal,
    Path(sid): Path<String>,
) -> Result<Json<Value>> {
    let user = principal.require_user()?;
    let uuid =
        uuid::Uuid::parse_str(&sid).map_err(|_| ApiError::input_invalid("invalid session id"))?;
    if !repo::revoke_session(&state.db, uuid, user.id).await? {
        return Err(ApiError::new(code::RESOURCE_NOT_FOUND));
    }
    // access tokens live in Redis until they expire, so remember the revoked session id
    let _ = state
        .store
        .mark_session_revoked(&uuid.to_string(), 24 * 60 * 60 * 1000)
        .await;
    Ok(Json(json!({ "ok": true })))
}

/// `GET /v2/users/{uid}` -- public profile of any user (v1 parity: `GET /v1/users/{uid}`).
pub async fn user_profile(
    State(state): State<SharedState>,
    _principal: Principal,
    Path(uid): Path<i64>,
) -> Result<Json<Value>> {
    let user = crate::repo::user_by_id(&state.db, uid)
        .await?
        .ok_or_else(|| ApiError::new(code::RESOURCE_NOT_FOUND))?;
    Ok(Json(serde_json::json!({
        "uid": user.id,
        "username": user.username,
        "display_name": user.display_name,
        "avatar": user.avatar_key.as_ref().map(|_| format!("/v2/users/{}/avatar", user.id)),
        "status": user.status,
        "created_at": user.created_at,
    })))
}
