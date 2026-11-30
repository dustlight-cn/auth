//! Platform settings: public read for the console, admin write.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::authn::Principal;
use crate::error::{code, ApiError, Result};
use crate::repo;
use crate::settings::{Settings, WRITABLE_KEYS};
use crate::state::SharedState;

#[derive(Debug, Deserialize)]
pub struct PatchSettingsRequest {
    pub site_name: Option<String>,
    pub allow_registration: Option<bool>,
    pub captcha_enabled: Option<bool>,
    /// `builtin` or `recaptcha`.
    pub captcha_mode: Option<String>,
    pub recaptcha_site_key: Option<String>,
    /// Empty string clears the stored secret and falls back to the deployment value.
    pub recaptcha_secret: Option<String>,
    /// `log` or `smtp`.
    pub mail_mode: Option<String>,
    pub mail_from: Option<String>,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<i64>,
    /// `tls`, `starttls` or `none`.
    pub smtp_security: Option<String>,
    pub smtp_username: Option<String>,
    /// Empty string clears the stored password.
    pub smtp_password: Option<String>,
    pub password_min_length: Option<i64>,
}

const MAX_ICON: usize = 512 * 1024;

/// `GET /v2/site/icon` -- the uploaded site icon (public, used as favicon and logo).
pub async fn get_site_icon(State(state): State<SharedState>) -> Result<Response> {
    let settings = state.settings.read().await.clone();
    let Some(key) = settings.site_icon else {
        return Err(ApiError::new(code::RESOURCE_NOT_FOUND));
    };
    if let Some(url) = crate::storage::redirect_url(&state.cfg.storage, &key, 600)? {
        return Ok((
            StatusCode::TEMPORARY_REDIRECT,
            [
                (
                    header::LOCATION,
                    HeaderValue::from_str(&url)
                        .map_err(|_| ApiError::internal("invalid storage url"))?,
                ),
                (header::CACHE_CONTROL, HeaderValue::from_static("no-cache")),
            ],
        )
            .into_response());
    }
    let bytes = crate::storage::load(&state.cfg.storage, &key).await?;
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, crate::storage::mime_for_key(&key)),
            (header::CACHE_CONTROL, "no-cache, max-age=0"),
        ],
        bytes,
    )
        .into_response())
}

/// `PUT /v2/admin/site-icon` -- raw PNG/JPEG/WebP body (max 512 KiB).
pub async fn put_site_icon(
    State(state): State<SharedState>,
    principal: Principal,
    body: Bytes,
) -> Result<Json<Value>> {
    principal.require_platform_admin()?;
    if body.is_empty() || body.len() > MAX_ICON {
        return Err(ApiError::input_invalid("icon must be 1 byte .. 512 KiB"));
    }
    let (_, ext) = crate::storage::detect_image(&body)
        .ok_or_else(|| ApiError::input_invalid("only PNG, JPEG or WebP images are accepted"))?;
    let key = crate::storage::save(&state.cfg.storage, "branding", 0, ext, &body).await?;
    Settings::store(&state.db, "site_icon", &json!(key), principal.user_id()).await?;
    let updated = Settings::load(&state.db, &state.cfg).await;
    *state.settings.write().await = updated;
    Ok(Json(json!({ "site_icon": "/v2/site/icon" })))
}

/// `DELETE /v2/admin/site-icon`
pub async fn delete_site_icon(
    State(state): State<SharedState>,
    principal: Principal,
) -> Result<Json<Value>> {
    principal.require_platform_admin()?;
    let current = state.settings.read().await.clone();
    if let Some(key) = current.site_icon {
        crate::storage::remove(&state.cfg.storage, &key).await;
    }
    sqlx::query("DELETE FROM settings WHERE key = 'site_icon'")
        .execute(&state.db)
        .await?;
    *state.settings.write().await = Settings::load(&state.db, &state.cfg).await;
    Ok(Json(json!({ "ok": true })))
}

/// `POST /v2/admin/mail/test` -- send a test message with the current settings.
#[derive(Debug, Deserialize)]
pub struct TestMailRequest {
    pub to: String,
}

pub async fn test_mail(
    State(state): State<SharedState>,
    principal: Principal,
    axum::Json(req): axum::Json<TestMailRequest>,
) -> Result<Json<Value>> {
    principal.require_platform_admin()?;
    let to = req.to.trim();
    if !to.contains('@') || to.chars().count() > 200 {
        return Err(ApiError::input_invalid("to must be an email address"));
    }
    let subject = "邮件发信测试";
    let body = "如果你收到了这封邮件，说明 SMTP 已配置正确。";
    crate::mail::send_for(&state, to, subject, body).await?;
    Ok(Json(json!({ "sent": true })))
}

/// `GET /v2/admin/settings`
pub async fn get_settings(
    State(state): State<SharedState>,
    principal: Principal,
) -> Result<Json<Settings>> {
    principal.require_platform_admin()?;
    Ok(Json(state.settings.read().await.clone()))
}

