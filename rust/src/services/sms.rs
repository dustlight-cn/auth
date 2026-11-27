//! Verification-code delivery over SMS (`verifiedSmsSender` in the legacy wiring).
//!
//! Providers: `none` / `log` (development), `aliyun` (Dysmsapi RPC) and `tencent`
//! (SMS 2021-01-11, TC3-HMAC-SHA256). Template keys follow the legacy names:
//! `signup`, `changePhone`, `resetPassword`.

use base64::{Engine, engine::general_purpose::STANDARD as B64};
use hmac::{Hmac, Mac};
use sha1::Sha1;
use sha2::{Digest, Sha256};

use crate::config::SmsConfig;
use crate::error::{ApiError, Result};

#[derive(Debug, Clone, Copy)]
pub enum SmsScene {
    Signup,
    ChangePhone,
    ResetPassword,
}

impl SmsScene {
    pub fn key(self) -> &'static str {
        match self {
            SmsScene::Signup => "signup",
            SmsScene::ChangePhone => "changePhone",
            SmsScene::ResetPassword => "resetPassword",
        }
    }
}

pub struct SmsSender {
    cfg: SmsConfig,
    http: reqwest::Client,
}

impl SmsSender {
    pub fn new(cfg: SmsConfig, http: reqwest::Client) -> Self {
        Self { cfg, http }
    }

    pub fn provider(&self) -> &str {
        self.cfg.provider.as_str()
    }

    pub async fn send_code(&self, phone: &str, scene: SmsScene, code: &str) -> Result<()> {
        match self.cfg.provider.to_ascii_lowercase().as_str() {
            "aliyun" => self.send_aliyun(phone, scene, code).await,
            "tencent" => self.send_tencent(phone, scene, code).await,
            _ => {
                tracing::info!(phone = %phone, scene = scene.key(), code = %code, "sms provider disabled, code logged only");
                Ok(())
            }
        }
    }

    async fn send_aliyun(&self, phone: &str, scene: SmsScene, code: &str) -> Result<()> {
        let cfg = &self.cfg.aliyun;
        if cfg.access_key_id.is_empty() || cfg.access_key_secret.is_empty() {
            return Err(ApiError::internal("aliyun sms credentials are not configured"));
        }
        let template = cfg
            .templates
            .get(scene.key())
            .ok_or_else(|| ApiError::internal(format!("aliyun sms template `{}` is not configured", scene.key())))?;

        let nonce = uuid::Uuid::new_v4().to_string();
        let timestamp = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
        let template_param = format!(r#"{{"code":"{code}"}}"#);

        let mut params = vec![
            ("AccessKeyId", cfg.access_key_id.clone()),
            ("Action", "SendSms".to_string()),
            ("Format", "JSON".to_string()),
            ("PhoneNumbers", phone.trim_start_matches('+').to_string()),
            ("RegionId", "cn-hangzhou".to_string()),
            ("SignName", cfg.sign_name.clone()),
            ("SignatureMethod", "HMAC-SHA1".to_string()),
            ("SignatureNonce", nonce),
            ("SignatureVersion", "1.0".to_string()),
            ("TemplateCode", template.clone()),
            ("TemplateParam", template_param),
            ("Timestamp", timestamp),
            ("Version", "2017-05-25".to_string()),
        ];
        params.sort_by(|a, b| a.0.cmp(b.0));
        let canonical_query = params
            .iter()
            .map(|(k, v)| format!("{}={}", aliyun_encode(k), aliyun_encode(v)))
            .collect::<Vec<_>>()
            .join("&");

        let string_to_sign = format!("GET&%2F&{}", aliyun_encode(&canonical_query));
        let mut mac = Hmac::<Sha1>::new_from_slice(format!("{}&", cfg.access_key_secret).as_bytes())
            .expect("hmac accepts any key length");
        mac.update(string_to_sign.as_bytes());
        let signature = B64.encode(mac.finalize().into_bytes());

        let url = format!(
            "{}?Signature={}&{}",
            cfg.endpoint.trim_end_matches('/'),
            aliyun_encode(&signature),
            canonical_query
        );
        let response = self.http.get(url).send().await?;
        let body: serde_json::Value = response.json().await?;
        if body.get("Code").and_then(|v| v.as_str()) != Some("OK") {
            return Err(ApiError::internal(format!("aliyun sms failed: {body}")));
        }
        Ok(())
    }

    async fn send_tencent(&self, phone: &str, scene: SmsScene, code: &str) -> Result<()> {
        let cfg = &self.cfg.tencent;
        if cfg.secret_id.is_empty() || cfg.secret_key.is_empty() {
            return Err(ApiError::internal("tencent sms credentials are not configured"));
        }
        let template = cfg
            .templates
            .get(scene.key())
            .ok_or_else(|| ApiError::internal(format!("tencent sms template `{}` is not configured", scene.key())))?;

        let host = cfg.endpoint.trim_start_matches("https://").trim_end_matches('/');
        let payload = serde_json::json!({
            "PhoneNumberSet": [normalize_phone(phone)],
            "SmsSdkAppId": cfg.sdk_app_id,
            "SignName": cfg.sign_name,
            "TemplateId": template,
            "TemplateParamSet": [code],
        })
        .to_string();
        let timestamp = chrono::Utc::now().timestamp();
        let date = chrono::Utc::now().format("%Y-%m-%d").to_string();

        let canonical_headers = format!(
            "content-type:application/json; charset=utf-8\nhost:{host}\n"
        );
        let signed_headers = "content-type;host";
        let canonical_request = format!(
            "POST\n/\n\n{canonical_headers}\n{signed_headers}\n{}",
            hex_lower(&Sha256::digest(payload.as_bytes()))
        );
        let credential_scope = format!("{date}/sms/tc3_request");
        let string_to_sign = format!(
            "TC3-HMAC-SHA256\n{timestamp}\n{credential_scope}\n{}",
            hex_lower(&Sha256::digest(canonical_request.as_bytes()))
        );

        let secret_date = hmac_sha256(format!("TC3{}", cfg.secret_key).as_bytes(), date.as_bytes());
        let secret_sms = hmac_sha256(&secret_date, b"sms");
        let secret_signing = hmac_sha256(&secret_sms, b"tc3_request");
        let signature = hex_lower(&hmac_sha256(&secret_signing, string_to_sign.as_bytes()));
        let authorization = format!(
            "TC3-HMAC-SHA256 Credential={}/{credential_scope}, SignedHeaders={signed_headers}, Signature={signature}",
            cfg.secret_id
        );

        let response = self
            .http
            .post(format!("https://{host}/"))
            .header("Authorization", authorization)
            .header("Content-Type", "application/json; charset=utf-8")
            .header("X-TC-Action", "SendSms")
            .header("X-TC-Timestamp", timestamp.to_string())
            .header("X-TC-Version", "2021-01-11")
            .header("X-TC-Region", cfg.region.clone())
            .body(payload)
            .send()
            .await?;
        let body: serde_json::Value = response.json().await?;
        if body.pointer("/Response/Error").is_some() {
            return Err(ApiError::internal(format!("tencent sms failed: {body}")));
        }
        Ok(())
    }
}

fn normalize_phone(phone: &str) -> String {
    if phone.starts_with('+') {
        phone.to_string()
    } else {
        format!("+86{phone}")
    }
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("hmac accepts any key length");
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

/// RFC 3986 encoding required by the Aliyun RPC signature (unreserved characters only).
fn aliyun_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for b in value.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}