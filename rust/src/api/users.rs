//! User endpoints: registration, profile, password/email/phone changes, avatars and search.

use axum::Json;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use chrono::Utc;

use crate::api::extract::{Ctx, avatar_url, with_user_avatar};
use crate::error::{ApiError, Result, code};
use crate::models::{PublicUser, QueryResults, User, UserRole};
use crate::security::Auth;
use crate::services::captcha::CodeScene;
use crate::state::SharedState;

fn check_pattern(pattern: &str, value: &str, error_code: i32) -> Result<()> {
    let re = regex::Regex::new(pattern)
        .map_err(|e| ApiError::internal(format!("invalid pattern: {e}")))?;
    if re.is_match(value) {
        Ok(())
    } else {
        Err(ApiError::new(error_code))
    }
}

fn validate_username(state: &SharedState, value: &str) -> Result<()> {
    check_pattern(&state.cfg.auth.patterns.username, value, code::USERNAME_INVALID)
}

fn validate_password(state: &SharedState, value: &str) -> Result<()> {
    check_pattern(&state.cfg.auth.patterns.password, value, code::PASSWORD_INVALID)
}

fn validate_email(state: &SharedState, value: &str) -> Result<()> {
    check_pattern(&state.cfg.auth.patterns.email, value, code::EMAIL_INVALID)
}

fn validate_phone(state: &SharedState, value: &str) -> Result<()> {
    check_pattern(&state.cfg.auth.patterns.phone, value, code::PHONE_INVALID)
}

fn hash_password(password: &str) -> Result<String> {
    bcrypt::hash(password, 10).map_err(|e| ApiError::internal(format!("cannot hash password: {e}")))
}

/// Create a user, mirroring `DefaultUserService#createUser`.
pub async fn create_user_record(
    state: &SharedState,
    username: &str,
    password: &str,
    phone: Option<&str>,
    email: Option<&str>,
    nickname: &str,
) -> Result<User> {
    validate_username(state, username)?;
    validate_password(state, password)?;
    if let Some(email) = email.filter(|v| !v.trim().is_empty()) {
        validate_email(state, email)?;
    }
    if let Some(phone) = phone.filter(|v| !v.trim().is_empty()) {
        validate_phone(state, phone)?;
    }
    let email = email.filter(|v| !v.trim().is_empty());
    let phone = phone.filter(|v| !v.trim().is_empty());
    if email.is_none() && phone.is_none() {
        return Err(ApiError::input_invalid("Phone and email is empty"));
    }
    let uid = state.ids.next_long();
    let hashed = hash_password(password)?;
    let inserted = crate::repo::users::insert(
        &state.db,
        uid,
        username,
        &hashed,
        phone,
        email,
        nickname,
        0,
        None,
        None,
        None,
        true,
    )
    .await?;
    if !inserted {
        return Err(ApiError::new(code::CREATE_USER_FAIL));
    }
    crate::repo::users::add_roles(
        &state.db,
        uid,
        "default",
        &[(None, Some("User".to_string()), None)],
    )
    .await?;
    crate::repo::users::load_by_username(&state.db, username)
        .await?
        .ok_or_else(|| ApiError::new(code::CREATE_USER_FAIL))
}

/// `GET /v1/user`
pub async fn current_user(
    State(state): State<SharedState>,
    auth: Auth,
    ctx: Ctx,
) -> Result<Json<User>> {
    auth.require_scope("read:user")?;
    // Legacy `UserController#getTokenUser`: a client-only token gets UNAUTHORIZED (401).
    let uid = auth.uid().ok_or_else(|| {
        ApiError::details(code::UNAUTHORIZED, "Principal is not User")
    })?;
    let client_id = auth.client_id().to_string();
    let user = crate::repo::users::load_by_uid_with_client(&state.db, uid, &client_id)
        .await?
        .ok_or_else(|| ApiError::new(code::USER_NOT_FOUND))?;
    Ok(Json(with_user_avatar(&ctx.base_url(&state), user)))
}

/// `POST /v1/user` -- registration with an email or phone verification code.
pub async fn register(State(state): State<SharedState>, ctx: Ctx) -> Result<Json<User>> {
    let username = ctx.params.required("username")?;
    let password = ctx.params.required("password")?;
    let verification = ctx.params.required("code")?;
    let target = state
        .captcha
        .verify_code(CodeScene::Register, &verification, None)
        .await?;
    let (email, phone) = if target.contains('@') {
        (Some(target.as_str()), None)
    } else {
        (None, Some(target.as_str()))
    };
    let user = create_user_record(&state, &username, &password, phone, email, &username).await?;
    Ok(Json(with_user_avatar(&ctx.base_url(&state), user)))
}

