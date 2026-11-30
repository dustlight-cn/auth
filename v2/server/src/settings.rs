//! Runtime settings: a small, typed set of values that platform administrators can change
//! without redeploying. Every key falls back to `config.yaml` until it is stored in the
//! `settings` table.

use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::config::Config;
use crate::error::Result;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub site_name: String,
    /// Storage key of the uploaded site icon (served at `/v2/site/icon`).
    #[serde(default)]
    pub site_icon: Option<String>,
    pub allow_registration: bool,
    pub captcha_enabled: bool,
    /// `builtin` or `recaptcha`; `None` falls back to the deployment configuration.
    #[serde(default)]
    pub captcha_mode: Option<String>,
    /// Google reCAPTCHA site key shown in the console; `None` falls back to the configuration.
    #[serde(default)]
    pub recaptcha_site_key: Option<String>,
    /// Google reCAPTCHA secret used by siteverify; write-only, never serialised.
    #[serde(default, skip_serializing)]
    pub recaptcha_secret: Option<String>,
    /// Read-only convenience flag so the console can say "secret configured".
    #[serde(default)]
    pub recaptcha_secret_set: bool,
    /// `log` or `smtp`; `None` falls back to the deployment configuration.
    #[serde(default)]
    pub mail_mode: Option<String>,
    #[serde(default)]
    pub mail_from: Option<String>,
    #[serde(default)]
    pub smtp_host: Option<String>,
    #[serde(default)]
    pub smtp_port: Option<i64>,
    /// `tls`, `starttls` or `none`.
    #[serde(default)]
    pub smtp_security: Option<String>,
    #[serde(default)]
    pub smtp_username: Option<String>,
    /// SMTP password; write-only, never serialised.
    #[serde(default, skip_serializing)]
    pub smtp_password: Option<String>,
    #[serde(default)]
    pub smtp_password_set: bool,
    pub password_min_length: i64,
}

impl Settings {
    /// Captcha mode actually in use: a stored override wins over the deployment default.
    pub fn effective_captcha_mode<'a>(&'a self, config: &'a Config) -> &'a str {
        match self.captcha_mode.as_deref() {
            Some("recaptcha") => "recaptcha",
            Some("builtin") => "builtin",
            _ => {
                if config.captcha.mode == "recaptcha" {
                    "recaptcha"
                } else {
                    "builtin"
                }
            }
        }
    }

    /// reCAPTCHA site key actually in use.
    pub fn effective_recaptcha_site_key<'a>(&'a self, config: &'a Config) -> &'a str {
        self.recaptcha_site_key
            .as_deref()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or(config.captcha.site_key.as_str())
    }

    /// reCAPTCHA secret actually in use.
    pub fn effective_recaptcha_secret<'a>(&'a self, config: &'a Config) -> &'a str {
        self.recaptcha_secret
            .as_deref()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or(config.captcha.secret.as_str())
    }

    /// Mail configuration actually in use: stored values win over the deployment defaults.
    pub fn effective_mail(&self, config: &Config) -> crate::config::MailConfig {
        let mut mail = config.mail.clone();
        if let Some(mode) = self.mail_mode.as_deref().filter(|v| !v.trim().is_empty()) {
            mail.mode = mode.to_string();
        }
        if let Some(from) = self.mail_from.as_deref().filter(|v| !v.trim().is_empty()) {
            mail.from = from.to_string();
        }
        if let Some(host) = self.smtp_host.as_deref().filter(|v| !v.trim().is_empty()) {
            mail.smtp_host = host.to_string();
        }
        if let Some(port) = self.smtp_port.filter(|v| (1..=65535).contains(v)) {
            mail.smtp_port = port as u16;
        }
        if let Some(security) = self
            .smtp_security
            .as_deref()
            .filter(|v| !v.trim().is_empty())
        {
            mail.smtp_security = security.to_string();
        }
        if let Some(user) = self.smtp_username.as_deref().filter(|v| !v.trim().is_empty()) {
            mail.smtp_username = user.to_string();
        }
        if let Some(password) = self.smtp_password.as_deref().filter(|v| !v.trim().is_empty()) {
            mail.smtp_password = password.to_string();
        }
        mail
    }

    pub fn from_config(config: &Config) -> Self {
        Self {
            site_name: "Dustlight Auth".to_string(),
            site_icon: None,
            allow_registration: config.rules.allow_registration,
            captcha_enabled: config.captcha.enabled,
            captcha_mode: None,
            recaptcha_site_key: None,
            recaptcha_secret: None,
            recaptcha_secret_set: false,
            mail_mode: None,
            mail_from: None,
            smtp_host: None,
            smtp_port: None,
            smtp_security: None,
            smtp_username: None,
            smtp_password: None,
            smtp_password_set: false,
            password_min_length: 8,
        }
    }

