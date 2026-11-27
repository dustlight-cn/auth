//! Application configuration.
//!
//! The legacy service was configured through `application.yaml` (Spring Boot). This rewrite
//! keeps a single YAML file (`config.yaml`, overridable with `AUTH_CONFIG`) with the same
//! semantics, and additionally allows overriding the most important values from the
//! environment, so it drops straight into a Kubernetes ConfigMap/Secret setup.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Default demo RSA key pair, identical to the one shipped in `application.yaml`.
/// Replace it in production (`jwt.signing-key` / `jwt.verifier-key`).
pub const DEFAULT_SIGNING_KEY: &str = r#"-----BEGIN RSA PRIVATE KEY-----
MIIEpAIBAAKCAQEAuGI2UvGsFIZxGedsIV8WjEgQuJlhjPJ5kVN7l+BKvf6X+Xhh
YcITrM8qd7RvTqMHlGWbttGvbjoIVlb89hH51dIngaXDSxoXga7KPLwoZ+2IcAHI
bqVOfQ519tQ0w4W9jUMtRLJveVmrjnJMVT6qBkAJipCKeXeAn/7S5C6N4ElPVuyB
342D91/pkqPyLADGWMmXoklbSnSwzTFw68NsT+W+NDb5nbMaOMb4bcQYP/7+CYfb
tzv64f05KEwjTv4kT0F3OgUD1ggor5hxUuEP0Qsj+fayK3i3dnwpzgtgiQyYnJ3t
8+SJENqEruBBYiIH10Omk8NxVRNW0UOF9cvjBwIDAQABAoIBAEZIQXbKYhKM0I3U
NdZenYSpb5498P496vLnRIQ23aagZiOUrGIMDV3gtcpdP9RUtm3tcTZ1pQ46FrV6
gP/3CCll6uMzYUa+Ull/W91cx3YeB9TSCSmL32gx2+tTJi2lTASNp7K45V73PDqW
/Nu9gCfTvw9PW0lDsQbLpm2OBUyJXzwWQ/rWieb3iLXL2vB8eH1wLjGpQxPk+2nR
e86u9uIuXtaDZtm4UiD+TkzDfB71F3TAerwBs6MGkNZ/rREk0V8TYLnE32H1Q/Si
kns9m81APVo2cPbi+lYclvQXKPOAVmeRWrnuSKL/cUECa4cd6ARoCMp6AiX8WFxV
RwowBKECgYEA52N2GSPRsMyXJdSqLwfc/OQ9WnYBZ6rcHhVTsRhZ8lpIjAJiB8eG
5/X9hmrA6Lwfj20QMwbbSEJ5BFynwdH2zZkFZ7oKsdUY+tp75sG97gcwY/IcllbR
Dhd1ry9CbuginpMsNVa1+ZRGsWqN6AOnJnMgj+Pg7FLf6BxvhB8RvDECgYEAy/7X
u08XcVjINuyBSr8kxV4Ja2HCdNYP94m7UhH/Yq9qAhe9Dah52wnq3uIw5FUzwcNr
gAVRMk2X8eMS01+4nsPggkNtgQByLWnPzf0zAWBNRfGyyUAqQdOder8a9NwvKRXg
lCZBlbbi9MMkMqMdgE+HOl1XSWWzrhJdCWrZHLcCgYA9VaQMbe47iz/Vi1XBObhe
YLHStM0SibvnTYftvaK6Fyx70HXj0gP0oMQfSVTxXEyRXDubCwo9UUF64oSlX96o
CRPhtvL2yKHifN+y/1A1NDqjg54IS+MGdTmAwmo9s9LZbfGeAeoiyicjCDetdKpu
Cr5q5eDNQ/qOMFtvDj1JQQKBgQC8vLUmhP/AjA752gmpeX3w6Zc3dcRvStqNAS6B
uUsbKAahlwsARv8vLFbVDluD9lyjikW8ta6xJt9NGfWCAY8TvVDL1MzMzPfWko6E
HB6DyHDWJNBwqOAv9TU/qu6q28j6b1ZQW7DUbtg+8wlbnFUgMPSBiHjI3MLIbA8O
NoBXswKBgQCRHPlZsoKFtXYNsq54D6IOZS62T4sP1wYvwgfV/OCJHx6F2jgg5Vqb
x/VS/1gfi8uibxsoqw8sZ5gtXrhOGZvVtihdZhZ/WFvTec61qBbNfFtoeu4pnzPE
PcvKmeNk0LBtrBiTKPHWv0RwtjzYRgmZf9FyoHqvMpeiW7D8ll/vPg==
-----END RSA PRIVATE KEY-----"#;

