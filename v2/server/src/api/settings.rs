//! Platform settings: public read for the console, admin write.

use axum::extract::State;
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
    pub password_min_length: Option<i64>,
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
                &writes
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