    /// Read the stored overrides on top of the configuration defaults.
    pub async fn load(db: &PgPool, config: &Config) -> Self {
        let mut settings = Self::from_config(config);
        let rows: Vec<(String, serde_json::Value)> =
            match sqlx::query_as("SELECT key, value FROM settings")
                .fetch_all(db)
                .await
            {
                Ok(rows) => rows,
                Err(_) => return settings,
            };
        for (key, value) in rows {
            match key.as_str() {
                "site_name" => {
                    if let Some(v) = value.as_str() {
                        settings.site_name = v.to_string();
                    }
                }
                "site_icon" => {
                    settings.site_icon = value.as_str().map(|v| v.to_string());
                }
                "allow_registration" => {
                    if let Some(v) = value.as_bool() {
                        settings.allow_registration = v;
                    }
                }
                "captcha_enabled" => {
                    if let Some(v) = value.as_bool() {
                        settings.captcha_enabled = v;
                    }
                }
                "captcha_mode" => {
                    settings.captcha_mode = value.as_str().map(|v| v.to_string());
                }
                "recaptcha_site_key" => {
                    settings.recaptcha_site_key = value.as_str().map(|v| v.to_string());
                }
                "recaptcha_secret" => {
                    settings.recaptcha_secret = value.as_str().map(|v| v.to_string());
                }
                "mail_mode" => {
                    settings.mail_mode = value.as_str().map(|v| v.to_string());
                }
                "mail_from" => {
                    settings.mail_from = value.as_str().map(|v| v.to_string());
                }
                "smtp_host" => {
                    settings.smtp_host = value.as_str().map(|v| v.to_string());
                }
                "smtp_port" => {
                    settings.smtp_port = value.as_i64();
                }
                "smtp_security" => {
                    settings.smtp_security = value.as_str().map(|v| v.to_string());
                }
                "smtp_username" => {
                    settings.smtp_username = value.as_str().map(|v| v.to_string());
                }
                "smtp_password" => {
                    settings.smtp_password = value.as_str().map(|v| v.to_string());
                }
                "password_min_length" => {
                    if let Some(v) = value.as_i64() {
                        settings.password_min_length = v;
                    }
                }
                _ => {}
            }
        }
        // the admin view shows the values actually in effect, not just the stored overrides
        let effective_mode = settings.effective_captcha_mode(config).to_string();
        let effective_site_key = settings.effective_recaptcha_site_key(config).to_string();
        settings.captcha_mode = Some(effective_mode);
        if !effective_site_key.trim().is_empty() {
            settings.recaptcha_site_key = Some(effective_site_key);
        }
        settings.smtp_password_set = settings
            .smtp_password
            .as_deref()
            .is_some_and(|v| !v.trim().is_empty());
        settings.recaptcha_secret_set = settings
            .recaptcha_secret
            .as_deref()
            .is_some_and(|v| !v.trim().is_empty());
        settings
    }

    /// Persist one key. Unknown keys are rejected by the caller.
    pub async fn store(
        db: &PgPool,
        key: &str,
        value: &serde_json::Value,
        updated_by: Option<i64>,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO settings (key, value, updated_by) VALUES ($1, $2, $3) \
             ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now(), updated_by = EXCLUDED.updated_by",
        )
        .bind(key)
        .bind(value)
        .bind(updated_by)
        .execute(db)
        .await?;
        Ok(())
    }
}

/// Which keys may be written by the API.
pub const WRITABLE_KEYS: &[&str] = &[
    "site_name",
    "allow_registration",
    "captcha_enabled",
    "captcha_mode",
    "recaptcha_site_key",
    "recaptcha_secret",
    "mail_mode",
    "mail_from",
    "smtp_host",
    "smtp_port",
    "smtp_security",
    "smtp_username",
    "smtp_password",
    "password_min_length",
];

/// Reload the runtime settings from the database every few seconds. A PATCH updates the
/// pod that served it immediately; this keeps the other replicas in sync (site name, icon,
/// registration switches and captcha gating are all read from this cache).
pub fn spawn_refresh(state: crate::state::SharedState, every: std::time::Duration) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(every);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            let fresh = Settings::load(&state.db, &state.cfg).await;
            *state.settings.write().await = fresh;
        }
    });
}
