//! Phone verification and password reset by SMS (v1 parity).

use axum::{extract::State, Json};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::AppJson;
use crate::authn::{self, Principal};
use crate::error::{code, ApiError, Result};
use crate::repo;
use crate::state::SharedState;

#[derive(Deserialize)]
pub struct PhoneCodeRequest {
    pub phone: String,
    #[serde(default)]
    pub purpose: Option<String>,
}

#[derive(Deserialize)]
pub struct PhoneVerifyRequest {
    pub phone: String,
    pub code: String,
}

#[derive(Deserialize)]
pub struct PhoneResetRequest {
    pub phone: String,
    pub code: String,
    pub password: String,
}

fn random_code() -> String {
    let value = uuid::Uuid::new_v4().as_u128() % 1_000_000;
    format!("{value:06}")
}

fn normalize_phone(phone: &str) -> Result<String> {
    let trimmed: String = phone
        .trim()
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '+')
        .collect();
    let digits = trimmed.chars().filter(|c| c.is_ascii_digit()).count();
    if !(6..=16).contains(&digits) {
        return Err(ApiError::input_invalid("invalid phone number"));
    }
    Ok(trimmed)
}

async fn check_code(state: &SharedState, phone: &str, code: &str, purpose: &str) -> Result<()> {
    let Some(raw) = state.store.get_text(format!("v2:phone:{phone}")).await? else {
        return Err(ApiError::new(code::CODE_INVALID));
    };
    let value: Value = serde_json::from_str(&raw).unwrap_or_default();
    let stored = value.get("code").and_then(|v| v.as_str()).unwrap_or("");
    let stored_purpose = value
        .get("purpose")
        .and_then(|v| v.as_str())
        .unwrap_or("verify");
    if stored.is_empty() || stored != code.trim() || stored_purpose != purpose {
        return Err(ApiError::new(code::CODE_INVALID));
    }
    let _ = state.store.del_key(format!("v2:phone:{phone}")).await;
    Ok(())
}

/// `POST /v2/auth/phone/code` -- send a code to verify a phone number.
pub async fn request_code(
    State(state): State<SharedState>,
    principal: Principal,
    AppJson(req): AppJson<PhoneCodeRequest>,
) -> Result<Json<Value>> {
    let user = principal.require_user()?;
    let phone = normalize_phone(&req.phone)?;
    if let Some(existing) = repo::user_by_phone(&state.db, &phone).await? {
        if existing.id != user.id {
            return Err(ApiError::new(code::PHONE_EXISTS));
        }
    }
    let purpose = req.purpose.unwrap_or_else(|| "verify".to_string());
    let template = if purpose == "reset" {
        state.sms.template_reset().to_string()
    } else {
        state.sms.template_verify().to_string()
    };
    let code = random_code();
    let record = json!({ "code": code, "purpose": purpose });
    state
        .store
        .set_text(
            format!("v2:phone:{}", phone),
            &record.to_string(),
            state.cfg.codes.ttl * 1000,
        )
        .await?;
    if state.sms.enabled() {
        state.sms.send_code(&phone, &template, &code).await?;
    } else if !state.cfg.codes.dev_expose {
        return Err(ApiError::internal("SMS is not configured"));
    }
    let mut value = json!({ "sent": true, "phone": phone });
    if state.cfg.codes.dev_expose {
        value["code"] = json!(code);
    }
    Ok(Json(value))
}

/// `POST /v2/auth/phone/verify` -- confirm a phone number and store it on the profile.
pub async fn verify(
    State(state): State<SharedState>,
    principal: Principal,
    AppJson(req): AppJson<PhoneVerifyRequest>,
) -> Result<Json<Value>> {
    let user = principal.require_user()?;
    let phone = normalize_phone(&req.phone)?;
    check_code(&state, &phone, &req.code, "verify").await?;
    sqlx::query(
        "UPDATE users SET phone = $2, phone_verified = true, updated_at = now() WHERE id = $1",
    )
    .bind(user.id)
    .bind(&phone)
    .execute(&state.db)
    .await?;
    let _ = repo::audit(
        &state.db,
        state.ids.next_long(),
        Some(user.id),
        "user.phone_verified",
        Some("user"),
        Some(user.id),
        None,
        None,
    )
    .await;
    Ok(Json(json!({ "ok": true, "phone": phone })))
}

/// `POST /v2/auth/phone/reset` -- reset the password with an SMS code (v1 template 1097917).
pub async fn reset(
    State(state): State<SharedState>,
    AppJson(req): AppJson<PhoneResetRequest>,
) -> Result<Json<Value>> {
    let phone = normalize_phone(&req.phone)?;
    let user = repo::user_by_phone(&state.db, &phone)
        .await?
        .ok_or_else(|| ApiError::new(code::RESOURCE_NOT_FOUND))?;
    check_code(&state, &phone, &req.code, "reset").await?;
    let settings = crate::settings::Settings::load(&state.db, &state.cfg).await;
    if req.password.chars().count() < settings.password_min_length as usize {
        return Err(ApiError::input_invalid("password too short"));
    }
    let hash = authn::hash_password(&req.password)?;
    sqlx::query("UPDATE users SET password_hash = $2, updated_at = now() WHERE id = $1")
        .bind(user.id)
        .bind(&hash)
        .execute(&state.db)
        .await?;
    // a password reset signs the user out everywhere
    if let Ok(revoked) = repo::revoke_other_sessions(&state.db, user.id, None).await {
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
        "user.password_reset_by_phone",
        Some("user"),
        Some(user.id),
        None,
        None,
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}