/// `PUT /v1/user/password`
pub async fn change_own_password(
    State(state): State<SharedState>,
    auth: Auth,
    ctx: Ctx,
) -> Result<()> {
    auth.require_client_role("WRITE_USER_PASSWORD")?;
    let old = ctx.params.required("oldPassword")?;
    let new = ctx.params.required("newPassword")?;
    if old == new {
        return Err(ApiError::details(
            code::UPDATE_PASSWORD_FAIL_ORIGINAL_PASSWORD,
            "The new password must not be the same as the original password.",
        ));
    }
    let uid = auth
        .uid()
        .ok_or_else(|| ApiError::unauthenticated("Principal is not User"))?;
    let row = crate::repo::users::row_by_uid(&state.db, uid)
        .await?
        .ok_or_else(|| ApiError::new(code::USER_NOT_FOUND))?;
    if row.email.as_deref().unwrap_or("").is_empty() && row.phone.as_deref().unwrap_or("").is_empty()
    {
        return Err(ApiError::details(
            code::UPDATE_PASSWORD_FAIL_EMAIL_OR_PHONE_NOT_EXIST,
            "Can't change password without binding email address or phone.",
        ));
    }
    if !bcrypt::verify(&old, &row.password).unwrap_or(false) {
        return Err(ApiError::new(code::PASSWORD_INVALID));
    }
    let hashed = hash_password(&new)?;
    crate::repo::users::update_password(&state.db, uid, &hashed).await?;
    Ok(())
}

/// `PUT /v1/password` -- reset a password with an email/phone verification code.
pub async fn reset_password(State(state): State<SharedState>, ctx: Ctx) -> Result<()> {
    let password = ctx.params.required("password")?;
    let verification = ctx.params.required("code")?;
    validate_password(&state, &password)?;
    let target = state
        .captcha
        .verify_code(CodeScene::ResetPassword, &verification, None)
        .await?;
    let hashed = hash_password(&password)?;
    // The legacy service reported an error when no account matched the address
    // (`DefaultUserService#updatePasswordByEmail` -> UPDATE_USER_FAIL).
    let updated = if target.contains('@') {
        crate::repo::users::update_password_by_email(&state.db, &target, &hashed).await?
    } else {
        crate::repo::users::update_password_by_phone(&state.db, &target, &hashed).await?
    };
    if !updated {
        return Err(ApiError::details(
            code::UPDATE_USER_FAIL,
            "fail to update password by email or phone",
        ));
    }
    Ok(())
}

/// `PUT /v1/user/email`
pub async fn change_own_email(State(state): State<SharedState>, auth: Auth, ctx: Ctx) -> Result<()> {
    auth.require_client_role("WRITE_USER_EMAIL")?;
    let password = ctx.params.required("password")?;
    let verification = ctx.params.required("code")?;
    let uid = auth
        .uid()
        .ok_or_else(|| ApiError::unauthenticated("Principal is not User"))?;
    let target = state
        .captcha
        .verify_code(CodeScene::ChangeEmail, &verification, Some(uid))
        .await?;
    let row = crate::repo::users::row_by_uid(&state.db, uid)
        .await?
        .ok_or_else(|| ApiError::new(code::USER_NOT_FOUND))?;
    if !bcrypt::verify(&password, &row.password).unwrap_or(false) {
        return Err(ApiError::new(code::PASSWORD_INVALID));
    }
    if !crate::repo::users::update_email(&state.db, uid, &target).await? {
        return Err(ApiError::details(code::UPDATE_USER_FAIL, "fail to update email"));
    }
    Ok(())
}

