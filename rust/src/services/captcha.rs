//! Captcha / verification-code service.
//!
//! Replaces the `cn.dustlight.captcha` annotations used by the legacy controllers:
//!   * `@VerifyCode(store = reCaptchaStore, verifier = reCaptchaVerifier)` -> [`Captcha::verify_recaptcha`]
//!   * `@SendCode(...)`      -> [`Captcha::send_code`]
//!   * `@VerifyCode("Name")` -> [`Captcha::verify_code`]
//!
//! Codes are kept in Redis under the legacy key layout (`CAPTCHA_CODE:<name>` for global
//! codes, `CAPTCHA_CODE:<uid>:<name>` for user scoped ones) together with the email/phone
//! they were sent to, which is how `@CodeParam` recovered the target address.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::config::CaptchaConfig;
use crate::error::{ApiError, Result};
use crate::ids::IdGenerator;
use crate::services::mail::{MailScene, Mailer};
use crate::services::sms::{SmsScene, SmsSender};
use crate::store::RedisStore;

/// Logical code names, identical to the legacy `@VerifyCode` / `@SendCode` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeScene {
    Register,
    ChangeEmail,
    ChangePhone,
    ResetPassword,
}

impl CodeScene {
    pub fn name(self) -> &'static str {
        match self {
            CodeScene::Register => "Register",
            CodeScene::ChangeEmail => "ChangeEmail",
            CodeScene::ChangePhone => "ChangePhone",
            CodeScene::ResetPassword => "ResetPassword",
        }
    }

    /// `userCodeStore` (per-user) vs `redisCodeStore` (global) in the legacy wiring.
    pub fn user_scoped(self) -> bool {
        matches!(self, CodeScene::ChangeEmail | CodeScene::ChangePhone)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredVerificationCode {
    code: String,
    /// Email address or phone number the code was delivered to.
    target: String,
    expires_at: i64,
}

pub struct Captcha {
    cfg: CaptchaConfig,
    http: reqwest::Client,
    store: RedisStore,
    ids: Arc<IdGenerator>,
    mail: Arc<Mailer>,
    sms: Arc<SmsSender>,
}

impl Captcha {
    pub fn new(
        cfg: CaptchaConfig,
        http: reqwest::Client,
        store: RedisStore,
        ids: Arc<IdGenerator>,
        mail: Arc<Mailer>,
        sms: Arc<SmsSender>,
    ) -> Self {
        Self {
            cfg,
            http,
            store,
            ids,
            mail,
            sms,
        }
    }

    pub fn enabled(&self) -> bool {
        self.cfg.enabled
    }

    /// Validate a reCAPTCHA response token (no-op when captcha is disabled).
    pub async fn verify_recaptcha(&self, response: &str, remote_ip: Option<&str>) -> Result<()> {
        if !self.cfg.enabled {
            return Ok(());
        }
        if response.trim().is_empty() {
            return Err(ApiError::captcha("reCAPTCHA response is missing"));
        }
        if self.cfg.recaptcha.secret.trim().is_empty() {
            // No secret configured: behave like the legacy library, which cannot verify.
            tracing::warn!("reCAPTCHA secret is empty, accepting the response");
            return Ok(());
        }
        let mut form = vec![
            ("secret", self.cfg.recaptcha.secret.as_str()),
            ("response", response),
        ];
        if let Some(ip) = remote_ip {
            form.push(("remoteip", ip));
        }
        let result = self
            .http
            .post(&self.cfg.recaptcha.verify_url)
            .form(&form)
            .send()
            .await;
        let body: serde_json::Value = match result {
            Ok(response) => match response.json().await {
                Ok(body) => body,
                Err(e) => {
                    tracing::warn!(error = %e, "cannot parse reCAPTCHA response");
                    return Err(ApiError::captcha("cannot verify reCAPTCHA"));
                }
            },
            Err(e) => {
                tracing::warn!(error = %e, "cannot reach reCAPTCHA endpoint");
                return Err(ApiError::captcha("cannot verify reCAPTCHA"));
            }
        };
        if body.get("success").and_then(|v| v.as_bool()) == Some(true) {
            Ok(())
        } else {
            let errors = body
                .get("error-codes")
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            Err(ApiError::captcha(format!("reCAPTCHA verification failed: {errors}")))
        }
    }

    fn key(&self, scene: CodeScene, uid: Option<i64>) -> String {
        if scene.user_scoped() {
            format!("CAPTCHA_CODE:{}:{}", uid.unwrap_or_default(), scene.name())
        } else {
            format!("CAPTCHA_CODE:{}", scene.name())
        }
    }

    /// Generate, store and deliver a verification code. Returns the generated code.
    pub async fn send_code(
        &self,
        scene: CodeScene,
        target: &str,
        uid: Option<i64>,
    ) -> Result<String> {
        let code = self.ids.verification_code();
        let ttl_ms = (self.cfg.code.ttl as i64) * 1000;
        let stored = StoredVerificationCode {
            code: code.clone(),
            target: target.to_string(),
            expires_at: crate::store::now_ms() + ttl_ms,
        };
        let mut conn = self.store_client();
        let payload = serde_json::to_string(&stored)?;
        redis::cmd("SET")
            .arg(self.key(scene, uid))
            .arg(payload)
            .arg("PX")
            .arg(ttl_ms.max(1000))
            .query_async::<()>(&mut conn)
            .await?;

        match scene {
            CodeScene::Register | CodeScene::ChangeEmail | CodeScene::ResetPassword
                if target.contains('@') =>
            {
                let mail_scene = match scene {
                    CodeScene::Register => MailScene::Register,
                    CodeScene::ChangeEmail => MailScene::ChangeEmail,
                    _ => MailScene::ResetPassword,
                };
                self.mail.send_code(target, mail_scene, &code).await?;
            }
            _ => {
                let sms_scene = match scene {
                    CodeScene::Register => SmsScene::Signup,
                    CodeScene::ChangePhone => SmsScene::ChangePhone,
                    _ => SmsScene::ResetPassword,
                };
                self.sms.send_code(target, sms_scene, &code).await?;
            }
        }
        Ok(code)
    }

    /// Verify (and consume) a verification code, returning the email/phone it was bound to.
    pub async fn verify_code(
        &self,
        scene: CodeScene,
        code: &str,
        uid: Option<i64>,
    ) -> Result<String> {
        let mut conn = self.store_client();
        let key = self.key(scene, uid);
        let raw: Option<String> = redis::cmd("GET")
            .arg(&key)
            .query_async(&mut conn)
            .await
            .unwrap_or(None);
        let Some(raw) = raw else {
            return Err(ApiError::captcha("verification code has expired or does not exist"));
        };
        let stored: StoredVerificationCode = serde_json::from_str(&raw)
            .map_err(|_| ApiError::captcha("verification code is invalid"))?;
        let _: i64 = redis::cmd("DEL").arg(&key).query_async(&mut conn).await.unwrap_or(0);

        if stored.expires_at < crate::store::now_ms() {
            return Err(ApiError::captcha("verification code has expired"));
        }
        if stored.code.trim() != code.trim() {
            return Err(ApiError::captcha("verification code is incorrect"));
        }
        Ok(stored.target)
    }

    fn store_client(&self) -> redis::aio::ConnectionManager {
        self.store.connection()
    }
}