pub const DEFAULT_VERIFIER_KEY: &str = r#"-----BEGIN PUBLIC KEY-----
MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAuGI2UvGsFIZxGedsIV8W
jEgQuJlhjPJ5kVN7l+BKvf6X+XhhYcITrM8qd7RvTqMHlGWbttGvbjoIVlb89hH5
1dIngaXDSxoXga7KPLwoZ+2IcAHIbqVOfQ519tQ0w4W9jUMtRLJveVmrjnJMVT6q
BkAJipCKeXeAn/7S5C6N4ElPVuyB342D91/pkqPyLADGWMmXoklbSnSwzTFw68Ns
T+W+NDb5nbMaOMb4bcQYP/7+CYfbtzv64f05KEwjTv4kT0F3OgUD1ggor5hxUuEP
0Qsj+fayK3i3dnwpzgtgiQyYnJ3t8+SJENqEruBBYiIH10Omk8NxVRNW0UOF9cvj
BwIDAQAB
-----END PUBLIC KEY-----"#;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub server: ServerConfig,
    pub database: DatabaseConfig,
    pub redis: RedisConfig,
    pub jwt: JwtConfig,
    pub oidc: OidcConfig,
    pub auth: AuthConfig,
    pub log: LogConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            server: ServerConfig::default(),
            database: DatabaseConfig::default(),
            redis: RedisConfig::default(),
            jwt: JwtConfig::default(),
            oidc: OidcConfig::default(),
            auth: AuthConfig::default(),
            log: LogConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    /// External base URL, e.g. `https://api.example.com`. Empty = derive from the request.
    pub public_url: String,
    /// Seconds, `0` disables graceful shutdown timeout.
    pub shutdown_timeout: u64,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".into(),
            port: 8080,
            public_url: String::new(),
            shutdown_timeout: 5,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DatabaseConfig {
    pub url: String,
    pub max_connections: u32,
    pub min_connections: u32,
    pub acquire_timeout: u64,
    /// Run the embedded migrations on start-up (legacy `spring.datasource.initialization-mode`).
    pub migrate: bool,
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            url: "postgres://auth:auth@postgres:5432/auth".into(),
            max_connections: 8,
            min_connections: 2,
            acquire_timeout: 30,
            migrate: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RedisConfig {
    pub url: String,
}

impl Default for RedisConfig {
    fn default() -> Self {
        Self {
            url: "redis://redis:6379/0".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct JwtConfig {
    pub signing_key: String,
    pub verifier_key: String,
}

impl Default for JwtConfig {
    fn default() -> Self {
        Self {
            signing_key: DEFAULT_SIGNING_KEY.to_string(),
            verifier_key: DEFAULT_VERIFIER_KEY.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OidcConfig {
    /// OIDC issuer, empty = derived from the request base URL.
    pub issuer: String,
    /// Authorization page URL, empty = `<base>/authorize`.
    pub authorize_endpoint: String,
}

impl Default for OidcConfig {
    fn default() -> Self {
        Self {
            issuer: String::new(),
            authorize_endpoint: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AuthConfig {
    pub captcha: CaptchaConfig,
    pub storage: StorageConfig,
    pub patterns: PatternConfig,
    pub snowflake: SnowflakeConfig,
    pub smtp: SmtpConfig,
    pub sms: SmsConfig,
    pub authorization_code: AuthorizationCodeConfig,
    pub approval: ApprovalConfig,
    pub token: TokenConfig,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            captcha: CaptchaConfig::default(),
            storage: StorageConfig::default(),
            patterns: PatternConfig::default(),
            snowflake: SnowflakeConfig::default(),
            smtp: SmtpConfig::default(),
            sms: SmsConfig::default(),
            authorization_code: AuthorizationCodeConfig::default(),
            approval: ApprovalConfig::default(),
            token: TokenConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CaptchaConfig {
    pub enabled: bool,
    pub recaptcha: RecaptchaConfig,
    pub code: CodeConfig,
}

impl Default for CaptchaConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            recaptcha: RecaptchaConfig::default(),
            code: CodeConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RecaptchaConfig {
    pub secret: String,
    pub parameter_name: String,
    pub verify_url: String,
}

impl Default for RecaptchaConfig {
    fn default() -> Self {
        Self {
            secret: "6Lcp1xAaAAAAAJh6jmR8oWjEiqwGgbBTS7BnDpbX".into(),
            parameter_name: "g-recaptcha-response".into(),
            verify_url: "https://www.google.com/recaptcha/api/siteverify".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CodeConfig {
    pub length: usize,
    pub chars: String,
    /// Verification code lifetime in seconds.
    pub ttl: u64,
}

impl Default for CodeConfig {
    fn default() -> Self {
        Self {
            length: 6,
            chars: "0123456789".into(),
            ttl: 300,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StorageConfig {
    /// `local` or `s3`.
    pub r#type: String,
    /// Directory prefix for `local`, object key prefix for `s3`.
    pub prefix: String,
    pub base_url: String,
    /// Signed URL lifetime in milliseconds (cloud storage only).
    pub default_expiration: u64,
    pub local_root: String,
    pub s3: S3Config,
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            r#type: "local".into(),
            prefix: "upload/auth/".into(),
            base_url: String::new(),
            default_expiration: 900_000,
            local_root: ".".into(),
            s3: S3Config::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct S3Config {
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub access_key_id: String,
    pub secret_access_key: String,
    /// Path-style bucket addressing (MinIO and most S3 clones).
    pub path_style: bool,
}

impl Default for S3Config {
    fn default() -> Self {
        Self {
            endpoint: String::new(),
            region: "us-east-1".into(),
            bucket: String::new(),
            access_key_id: String::new(),
            secret_access_key: String::new(),
            path_style: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PatternConfig {
    pub username: String,
    pub email: String,
    pub password: String,
    pub phone: String,
}

impl Default for PatternConfig {
    fn default() -> Self {
        Self {
            username: r"^[a-zA-Z]([-_a-zA-Z0-9]{5,19})$".into(),
            email: r"^\S+@\S+$".into(),
            password: r"^.{6,20}$".into(),
            phone: r"^\+(9[976]\d|8[987530]\d|6[987]\d|5[90]\d|42\d|3[875]\d|2[98654321]\d|9[8543210]|8[6421]|6[6543210]|5[87654321]|4[987654310]|3[9643210]|2[70]|7|1)\d{1,14}$".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SnowflakeConfig {
    pub machine_id: Option<u16>,
    pub data_center_id: Option<u16>,
    pub start_timestamp: Option<i64>,
}

impl Default for SnowflakeConfig {
    fn default() -> Self {
        Self {
            machine_id: None,
            data_center_id: None,
            start_timestamp: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub pass: String,
    pub from: String,
    /// STARTTLS (port 587) vs implicit TLS (port 465).
    pub starttls: bool,
}

impl Default for SmtpConfig {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: 465,
            user: String::new(),
            pass: String::new(),
            from: String::new(),
            starttls: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SmsConfig {
    /// `none`, `log`, `aliyun`, `tencent`.
    pub provider: String,
    pub aliyun: AliyunSmsConfig,
    pub tencent: TencentSmsConfig,
}

impl Default for SmsConfig {
    fn default() -> Self {
        Self {
            provider: "none".into(),
            aliyun: AliyunSmsConfig::default(),
            tencent: TencentSmsConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AliyunSmsConfig {
    pub access_key_id: String,
    pub access_key_secret: String,
    pub endpoint: String,
    pub sign_name: String,
    pub templates: std::collections::BTreeMap<String, String>,
}

impl Default for AliyunSmsConfig {
    fn default() -> Self {
        Self {
            access_key_id: String::new(),
            access_key_secret: String::new(),
            endpoint: "https://dysmsapi.aliyuncs.com".into(),
            sign_name: String::new(),
            templates: Default::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TencentSmsConfig {
    pub secret_id: String,
    pub secret_key: String,
    pub endpoint: String,
    pub sdk_app_id: String,
    pub sign_name: String,
    pub region: String,
    pub templates: std::collections::BTreeMap<String, String>,
}

impl Default for TencentSmsConfig {
    fn default() -> Self {
        Self {
            secret_id: String::new(),
            secret_key: String::new(),
            endpoint: "sms.tencentcloudapi.com".into(),
            sdk_app_id: String::new(),
            sign_name: String::new(),
            region: "ap-guangzhou".into(),
            templates: Default::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AuthorizationCodeConfig {
    pub key_prefix: String,
    /// Milliseconds, legacy default was 15 minutes.
    pub duration: u64,
}

impl Default for AuthorizationCodeConfig {
    fn default() -> Self {
        Self {
            key_prefix: "auth_code:".into(),
            duration: 900_000,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ApprovalConfig {
    /// Approval lifetime in seconds (legacy `ApprovalStoreUserApprovalHandler` used 30 days).
    pub expiry: u64,
}

impl Default for ApprovalConfig {
    fn default() -> Self {
        Self { expiry: 2_592_000 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TokenConfig {
    /// Fallback access token validity in seconds when the client does not set one.
    pub access_token_validity: i64,
    /// Fallback refresh token validity in seconds.
    pub refresh_token_validity: i64,
    /// Reuse refresh tokens until they expire (legacy `reuseRefreshToken=true`).
    pub reuse_refresh_token: bool,
}

impl Default for TokenConfig {
    fn default() -> Self {
        Self {
            access_token_validity: 12 * 60 * 60,
            refresh_token_validity: 30 * 24 * 60 * 60,
            reuse_refresh_token: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LogConfig {
    pub level: String,
}

impl Default for LogConfig {
    fn default() -> Self {
        Self {
            level: "info".into(),
        }
    }
}

impl Config {
    /// Load `config.yaml` (or `AUTH_CONFIG`) and apply environment overrides.
    pub fn load() -> Result<Self, String> {
        let path = std::env::var("AUTH_CONFIG")
            .ok()
            .map(PathBuf::from)
            .or_else(|| {
                for candidate in ["config.yaml", "/etc/auth/config.yaml", "config/config.yaml"] {
                    let p = PathBuf::from(candidate);
                    if p.exists() {
                        return Some(p);
                    }
                }
                None
            });

        let mut config = match path {
            Some(p) => Self::from_file(&p)?,
            None => Self::default(),
        };
        config.apply_env();
        if config.jwt.signing_key.trim().is_empty() {
            tracing::warn!(
                "jwt.signing-key is empty: falling back to the built-in demo key, replace it in production"
            );
            config.jwt.signing_key = DEFAULT_SIGNING_KEY.to_string();
        }
        if config.jwt.verifier_key.trim().is_empty() {
            config.jwt.verifier_key = DEFAULT_VERIFIER_KEY.to_string();
        }
        config.validate()?;
        Ok(config)
    }

    pub fn from_file(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("cannot read config {}: {e}", path.display()))?;
        serde_yaml::from_str(&raw).map_err(|e| format!("invalid config {}: {e}", path.display()))
    }

    /// Environment overrides; only values that are actually set are applied.
    pub fn apply_env(&mut self) {
        fn env(key: &str) -> Option<String> {
            std::env::var(key).ok().filter(|v| !v.is_empty())
        }
        if let Some(v) = env("DATABASE_URL") {
            self.database.url = v;
        }
        if let Some(v) = env("REDIS_URL") {
            self.redis.url = v;
        }
        if let Some(v) = env("SERVER_HOST") {
            self.server.host = v;
        }
        if let Some(v) = env("SERVER_PORT").and_then(|v| v.parse().ok()) {
            self.server.port = v;
        }
        if let Some(v) = env("AUTH_PUBLIC_URL") {
            self.server.public_url = v;
        }
        if let Some(v) = env("JWT_SIGNING_KEY") {
            if let Some(key) = read_or_value(&v) {
                self.jwt.signing_key = key;
            }
        }
        if let Some(v) = env("JWT_VERIFIER_KEY") {
            if let Some(key) = read_or_value(&v) {
                self.jwt.verifier_key = key;
            }
        }
        if let Some(v) = env("OIDC_ISSUER") {
            self.oidc.issuer = v;
        }
        if let Some(v) = env("OIDC_AUTHORIZE_ENDPOINT") {
            self.oidc.authorize_endpoint = v;
        }
        if let Some(v) = env("CAPTCHA_ENABLED") {
            self.auth.captcha.enabled = parse_bool(&v);
        }
        if let Some(v) = env("RECAPTCHA_SECRET") {
            self.auth.captcha.recaptcha.secret = v;
        }
        if let Some(v) = env("STORAGE_TYPE") {
            self.auth.storage.r#type = v;
        }
        if let Some(v) = env("STORAGE_PREFIX") {
            self.auth.storage.prefix = v;
        }
        if let Some(v) = env("STORAGE_BASE_URL") {
            self.auth.storage.base_url = v;
        }
        if let Some(v) = env("SMTP_HOST") {
            self.auth.smtp.host = v;
        }
        if let Some(v) = env("SMTP_PORT").and_then(|v| v.parse().ok()) {
            self.auth.smtp.port = v;
        }
        if let Some(v) = env("SMTP_USER") {
            self.auth.smtp.user = v;
        }
        if let Some(v) = env("SMTP_PASS") {
            self.auth.smtp.pass = v;
        }
        if let Some(v) = env("SMTP_FROM") {
            self.auth.smtp.from = v;
        }
        if let Some(v) = env("RUST_LOG") {
            self.log.level = v;
        }
    }

    fn validate(&self) -> Result<(), String> {
        if self.jwt.signing_key.trim().is_empty() && self.jwt.verifier_key.trim().is_empty() {
            return Err("jwt.signing-key or jwt.verifier-key must be configured".into());
        }
        if self.database.url.trim().is_empty() {
            return Err("database.url must be configured".into());
        }
        Ok(())
    }
}

/// Env values may either contain the PEM itself or a path prefixed with `@`/`file:`.
fn read_or_value(v: &str) -> Option<String> {
    let path = v.strip_prefix('@').or_else(|| v.strip_prefix("file:"));
    match path {
        Some(p) => std::fs::read_to_string(p).ok(),
        None => Some(v.replace("\\n", "\n")),
    }
}

fn parse_bool(v: &str) -> bool {
    matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on")
}