/// `PUT /v1/user/phone`
pub async fn change_own_phone(State(state): State<SharedState>, auth: Auth, ctx: Ctx) -> Result<()> {
    auth.require_client_role("WRITE_USER_PHONE")?;
    let password = ctx.params.required("password")?;
    let verification = ctx.params.required("code")?;
    let uid = auth
        .uid()
        .ok_or_else(|| ApiError::unauthenticated("Principal is not User"))?;
    let target = state
        .captcha
        .verify_code(CodeScene::ChangePhone, &verification, Some(uid))
        .await?;
    let row = crate::repo::users::row_by_uid(&state.db, uid)
        .await?
        .ok_or_else(|| ApiError::new(code::USER_NOT_FOUND))?;
    if !bcrypt::verify(&password, &row.password).unwrap_or(false) {
        return Err(ApiError::new(code::PASSWORD_INVALID));
    }
    if !crate::repo::users::update_phone(&state.db, uid, &target).await? {
        return Err(ApiError::details(code::UPDATE_USER_FAIL, "fail to update phone"));
    }
    Ok(())
}

/// `GET /v1/username/{username}`
pub async fn username_exists(
    State(state): State<SharedState>,
    Path(username): Path<String>,
) -> Result<Json<bool>> {
    validate_username(&state, &username)?;
    Ok(Json(
        crate::repo::users::exists_username(&state.db, &username).await?,
    ))
}

/// `GET /v1/email/{email}`
pub async fn email_exists(
    State(state): State<SharedState>,
    Path(email): Path<String>,
) -> Result<Json<bool>> {
    validate_email(&state, &email)?;
    Ok(Json(crate::repo::users::exists_email(&state.db, &email).await?))
}

/// `GET /v1/phone/{phone}`
pub async fn phone_exists(
    State(state): State<SharedState>,
    Path(phone): Path<String>,
) -> Result<Json<bool>> {
    validate_phone(&state, &phone)?;
    Ok(Json(crate::repo::users::exists_phone(&state.db, &phone).await?))
}

/// `GET /v1/users/{uid}`
pub async fn get_user(
    State(state): State<SharedState>,
    auth: Auth,
    Path(uid): Path<i64>,
    ctx: Ctx,
) -> Result<Json<serde_json::Value>> {
    let base = ctx.base_url(&state);
    if auth.has_read_user() {
        let user = crate::repo::users::load_by_uid(&state.db, uid)
            .await?
            .ok_or_else(|| ApiError::new(code::USER_NOT_FOUND))?;
        return Ok(Json(serde_json::to_value(with_user_avatar(&base, user))?));
    }
    let public = crate::repo::users::load_public(&state.db, uid)
        .await?
        .ok_or_else(|| ApiError::new(code::USER_NOT_FOUND))?;
    Ok(Json(serde_json::to_value(with_public_avatar(
        &base, public,
    ))?))
}

fn with_public_avatar(base: &str, mut user: PublicUser) -> PublicUser {
    if let Some(uid) = user.uid {
        user.avatar = Some(avatar_url(base, uid));
    }
    user
}

/// `POST /v1/users`
pub async fn create_user(
    State(state): State<SharedState>,
    auth: Auth,
    ctx: Ctx,
) -> Result<Json<User>> {
    auth.require_authority("CREATE_USER")?;
    let username = ctx.params.required("username")?;
    let password = ctx.params.required("password")?;
    let email = ctx.params.optional("email");
    let phone = ctx.params.optional("phone");
    let user = create_user_record(
        &state,
        &username,
        &password,
        phone.as_deref(),
        email.as_deref(),
        &username,
    )
    .await?;
    Ok(Json(with_user_avatar(&ctx.base_url(&state), user)))
}

/// `DELETE /v1/users/{uid}`
pub async fn delete_user(
    State(state): State<SharedState>,
    auth: Auth,
    Path(uid): Path<i64>,
) -> Result<()> {
    auth.require_authority("DELETE_USER")?;
    let user = crate::repo::users::load_by_uid(&state.db, uid)
        .await?
        .ok_or_else(|| ApiError::new(code::USER_NOT_FOUND))?;
    crate::repo::users::delete_many(&state.db, &[uid]).await?;
    let _ = state.storage.remove(&format!("users/{uid}/avatar")).await;
    let _ = state.store.delete_user_tokens(user.username_str()).await;
    Ok(())
}

