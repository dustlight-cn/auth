//! Built-in SVG captcha: no external service, works offline.
//!
//! `GET /v2/auth/captcha` returns an SVG and stores the answer in Redis for `captcha.ttl`
//! seconds. When `captcha.enabled` is true, login and registration must send `captcha_id` and
//! `captcha_code`; the answer is single use.

use axum::extract::State;
use axum::Json;
use rand::Rng;
use serde_json::{json, Value};

use crate::error::{code, ApiError, Result};
use crate::state::SharedState;

const ALPHABET: &[u8] = b"23456789abcdefghjkmnpqrstuvwxyzABCDEFGHJKMNPQRSTUVWXYZ";

fn random_code(length: usize) -> String {
    let mut rng = rand::thread_rng();
    (0..length)
        .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char)
        .collect()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Render the code as an SVG image with noise lines and dots.
fn render_svg(code: &str) -> String {
    let mut rng = rand::thread_rng();
    let width = 160;
    let height = 56;
    let mut svg = String::new();
    svg.push_str(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><rect width="{width}" height="{height}" fill="#f5f7fa"/>"##
    ));
    for _ in 0..4 {
        svg.push_str(&format!(
            r##"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{}" stroke-width="1.2" opacity="0.45"/>"##,
            rng.gen_range(0..width),
            rng.gen_range(0..height),
            rng.gen_range(0..width),
            rng.gen_range(0..height),
            ["#90a4ae", "#b0bec5", "#80cbc4"][rng.gen_range(0..3)]
        ));
    }
    for (index, ch) in code.chars().enumerate() {
        let x = 14 + index as i32 * 34 + rng.gen_range(-2..3);
        let y = 38 + rng.gen_range(-3..3);
        let rotate = rng.gen_range(-12..12);
        svg.push_str(&format!(
            r##"<text x="{x}" y="{y}" font-family="monospace" font-size="30" font-weight="700" fill="{}" transform="rotate({rotate} {x} {y})">{}</text>"##,
            ["#1976d2", "#37474f", "#00796b"][index % 3],
            escape(&ch.to_string())
        ));
    }
    for _ in 0..18 {
        svg.push_str(&format!(
            r##"<circle cx="{}" cy="{}" r="1.1" fill="#90a4ae" opacity="0.5"/>"##,
            rng.gen_range(0..width),
            rng.gen_range(0..height)
        ));
    }
    svg.push_str("</svg>");
    svg
}

/// Which captcha is in use: `off`, `builtin` or `recaptcha`. A stored setting wins over the
/// deployment default so an administrator can switch without a restart.
fn mode(state: &SharedState, settings: &crate::settings::Settings) -> &'static str {
    if !(state.cfg.captcha.enabled || settings.captcha_enabled) {
        return "off";
    }
    match settings.effective_captcha_mode(&state.cfg) {
        "recaptcha" => "recaptcha",
        _ => "builtin",
    }
}

/// Ask Google whether the token from the widget is valid.
async fn verify_recaptcha(
    state: &SharedState,
    settings: &crate::settings::Settings,
    token: &str,
) -> Result<()> {
    let secret = settings.effective_recaptcha_secret(&state.cfg).trim();
    if secret.is_empty() {
        tracing::warn!("captcha mode is recaptcha but no reCAPTCHA secret is configured");
        return Err(ApiError::new(code::CAPTCHA_INVALID));
    }
    let http = reqwest::Client::new();
    let response = http
        .post("https://www.google.com/recaptcha/api/siteverify")
        .form(&[("secret", secret), ("response", token)])
        .send()
        .await
        .map_err(|error| ApiError::internal(format!("recaptcha request failed: {error}")))?;
    let body = response
        .text()
        .await
        .map_err(|error| ApiError::internal(format!("recaptcha response unreadable: {error}")))?;
    let payload: serde_json::Value = serde_json::from_str(&body)
        .map_err(|error| ApiError::internal(format!("recaptcha response invalid: {error}")))?;
    if payload.get("success").and_then(|v| v.as_bool()) == Some(true) {
        Ok(())
    } else {
        Err(ApiError::new(code::CAPTCHA_INVALID))
    }
}

