//! Application (OAuth client) endpoints (`/v2/apps` and `/v2/groups/{gid}/apps`).

use axum::Json;

use crate::api::AppJson;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::authn::{self, Principal};
use crate::authz;
use crate::error::{code, ApiError, Result};
use crate::models::{MemberRole, OwnerType, APP_ACTIVE, APP_DISABLED};
use crate::repo::{self, AppRow};
use crate::state::SharedState;

const ALLOWED_GRANT_TYPES: &[&str] = &["authorization_code", "refresh_token", "client_credentials"];

#[derive(Debug, Deserialize)]
pub struct CreateAppRequest {
    pub name: String,
    pub description: Option<String>,
    #[serde(default)]
    pub redirect_uris: Vec<String>,
    #[serde(default)]
    pub grant_types: Vec<String>,
    #[serde(default)]
    pub scopes: Vec<String>,
    #[serde(default)]
    pub is_public: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateAppRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub redirect_uris: Option<Vec<String>>,
    pub grant_types: Option<Vec<String>>,
    pub scopes: Option<Vec<String>>,
    pub status: Option<String>,
    /// Allow the client to authenticate without a secret (PKCE only).
    pub is_public: Option<bool>,
    /// Access token lifetime in seconds.
    pub access_token_ttl: Option<i32>,
    /// Refresh token lifetime in seconds.
    pub refresh_token_ttl: Option<i32>,
    /// Move the application to another group the caller owns; `0` moves it back to the caller.
    #[serde(default, deserialize_with = "de_opt_id")]
    pub group_id: Option<i64>,
}

/// IDs travel as strings in JSON elsewhere, so accept both `"123"` and `123`.
fn de_opt_id<'de, D>(deserializer: D) -> std::result::Result<Option<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    match value {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::Number(number)) => number
            .as_i64()
            .map(Some)
            .ok_or_else(|| serde::de::Error::custom("group_id must be an integer")),
        Some(serde_json::Value::String(text)) => text
            .parse::<i64>()
            .map(Some)
            .map_err(|_| serde::de::Error::custom("group_id must be an integer")),
        _ => Err(serde::de::Error::custom("group_id must be an integer")),
    }
}

fn validate_redirect_uris(uris: &[String]) -> Result<()> {
    for uri in uris {
        let parsed = url::Url::parse(uri)
            .map_err(|_| ApiError::input_invalid(format!("invalid redirect_uri: {uri}")))?;
        if !matches!(parsed.scheme(), "http" | "https") || parsed.fragment().is_some() {
            return Err(ApiError::input_invalid(format!(
                "redirect_uri must be an http(s) URL without fragment: {uri}"
            )));
        }
    }
    Ok(())
}

fn validate_grant_types(list: &[String]) -> Result<()> {
    if list.is_empty() {
        return Err(ApiError::input_invalid(
            "at least one grant_type is required",
        ));
    }
    if let Some(bad) = list
        .iter()
        .find(|g| !ALLOWED_GRANT_TYPES.contains(&g.as_str()))
    {
        return Err(ApiError::input_invalid(format!(
            "unsupported grant_type: {bad}"
        )));
    }
    Ok(())
}

fn validate_scopes(list: &[String]) -> Result<()> {
    let re = regex::Regex::new(r"^[a-zA-Z0-9:_\.-]{1,64}$").expect("valid regex");
    if let Some(bad) = list.iter().find(|s| !re.is_match(s)) {
        return Err(ApiError::input_invalid(format!("invalid scope: {bad}")));
    }
    Ok(())
}