/// `GET /v1/users`
pub async fn list_users(
    State(state): State<SharedState>,
    auth: Auth,
    ctx: Ctx,
) -> Result<Json<serde_json::Value>> {
    let base = ctx.base_url(&state);
    let ids = ctx.params.optional_ids("uid")?;
    let keywords = ctx.params.optional("q");
    let offset = ctx.params.optional_i32("offset")?;
    let limit = Some(ctx.params.optional_i32("limit")?.unwrap_or(10));
    let order = ctx.params.list("order");

    if let Some(ids) = ids {
        if auth.has_read_user() {
            let users = crate::repo::users::load_many(&state.db, &ids).await?;
            let users: Vec<User> = users
                .into_iter()
                .map(|u| with_user_avatar(&base, u))
                .collect();
            let count = users.len() as i32;
            return Ok(Json(serde_json::to_value(QueryResults::new(users, count))?));
        }
        let users = crate::repo::users::load_public_many(&state.db, &ids).await?;
        let users: Vec<PublicUser> = users
            .into_iter()
            .map(|u| with_public_avatar(&base, u))
            .collect();
        let count = users.len() as i32;
        return Ok(Json(serde_json::to_value(QueryResults::new(users, count))?));
    }

    match (auth.has_read_user(), keywords) {
        (true, Some(keywords)) => {
            let result = crate::repo::users::search(&state.db, &keywords, &order, offset, limit)
                .await?;
            let data: Vec<User> = result
                .data
                .into_iter()
                .map(|u| with_user_avatar(&base, u))
                .collect();
            return Ok(Json(serde_json::to_value(QueryResults::new(data, result.count))?));
        }
        (true, None) => {
            let result = crate::repo::users::list(&state.db, &order, offset, limit).await?;
            let data: Vec<User> = result
                .data
                .into_iter()
                .map(|u| with_user_avatar(&base, u))
                .collect();
            return Ok(Json(serde_json::to_value(QueryResults::new(data, result.count))?));
        }
        (false, Some(keywords)) => {
            let result =
                crate::repo::users::search_public(&state.db, &keywords, &order, offset, limit)
                    .await?;
            let data: Vec<PublicUser> = result
                .data
                .into_iter()
                .map(|u| with_public_avatar(&base, u))
                .collect();
            return Ok(Json(serde_json::to_value(QueryResults::new(data, result.count))?));
        }
        (false, None) => {
            let result = crate::repo::users::list(&state.db, &order, offset, limit).await?;
            let data: Vec<PublicUser> = result
                .data
                .into_iter()
                .map(|u| with_public_avatar(&base, PublicUser::from(&u)))
                .collect();
            Ok(Json(serde_json::to_value(QueryResults::new(data, result.count))?))
        }
    }
}

/// `PUT /v1/users/{uid}/password`
pub async fn update_user_password(
    State(state): State<SharedState>,
    auth: Auth,
    Path(uid): Path<i64>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("WRITE_USER_PASSWORD")?;
    let password = ctx.params.required("password")?;
    validate_password(&state, &password)?;
    let hashed = hash_password(&password)?;
    if !crate::repo::users::update_password(&state.db, uid, &hashed).await? {
        return Err(ApiError::details(
            code::UPDATE_USER_FAIL,
            "fail to update password",
        ));
    }
    Ok(())
}

/// `PUT /v1/users/{uid}/unlock-at`
pub async fn update_user_unlock_at(
    State(state): State<SharedState>,
    auth: Auth,
    Path(uid): Path<i64>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("LOCK_USER")?;
    let value = ctx.params.datetime("unlockAt")?;
    if !crate::repo::users::update_unlocked_at(&state.db, &[uid], value).await? {
        return Err(ApiError::details(
            code::UPDATE_USER_FAIL,
            "fail to update unlocked date",
        ));
    }
    Ok(())
}

/// `PUT /v1/users/{uid}/expired-at`
pub async fn update_user_expired_at(
    State(state): State<SharedState>,
    auth: Auth,
    Path(uid): Path<i64>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("LOCK_USER")?;
    let value = ctx.params.datetime("expiredAt")?;
    if !crate::repo::users::update_account_expired_at(&state.db, &[uid], value).await? {
        return Err(ApiError::details(
            code::UPDATE_USER_FAIL,
            "fail to update account expired date",
        ));
    }
    Ok(())
}

/// `PUT /v1/users/{uid}/ban`
pub async fn update_user_enabled(
    State(state): State<SharedState>,
    auth: Auth,
    Path(uid): Path<i64>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("LOCK_USER")?;
    let enabled = ctx.params.boolean("enabled")?;
    if !crate::repo::users::update_enabled(&state.db, &[uid], enabled).await? {
        return Err(ApiError::details(code::UPDATE_USER_FAIL, "fail to update enabled"));
    }
    if !enabled {
        if let Some(user) = crate::repo::users::load_by_uid(&state.db, uid).await? {
            state
                .store
                .delete_user_tokens(user.username_str())
                .await
                .map_err(|_| ApiError::new(code::DELETE_USER_TOKEN_FAIL))?;
        }
    }
    Ok(())
}