/// `GET /v2/auth/config` -- public switches the console needs before signing in.
pub async fn public_config(State(state): State<SharedState>) -> Json<Value> {
    // read fresh from the database: with several replicas a PATCH only updates the pod that
    // served it, and the console expects the new name immediately
    let settings = crate::settings::Settings::load(&state.db, &state.cfg).await;
    let captcha_mode = mode(&state, &settings);
    let captcha_enabled = captcha_mode != "off";
    Json(json!({
        "captcha_mode": captcha_mode,
        "recaptcha_site_key": if captcha_mode == "recaptcha" { settings.effective_recaptcha_site_key(&state.cfg).to_string() } else { String::new() },
        "site_name": settings.site_name,
        "site_icon": settings.site_icon.as_ref().map(|_| "/v2/site/icon".to_string()),
        "captcha_enabled": captcha_enabled,
        "allow_registration": settings.allow_registration,
        "password_min_length": settings.password_min_length,
        "password_pattern": state.cfg.rules.password,
        "mail_mode": if state.cfg.mail.mode == "smtp" && !state.cfg.mail.smtp_host.trim().is_empty() { "smtp" } else { "log" },
    }))
}

/// `GET /v2/auth/captcha`
pub async fn issue(
    State(state): State<SharedState>,
    headers: axum::http::HeaderMap,
) -> Result<Json<Value>> {
    crate::throttle::hit_ip(&state, "captcha", &headers, 300, 60).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let code = random_code(4);
    state
        .store
        .set_text(
            format!("v2:captcha:{id}"),
            &code,
            state.cfg.captcha.ttl * 1000,
        )
        .await?;
    let mut value = json!({
        "id": id,
        "svg": render_svg(&code),
        "expires_in": state.cfg.captcha.ttl,
    });
    if state.cfg.codes.dev_expose {
        value["code"] = json!(code);
    }
    Ok(Json(value))
}

/// Check a captcha answer; a correct answer is consumed, a wrong one is rejected.
pub async fn verify(state: &SharedState, id: Option<&str>, answer: Option<&str>) -> Result<()> {
    let settings = crate::settings::Settings::load(&state.db, &state.cfg).await;
    match mode(state, &settings) {
        "off" => return Ok(()),
        "recaptcha" => {
            // the console sends the widget token in captcha_code and leaves captcha_id empty
            let token = answer
                .filter(|v| !v.trim().is_empty())
                .ok_or_else(|| ApiError::new(code::CAPTCHA_INVALID))?;
            return verify_recaptcha(state, &settings, token.trim()).await;
        }
        _ => {}
    }
    let id = id
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| ApiError::new(code::CAPTCHA_INVALID))?;
    let answer = answer
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| ApiError::new(code::CAPTCHA_INVALID))?;
    let expected = state
        .store
        .get_text(format!("v2:captcha:{id}"))
        .await?
        .ok_or_else(|| ApiError::new(code::CAPTCHA_INVALID))?;
    let ok = expected.eq_ignore_ascii_case(answer.trim());
    // single use: consume it either way so a wrong answer cannot be retried endlessly
    let _ = state.store.del_key(format!("v2:captcha:{id}")).await;
    if ok {
        Ok(())
    } else {
        Err(ApiError::new(code::CAPTCHA_INVALID))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_an_svg_with_every_character() {
        let svg = render_svg("aB3z");
        assert!(svg.starts_with("<svg"));
        assert!(svg.ends_with("</svg>"));
        for ch in ["a", "B", "3", "z"] {
            assert!(
                svg.contains(&format!(">{ch}</text>")),
                "missing {ch} in {svg}"
            );
        }
    }

    #[test]
    fn codes_avoid_ambiguous_characters() {
        for _ in 0..64 {
            let code = random_code(4);
            assert_eq!(code.len(), 4);
            assert!(
                !code.contains(['0', 'O', 'o', '1', 'l', 'I']),
                "ambiguous character in {code}"
            );
        }
    }
}
