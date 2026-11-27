//! v2 configuration.
//!
//! A single YAML file (`config.yaml`, path overridable with `AUTH_CONFIG`) plus environment
//! overrides for containers: DATABASE_URL, REDIS_URL, SERVER_HOST, SERVER_PORT, AUTH_PUBLIC_URL,
//! JWT_SIGNING_KEY, JWT_VERIFIER_KEY, OIDC_ISSUER, STORAGE_ROOT, RUST_LOG.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// Development key pair. Replace in production (`jwt.signing_key` / `jwt.verifier_key`).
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
    pub storage: StorageConfig,
    pub token: TokenConfig,
    pub mail: MailConfig,
    pub codes: CodeConfig,
    pub captcha: CaptchaConfig,
    pub rules: RuleConfig,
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
            storage: StorageConfig::default(),
            token: TokenConfig::default(),
            mail: MailConfig::default(),
            codes: CodeConfig::default(),
            captcha: CaptchaConfig::default(),
            rules: RuleConfig::default(),
            log: LogConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    /// External base URL, e.g. `https://accounts.example.com`. Empty = derive from the request.
    pub public_url: String,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".into(),
            port: 8080,
            public_url: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DatabaseConfig {
    pub url: String,
    pub max_connections: u32,
    pub min_connections: u32,
    pub migrate: bool,
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            url: "postgres://auth:auth@postgres:5432/auth_v2".into(),
            max_connections: 8,
            min_connections: 2,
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
            url: "redis://redis:6379/1".into(),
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
    /// Empty = derived from the request.
    pub issuer: String,
}

impl Default for OidcConfig {
    fn default() -> Self {
        Self { issuer: String::new() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StorageConfig {
    /// Directory holding uploaded files (avatars, logos).
    pub root: String,
    /// Signed/public base URL for uploaded files; empty = served by this server.
    pub public_url: String,
    pub max_size: usize,
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            root: "./data".into(),
            public_url: String::new(),
            max_size: 8 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TokenConfig {
    /// Access token lifetime in seconds (default 15 minutes).
    pub access_ttl: i64,
    /// Refresh token lifetime in seconds (default 30 days).
    pub refresh_ttl: i64,
    /// Authorization code lifetime in seconds.
    pub code_ttl: i64,
    /// Pending authorization (browser session) lifetime in seconds.
    pub authorize_ttl: i64,
    /// Rotate the refresh token on every use (OAuth 2.1 recommendation).
    pub rotate_refresh: bool,
}

impl Default for TokenConfig {
    fn default() -> Self {
        Self {
            access_ttl: 900,
            refresh_ttl: 2_592_000,
            code_ttl: 300,
            authorize_ttl: 900,
            rotate_refresh: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MailConfig {
    /// `log` writes messages to the server log (development), `smtp` actually sends them.
    pub mode: String,
    pub from: String,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_username: String,
    pub smtp_password: String,
    pub starttls: bool,
}

impl Default for MailConfig {
    fn default() -> Self {
        Self {
            mode: "log".into(),
            from: "Auth <no-reply@example.com>".into(),
            smtp_host: String::new(),
            smtp_port: 587,
            smtp_username: String::new(),
            smtp_password: String::new(),
            starttls: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CodeConfig {
    pub ttl: i64,
    /// Return verification codes in API responses (development only!).
    pub dev_expose: bool,
    /// How many codes may be requested per hour for the same address.
    pub per_hour: i64,
}

impl Default for CodeConfig {
    fn default() -> Self {
        Self { ttl: 900, dev_expose: false, per_hour: 5 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CaptchaConfig {
    /// Require a captcha on login and registration.
    pub enabled: bool,
    /// Captcha lifetime in seconds.
    pub ttl: i64,
}

impl Default for CaptchaConfig {
    fn default() -> Self {
        Self { enabled: false, ttl: 300 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RuleConfig {
    pub username: String,
    pub email: String,
    pub password: String,
    /// Allow new users to self-register.
    pub allow_registration: bool,
}

impl Default for RuleConfig {
    fn default() -> Self {
        Self {
            username: r"^[a-zA-Z][-_a-zA-Z0-9]{2,31}$".into(),
            email: r"^\S+@\S+$".into(),
            password: r"^.{8,72}$".into(),
            allow_registration: true,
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
        Self { level: "info".into() }
    }
}

impl Config {
    pub fn load() -> Result<Self, String> {
        let path = std::env::var("AUTH_CONFIG")
            .ok()
            .map(std::path::PathBuf::from)
            .or_else(|| {
                ["config.yaml", "/etc/auth/config.yaml"]
                    .iter()
                    .map(std::path::PathBuf::from)
                    .find(|p| p.exists())
            });
        let mut config = match path {
            Some(path) => Self::from_file(&path)?,
            None => Self::default(),
        };
        config.apply_env();
        if config.jwt.signing_key.trim().is_empty() {
            tracing::warn!("jwt.signing_key is empty: falling back to the built-in development key");
            config.jwt.signing_key = DEFAULT_SIGNING_KEY.to_string();
        }
        if config.jwt.verifier_key.trim().is_empty() {
            config.jwt.verifier_key = DEFAULT_VERIFIER_KEY.to_string();
        }
        Ok(config)
    }

    pub fn from_file(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        serde_yaml::from_str(&raw).map_err(|e| format!("invalid {}: {e}", path.display()))
    }

    pub fn apply_env(&mut self) {
        fn env(key: &str) -> Option<String> {
            std::env::var(key).ok().filter(|v| !v.is_empty())
        }
        if let Some(v) = env("DATABASE_URL") { self.database.url = v; }
        if let Some(v) = env("REDIS_URL") { self.redis.url = v; }
        if let Some(v) = env("SERVER_HOST") { self.server.host = v; }
        if let Some(v) = env("SERVER_PORT").and_then(|v| v.parse().ok()) { self.server.port = v; }
        if let Some(v) = env("AUTH_PUBLIC_URL") { self.server.public_url = v; }
        if let Some(v) = env("OIDC_ISSUER") { self.oidc.issuer = v; }
        if let Some(v) = env("JWT_SIGNING_KEY") { self.jwt.signing_key = read_or_value(&v); }
        if let Some(v) = env("JWT_VERIFIER_KEY") { self.jwt.verifier_key = read_or_value(&v); }
        if let Some(v) = env("STORAGE_ROOT") { self.storage.root = v; }
        if let Some(v) = env("RUST_LOG") { self.log.level = v; }
        if let Some(v) = env("AUTH_MAIL_MODE") { self.mail.mode = v; }
        if let Some(v) = env("AUTH_DEV_EXPOSE_CODES") { self.codes.dev_expose = v == "1" || v == "true"; }
        if let Some(v) = env("AUTH_CAPTCHA_ENABLED") { self.captcha.enabled = v == "1" || v == "true"; }
    }
}

/// `@/path/to/key.pem` or `file:/path` reads the value from disk, otherwise it is used as-is.
fn read_or_value(value: &str) -> String {
    match value.strip_prefix('@').or_else(|| value.strip_prefix("file:")) {
        Some(path) => std::fs::read_to_string(path).unwrap_or_else(|_| value.to_string()),
        None => value.replace("\\n", "\n"),
    }
}