/// `PUT /v1/users/{uid}/email`
pub async fn update_user_email(
    State(state): State<SharedState>,
    auth: Auth,
    Path(uid): Path<i64>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("WRITE_USER_EMAIL")?;
    let verification = ctx.params.required("code")?;
    let target = state
        .captcha
        .verify_code(CodeScene::ChangeEmail, &verification, Some(uid))
        .await?;
    if !crate::repo::users::update_email(&state.db, uid, &target).await? {
        return Err(ApiError::details(code::UPDATE_USER_FAIL, "fail to update email"));
    }
    Ok(())
}

/// `PUT /v1/users/{uid}/phone`
pub async fn update_user_phone(
    State(state): State<SharedState>,
    auth: Auth,
    Path(uid): Path<i64>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_authority("WRITE_USER_PHONE")?;
    let verification = ctx.params.required("code")?;
    let target = state
        .captcha
        .verify_code(CodeScene::ChangePhone, &verification, Some(uid))
        .await?;
    if !crate::repo::users::update_phone(&state.db, uid, &target).await? {
        return Err(ApiError::details(code::UPDATE_USER_FAIL, "fail to update phone"));
    }
    Ok(())
}

/// `PUT /v1/users/{uid}/gender`
pub async fn update_user_gender(
    State(state): State<SharedState>,
    auth: Auth,
    Path(uid): Path<i64>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_self_or_authority(uid, "WRITE_USER")?;
    let gender = ctx.params.i32("gender")?;
    if !crate::repo::users::update_gender(&state.db, uid, gender).await? {
        return Err(ApiError::details(code::UPDATE_USER_FAIL, "fail to update gender"));
    }
    Ok(())
}

/// `PUT /v1/users/{uid}/nickname`
pub async fn update_user_nickname(
    State(state): State<SharedState>,
    auth: Auth,
    Path(uid): Path<i64>,
    ctx: Ctx,
) -> Result<()> {
    auth.require_self_or_authority(uid, "WRITE_USER")?;
    let nickname = ctx.params.required("nickname")?;
    if nickname.trim().is_empty() {
        return Err(ApiError::details(
            code::UPDATE_USER_FAIL,
            "fail to update nickname",
        ));
    }
    if !crate::repo::users::update_nickname(&state.db, uid, &nickname).await? {
        return Err(ApiError::details(
            code::UPDATE_USER_FAIL,
            "fail to update nickname",
        ));
    }
    Ok(())
}

/// `PUT /v1/users/{uid}/avatar`
pub async fn update_user_avatar(
    State(state): State<SharedState>,
    auth: Auth,
    Path(uid): Path<i64>,
    ctx: Ctx,
) -> Result<Response> {
    auth.require_self_or_authority(uid, "WRITE_USER")?;
    let key = format!("users/{uid}/avatar");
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

/// `GET /v1/users/{uid}/avatar`
pub async fn get_user_avatar(
    State(state): State<SharedState>,
    Path(uid): Path<i64>,
) -> Result<Response> {
    let key = format!("users/{uid}/avatar");
    if state.storage.is_restful() {
        let url = state.storage.presigned_url(&key, "GET", None)?;
        return Ok(Response::builder()
            .status(StatusCode::FOUND)
            .header(header::LOCATION, url)
            .body(Body::empty())
            .unwrap());
    }
    if !state.storage.exists(&key).await {
        return Err(ApiError::details(
            code::RESOURCE_NOT_FOUND,
            "avatar not found",
        ));
    }
    let bytes = state.storage.get(&key).await?;
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "image/*")
        .body(Body::from(bytes))
        .unwrap())
}

/// Small helper: does the token carry the READ_USER authority?
impl Auth {
    pub fn has_read_user(&self) -> bool {
        self.client_has("READ_USER") && (self.is_client_only() || self.user_has("READ_USER"))
    }
}

/// Utility used by the client module for role synchronisation.
pub fn default_user_role() -> Vec<UserRole> {
    vec![UserRole::new(0, "User")]
}

/// Current server timestamp, re-exported for convenience in handlers/tests.
pub fn now() -> chrono::DateTime<Utc> {
    Utc::now()
}