async fn build_app(
    state: &SharedState,
    principal: &Principal,
    owner_type: OwnerType,
    owner_id: i64,
    req: CreateAppRequest,
) -> Result<Value> {
    let user = principal.require_user()?;
    if req.name.trim().is_empty() || req.name.chars().count() > 64 {
        return Err(ApiError::input_invalid("name must be 1..64 characters"));
    }
    let grant_types = if req.grant_types.is_empty() {
        vec![
            "authorization_code".to_string(),
            "refresh_token".to_string(),
        ]
    } else {
        req.grant_types.clone()
    };
    validate_grant_types(&grant_types)?;
    let scopes = if req.scopes.is_empty() {
        vec![
            "openid".to_string(),
            "profile".to_string(),
            "email".to_string(),
        ]
    } else {
        req.scopes.clone()
    };
    validate_scopes(&scopes)?;
    validate_redirect_uris(&req.redirect_uris)?;
    if !req.is_public && req.redirect_uris.is_empty() {
        return Err(ApiError::input_invalid(
            "confidential clients still need at least one redirect_uri for the authorization code flow",
        ));
    }

    let client_id = state.ids.next_client_id();
    let secret = state.ids.client_secret();
    let hash = authn::hash_password(&secret)?;
    let row = repo::insert_app(
        &state.db,
        state.ids.next_long(),
        &client_id,
        if req.is_public {
            None
        } else {
            Some(hash.as_str())
        },
        owner_type,
        owner_id,
        req.name.trim(),
        req.description.as_deref(),
        &req.redirect_uris,
        &grant_types,
        &scopes,
        req.is_public,
        user.id,
    )
    .await?;
    let _ = repo::audit(
        &state.db,
        state.ids.next_long(),
        Some(user.id),
        "app.created",
        Some("app"),
        Some(row.id),
        if owner_type == OwnerType::Group {
            Some(owner_id)
        } else {
            None
        },
        Some(json!({ "client_id": client_id })),
    )
    .await;
    let (name, slug) = repo::owner_display(&state.db, &row).await?;
    let app = repo::AppRow { ..row };
    let mut value = serde_json::to_value(app.to_app(name, slug))?;
    if let Value::Object(map) = &mut value {
        map.insert("client_secret".into(), json!(secret));
    }
    Ok(value)
}

/// `POST /v2/apps` -- personal application
pub async fn create_personal_app(
    State(state): State<SharedState>,
    principal: Principal,
    AppJson(req): AppJson<CreateAppRequest>,
) -> Result<Json<Value>> {
    let user = principal.require_user()?;
    let value = build_app(&state, &principal, OwnerType::User, user.id, req).await?;
    Ok(Json(value))
}

/// `POST /v2/groups/{gid}/apps` -- organization application
pub async fn create_group_app(
    State(state): State<SharedState>,
    principal: Principal,
    Path(gid): Path<i64>,
    AppJson(req): AppJson<CreateAppRequest>,
) -> Result<Json<Value>> {
    // both owners and members may create applications for the organization
    authz::require_group_read(&state.db, &principal, gid).await?;
    let value = build_app(&state, &principal, OwnerType::Group, gid, req).await?;
    Ok(Json(value))
}

fn to_value(row: &AppRow, name: String, slug: Option<String>) -> Value {
    serde_json::to_value(row.to_app(name, slug)).unwrap_or(Value::Null)
}

async fn page_of_apps(state: &SharedState, rows: Vec<AppRow>) -> Result<Vec<Value>> {
    let mut items = Vec::with_capacity(rows.len());
    for row in rows.iter() {
        let (name, slug) = repo::owner_display(&state.db, row).await?;
        items.push(to_value(row, name, slug));
    }
    Ok(items)
}

/// `GET /v2/apps`
pub async fn list_my_apps(
    State(state): State<SharedState>,
    principal: Principal,
) -> Result<Json<Value>> {
    let user = principal.require_user()?;
    let (rows, _) = repo::list_apps_for_user(&state.db, user.id, None, 200, None).await?;
    let items = page_of_apps(&state, rows).await?;
    Ok(Json(json!({ "items": items })))
}

/// `GET /v2/groups/{gid}/apps`
pub async fn list_group_apps(
    State(state): State<SharedState>,
    principal: Principal,
    Path(gid): Path<i64>,
) -> Result<Json<Value>> {
    authz::require_group_read(&state.db, &principal, gid).await?;
    let (rows, _) = repo::list_apps_for_group(&state.db, gid, None, 200, None).await?;
    let items = page_of_apps(&state, rows).await?;
    Ok(Json(json!({ "items": items })))
}

/// `GET /v2/apps/{aid}`
pub async fn get_app(
    State(state): State<SharedState>,
    principal: Principal,
    Path(aid): Path<i64>,
) -> Result<Json<Value>> {
    let app = repo::app_by_id(&state.db, aid)
        .await?
        .ok_or_else(|| ApiError::new(code::RESOURCE_NOT_FOUND))?;
    let access = authz::app_access(&state.db, &principal, &app).await?;
    if !access.read {
        return Err(ApiError::new(code::RESOURCE_NOT_FOUND));
    }
    let (name, slug) = repo::owner_display(&state.db, &app).await?;
    Ok(Json(to_value(&app, name, slug)))
}