/// `PATCH /v2/admin/settings`
pub async fn patch_settings(
    State(state): State<SharedState>,
    principal: Principal,
    axum::Json(req): axum::Json<PatchSettingsRequest>,
) -> Result<Json<Settings>> {
    principal.require_platform_admin()?;
    let mut writes: Vec<(&str, Value)> = Vec::new();

    if let Some(name) = req.site_name.as_deref() {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 64 {
            return Err(ApiError::input_invalid(
                "site_name must be 1..64 characters",
            ));
        }
        writes.push(("site_name", json!(name)));
    }
    if let Some(allow) = req.allow_registration {
        writes.push(("allow_registration", json!(allow)));
    }
    if let Some(enabled) = req.captcha_enabled {
        writes.push(("captcha_enabled", json!(enabled)));
    }
    if let Some(mode) = req.captcha_mode.as_deref() {
        let mode = mode.trim();
        if mode != "builtin" && mode != "recaptcha" {
            return Err(ApiError::input_invalid(
                "captcha_mode must be builtin or recaptcha",
            ));
        }
        writes.push(("captcha_mode", json!(mode)));
    }
    if let Some(key) = req.recaptcha_site_key.as_deref() {
        let key = key.trim();
        if key.chars().count() > 200 {
            return Err(ApiError::input_invalid("recaptcha_site_key is too long"));
        }
        writes.push(("recaptcha_site_key", json!(key)));
    }
    if let Some(secret) = req.recaptcha_secret.as_deref() {
        let secret = secret.trim();
        if secret.chars().count() > 200 {
            return Err(ApiError::input_invalid("recaptcha_secret is too long"));
        }
        writes.push(("recaptcha_secret", json!(secret)));
    }
    if let Some(mode) = req.mail_mode.as_deref() {
        let mode = mode.trim();
        if mode != "log" && mode != "smtp" {
            return Err(ApiError::input_invalid("mail_mode must be log or smtp"));
        }
        writes.push(("mail_mode", json!(mode)));
    }
    if let Some(from) = req.mail_from.as_deref() {
        let from = from.trim();
        if !from.is_empty() && (from.chars().count() > 200 || !from.contains('@')) {
            return Err(ApiError::input_invalid("mail_from must be an email address"));
        }
        writes.push(("mail_from", json!(from)));
    }
    if let Some(host) = req.smtp_host.as_deref() {
        let host = host.trim();
        if host.chars().count() > 200 {
            return Err(ApiError::input_invalid("smtp_host is too long"));
        }
        writes.push(("smtp_host", json!(host)));
    }
    if let Some(port) = req.smtp_port {
        if !(1..=65535).contains(&port) {
            return Err(ApiError::input_invalid("smtp_port must be 1..65535"));
        }
        writes.push(("smtp_port", json!(port)));
    }
    if let Some(security) = req.smtp_security.as_deref() {
        let security = security.trim();
        if !["tls", "starttls", "none"].contains(&security) {
            return Err(ApiError::input_invalid(
                "smtp_security must be tls, starttls or none",
            ));
        }
        writes.push(("smtp_security", json!(security)));
    }
    if let Some(user) = req.smtp_username.as_deref() {
        let user = user.trim();
        if user.chars().count() > 200 {
            return Err(ApiError::input_invalid("smtp_username is too long"));
        }
        writes.push(("smtp_username", json!(user)));
    }
    if let Some(password) = req.smtp_password.as_deref() {
        let password = password.trim();
        if password.chars().count() > 200 {
            return Err(ApiError::input_invalid("smtp_password is too long"));
        }
        writes.push(("smtp_password", json!(password)));
    }
    if let Some(min) = req.password_min_length {
        if !(6..=72).contains(&min) {
            return Err(ApiError::input_invalid(
                "password_min_length must be between 6 and 72",
            ));
        }
        writes.push(("password_min_length", json!(min)));
    }
    if writes.is_empty() {
        return Err(ApiError::input_invalid("no setting provided"));
    }
    for (key, value) in &writes {
        debug_assert!(WRITABLE_KEYS.contains(key));
        Settings::store(&state.db, key, value, principal.user_id()).await?;
    }
    let updated = Settings::load(&state.db, &state.cfg).await;
    // switching to reCAPTCHA without a usable key pair would lock everyone out of the forms
    if updated.effective_captcha_mode(&state.cfg) == "recaptcha"
        && (updated.effective_recaptcha_site_key(&state.cfg).trim().is_empty()
            || updated.effective_recaptcha_secret(&state.cfg).trim().is_empty())
    {
        return Err(ApiError::input_invalid(
            "reCAPTCHA needs both a site key and a secret before it can be enabled",
        ));
    }
    let effective_mail = updated.effective_mail(&state.cfg);
    if effective_mail.mode == "smtp"
        && (effective_mail.from.trim().is_empty() || effective_mail.smtp_host.trim().is_empty())
    {
        return Err(ApiError::input_invalid(
            "SMTP needs a from address and a host before it can be enabled",
        ));
    }
    *state.settings.write().await = updated.clone();
    if let Some(actor) = principal.user_id() {
        let _ = repo::audit(
            &state.db,
            state.ids.next_long(),
            Some(actor),
            "settings.updated",
            Some("settings"),
            None,
            None,
            Some(serde_json::to_value(
                writes
                    .iter()
                    .map(|(k, v)| (*k, v.clone()))
                    .collect::<std::collections::BTreeMap<_, _>>(),
            )?),
        )
        .await;
    }
    let _ = code::NO_ERRORS;
    Ok(Json(updated))
}
