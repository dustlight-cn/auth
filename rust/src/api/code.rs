//! Verification-code endpoints (`CodeController`).

use axum::extract::State;

use crate::api::extract::Ctx;
use crate::error::{Result, code};
use crate::security::{Auth, MaybeAuth};
use crate::services::captcha::CodeScene;
use crate::state::SharedState;

async fn dispatch(
    state: &SharedState,
    ctx: &Ctx,
    scene: CodeScene,
    target: &str,
    uid: Option<i64>,
) -> Result<()> {
    let recaptcha = ctx
        .params
        .optional("g-recaptcha-response")
        .unwrap_or_default();
    state
        .captcha
        .verify_recaptcha(&recaptcha, ctx.remote_ip().as_deref())
        .await?;
    if scene == CodeScene::ResetPassword {
        let exists = if target.contains('@') {
            crate::repo::users::exists_email(&state.db, target).await?
        } else {
            crate::repo::users::exists_phone(&state.db, target).await?
        };
        if !exists {
            return Err(ApiError::new(if target.contains('@') {
                code::EMAIL_NOT_FOUND
            } else {
                code::PHONE_NOT_FOUND
            }));
        }
    }
    state.captcha.send_code(scene, target, uid).await?;
    Ok(())
}

use crate::error::ApiError;

pub async fn registration_email(State(state): State<SharedState>, ctx: Ctx) -> Result<()> {
    let email = ctx.params.required("email")?;
    dispatch(&state, &ctx, CodeScene::Register, &email, None).await
}

pub async fn registration_phone(State(state): State<SharedState>, ctx: Ctx) -> Result<()> {
    let phone = ctx.params.required("phone")?;
    dispatch(&state, &ctx, CodeScene::Register, &phone, None).await
}

pub async fn change_email(
    State(state): State<SharedState>,
    auth: Auth,
    ctx: Ctx,
) -> Result<()> {
    let email = ctx.params.required("email")?;
    let uid = auth
        .uid()
        .ok_or_else(|| ApiError::unauthenticated("Principal is not User"))?;
    dispatch(&state, &ctx, CodeScene::ChangeEmail, &email, Some(uid)).await
}

pub async fn change_phone(
    State(state): State<SharedState>,
    auth: Auth,
    ctx: Ctx,
) -> Result<()> {
    let phone = ctx.params.required("phone")?;
    let uid = auth
        .uid()
        .ok_or_else(|| ApiError::unauthenticated("Principal is not User"))?;
    dispatch(&state, &ctx, CodeScene::ChangePhone, &phone, Some(uid)).await
}

pub async fn reset_password_email(State(state): State<SharedState>, ctx: Ctx) -> Result<()> {
    let email = ctx.params.required("email")?;
    let _ = MaybeAuth(None);
    dispatch(&state, &ctx, CodeScene::ResetPassword, &email, None).await
}

pub async fn reset_password_phone(State(state): State<SharedState>, ctx: Ctx) -> Result<()> {
    let phone = ctx.params.required("phone")?;
    dispatch(&state, &ctx, CodeScene::ResetPassword, &phone, None).await
}