/// `PATCH /v2/apps/{aid}`
pub async fn update_app(
    State(state): State<SharedState>,
    principal: Principal,
    Path(aid): Path<i64>,
    AppJson(req): AppJson<UpdateAppRequest>,
) -> Result<Json<Value>> {
    let (app, _) = authz::require_app_manage(&state.db, &principal, aid).await?;
    let mut transfer: Option<(Option<i64>, i64)> = None;
    if let Some(target) = req.group_id {
        let current_group = if app.owner_kind() == OwnerType::Group {
            Some(app.owner_id)
        } else {
            None
        };
        if target == 0 {
            if current_group.is_none() {
                return Err(ApiError::input_invalid(
                    "the application already belongs to a person",
                ));
            }
            let Some(user_id) = principal.user_id() else {
                return Err(ApiError::access_denied(
                    "Only a signed-in user can own an application",
                ));
            };
            transfer = Some((current_group, user_id));
        } else {
            if current_group == Some(target) {
                return Err(ApiError::input_invalid(
                    "the application already belongs to this group",
                ));
            }
            repo::group_by_id(&state.db, target)
                .await?
                .ok_or_else(|| ApiError::input_invalid("unknown target group"))?;
            if !principal.is_platform_admin {
                let Some(uid) = principal.user_id() else {
                    return Err(ApiError::access_denied(
                        "You must be an owner of the target group",
                    ));
                };
                let role = repo::group_role(&state.db, target, uid).await?;
                if role != Some(MemberRole::Owner) {
                    return Err(ApiError::access_denied(
                        "You must be an owner of the target group",
                    ));
                }
            }
            transfer = Some((current_group, target));
        }
    }
    if let Some(name) = req.name.as_deref() {
        if name.trim().is_empty() || name.chars().count() > 64 {
            return Err(ApiError::input_invalid("name must be 1..64 characters"));
        }
    }
    if let Some(grant_types) = req.grant_types.as_ref() {
        validate_grant_types(grant_types)?;
    }
    if let Some(scopes) = req.scopes.as_ref() {
        validate_scopes(scopes)?;
    }
    if let Some(uris) = req.redirect_uris.as_ref() {
        validate_redirect_uris(uris)?;
    }
    let status = match req.status.as_deref() {
        Some("active") => Some(APP_ACTIVE),
        Some("disabled") => Some(APP_DISABLED),
        Some(other) => {
            let _ = &app;
            return Err(ApiError::input_invalid(format!("unknown status: {other}")));
        }
        None => None,
    };
    if let Some(ttl) = req.access_token_ttl {
        if !(60..=86_400).contains(&ttl) {
            return Err(ApiError::input_invalid(
                "access_token_ttl must be between 60 and 86400 seconds",
            ));
        }
    }
    if let Some(ttl) = req.refresh_token_ttl {
        if !(300..=2_592_000).contains(&ttl) {
            return Err(ApiError::input_invalid(
                "refresh_token_ttl must be between 300 and 2592000 seconds",
            ));
        }
    }
    repo::update_app(
        &state.db,
        aid,
        req.name.as_deref().map(str::trim),
        req.description.as_deref(),
        req.redirect_uris.as_deref(),
        req.grant_types.as_deref(),
        req.scopes.as_deref(),
        status,
        req.is_public,
        req.access_token_ttl,
        req.refresh_token_ttl,
    )
    .await?;
    if let Some((from_group, to)) = transfer {
        let target_group = if req.group_id == Some(0) { None } else { Some(to) };
        repo::move_app(
            &state.db,
            aid,
            if target_group.is_some() {
                OwnerType::Group
            } else {
                OwnerType::User
            },
            to,
        )
        .await?;
        let _ = repo::audit(
            &state.db,
            state.ids.next_long(),
            principal.user_id(),
            "app.transferred",
            Some("app"),
            Some(aid),
            None,
            Some(json!({
                "from_group": from_group,
                "to_group": target_group,
                "to_user": if target_group.is_none() { Some(to) } else { None },
            })),
        )
        .await;
    }
    let _ = repo::audit(
        &state.db,
        state.ids.next_long(),
        principal.user_id(),
        "app.updated",
        Some("app"),
        Some(aid),
        None,
        None,
    )
    .await;
    let updated = repo::app_by_id(&state.db, aid)
        .await?
        .ok_or_else(|| ApiError::new(code::RESOURCE_NOT_FOUND))?;
    let (name, slug) = repo::owner_display(&state.db, &updated).await?;
    Ok(Json(to_value(&updated, name, slug)))
}

