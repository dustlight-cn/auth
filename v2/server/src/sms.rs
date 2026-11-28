//! Tencent Cloud SMS (TC3-HMAC-SHA256), used for phone verification and password reset.
//!
//! The v1 service used the same account: app id 1400370505, signature 鍏変笌灏?
//! template 724575 for verification and 1097917 for password reset.

use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use crate::config::SmsConfig;
use crate::error::{ApiError, Result};

pub struct SmsClient {
    config: SmsConfig,
    http: reqwest::Client,
}

fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn hmac(key: &[u8], data: &str) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("hmac accepts any key length");
    mac.update(data.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

impl SmsClient {
    pub fn new(config: SmsConfig) -> Self {
        Self {
            config,
            http: reqwest::Client::new(),
        }
    }

    pub fn enabled(&self) -> bool {
        self.config.enabled
            && !self.config.secret_id.is_empty()
            && !self.config.app_id.is_empty()
            && !self.config.sign.is_empty()
    }

    pub fn template_verify(&self) -> &str {
        &self.config.template_verify
    }

    pub fn template_reset(&self) -> &str {
        &self.config.template_reset
    }

    /// Send one verification code. `phone` may be given with or without the `+86` prefix.
    pub async fn send_code(&self, phone: &str, template: &str, code: &str) -> Result<()> {
        if !self.enabled() {
            return Err(ApiError::internal("SMS is not configured"));
        }
        if template.is_empty() {
            return Err(ApiError::internal("SMS template is not configured"));
        }
        let host = self
            .config
            .endpoint
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .to_string();
        let endpoint = if self.config.endpoint.starts_with("http") {
            self.config.endpoint.clone()
        } else {
            format!("https://{}", self.config.endpoint)
        };
        let phone = if phone.starts_with('+') {
            phone.to_string()
        } else {
            format!("+86{}", phone.trim_start_matches('+'))
        };
        let payload = serde_json::json!({
            "PhoneNumberSet": [phone],
            "SmsSdkAppId": self.config.app_id,
            "SignName": self.config.sign,
            "TemplateId": template,
            "TemplateParamSet": [code],
        })
        .to_string();

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| ApiError::internal(e.to_string()))?
            .as_secs();
        let date = chrono::DateTime::<chrono::Utc>::from_timestamp(now as i64, 0)
            .ok_or_else(|| ApiError::internal("clock"))?
            .format("%Y-%m-%d")
            .to_string();
        let action = "SendSms";
        let service = "sms";
        let payload_hash = sha256_hex(payload.as_bytes());
        let content_type = "application/json; charset=utf-8";
        let canonical_headers = format!(
            "content-type:{content_type}\nhost:{host}\nx-tc-action:{}\n",
            action.to_lowercase()
        );
        let signed_headers = "content-type;host;x-tc-action";
        let canonical_request =
            format!("POST\n/\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}");
        let scope = format!("{date}/{service}/tc3_request");
        let string_to_sign = format!(
            "TC3-HMAC-SHA256\n{now}\n{scope}\n{}",
            sha256_hex(canonical_request.as_bytes())
        );
        let mut key = hmac(format!("TC3{}", self.config.secret_key).as_bytes(), &date);
        key = hmac(&key, service);
        key = hmac(&key, "tc3_request");
        let signature: String = hmac(&key, &string_to_sign)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let authorization = format!(
            "TC3-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={signature}",
            self.config.secret_id
        );

        let response = self
            .http
            .post(&endpoint)
            .header("Authorization", authorization)
            .header("Content-Type", content_type)
            .header("Host", &host)
            .header("X-TC-Action", action)
            .header("X-TC-Timestamp", now.to_string())
            .header("X-TC-Version", "2021-01-11")
            .header("X-TC-Region", &self.config.region)
            .body(payload)
            .send()
            .await
            .map_err(|e| ApiError::internal(format!("SMS request failed: {e}")))?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(ApiError::internal(format!("SMS failed: {status} {body}")));
        }
        let value: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
        let ok = value
            .pointer("/Response/SendStatusSet/0/Code")
            .and_then(|v| v.as_str())
            .map(|code| code == "Ok")
            .unwrap_or(false);
        if !ok {
            let message = value
                .pointer("/Response/Error/Message")
                .and_then(|v| v.as_str())
                .or_else(|| {
                    value
                        .pointer("/Response/SendStatusSet/0/Message")
                        .and_then(|v| v.as_str())
                })
                .unwrap_or("unknown error");
            return Err(ApiError::internal(format!("SMS rejected: {message}")));
        }
        Ok(())
    }
}