/// `DELETE /v2/apps/{aid}`
pub async fn delete_app(
    State(state): State<SharedState>,
    principal: Principal,
    Path(aid): Path<i64>,
) -> Result<Json<Value>> {
    authz::require_app_manage(&state.db, &principal, aid).await?;
    repo::delete_app(&state.db, aid).await?;
    let _ = repo::audit(
        &state.db,
        state.ids.next_long(),
        principal.user_id(),
        "app.deleted",
        Some("app"),
        Some(aid),
        None,
        None,
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}

/// `PUT /v2/apps/{aid}/secret` -- rotates and returns the new secret once.
pub async fn rotate_secret(
    State(state): State<SharedState>,
    principal: Principal,
    Path(aid): Path<i64>,
) -> Result<Json<Value>> {
    let (app, access) = authz::require_app_manage(&state.db, &principal, aid).await?;
    if !access.secret {
        return Err(ApiError::access_denied(
            "You cannot rotate this application secret",
        ));
    }
    if app.is_public {
        return Err(ApiError::input_invalid(
            "public clients do not have a secret",
        ));
    }
    let secret = state.ids.client_secret();
    let hash = authn::hash_password(&secret)?;
    repo::update_app_secret(&state.db, aid, &hash).await?;
    if let Some(user) = principal.user_id() {
        let _ = repo::audit(
            &state.db,
            state.ids.next_long(),
            Some(user),
            "app.secret_rotated",
            Some("app"),
            Some(aid),
            None,
            None,
        )
        .await;
    }
    Ok(Json(
        json!({ "client_id": app.client_id, "client_secret": secret }),
    ))
}

/// `GET /v2/apps/{aid}/grants` -- who authorized this application.
pub async fn list_app_grants(
    State(state): State<SharedState>,
    principal: Principal,
    Path(aid): Path<i64>,
) -> Result<Json<Value>> {
    let (app, access) = authz::require_app_manage(&state.db, &principal, aid).await?;
    if !access.grants {
        return Err(ApiError::access_denied(
            "You cannot view the grants of this application",
        ));
    }
    let rows = repo::grants_for_app(&state.db, aid).await?;
    let mut items = Vec::new();
    for row in rows.iter() {
        if let Some(user) = repo::user_by_id(&state.db, row.user_id).await? {
            items.push(json!({
                "user": user.to_ref(),
                "scopes": row.scopes,
                "created_at": row.created_at,
                "last_used_at": row.last_used_at,
            }));
        }
    }
    let _ = app;
    Ok(Json(json!({ "items": items })))
}

/// Helper for the console UI: the member role of the current user in a group.
pub async fn my_role_in_group(
    state: &SharedState,
    principal: &Principal,
    gid: i64,
) -> Result<Option<MemberRole>> {
    let Some(user) = principal.user_id() else {
        return Ok(None);
    };
    repo::group_role(&state.db, gid, user).await
}

/// `GET /v2/apps/by-client-id/{client_id}` -- v1 parity: `GET /v1/clients/{cid}`.
pub async fn app_by_client_id(
    State(state): State<SharedState>,
    principal: Principal,
    Path(client_id): Path<String>,
) -> Result<Json<Value>> {
    let app = repo::app_by_client_id(&state.db, &client_id)
        .await?
        .ok_or_else(|| ApiError::new(code::RESOURCE_NOT_FOUND))?;
    let access = authz::app_access(&state.db, &principal, &app).await?;
    if !access.read {
        return Err(ApiError::new(code::RESOURCE_NOT_FOUND));
    }
    let (name, slug) = repo::owner_display(&state.db, &app).await?;
    Ok(Json(to_value(&app, name, slug)))
}
