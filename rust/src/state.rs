//! Shared application state.

use std::sync::Arc;

use sqlx::PgPool;

use crate::config::Config;
use crate::error::ApiError;
use crate::ids::IdGenerator;
use crate::oauth::jwt::Jwt;
use crate::services::{Captcha, Mailer, SmsSender, Storage};
use crate::store::RedisStore;

pub struct AppState {
    pub cfg: Arc<Config>,
    pub db: PgPool,
    pub store: RedisStore,
    pub jwt: Arc<Jwt>,
    pub ids: Arc<IdGenerator>,
    pub http: reqwest::Client,
    pub storage: Arc<Storage>,
    pub mail: Arc<Mailer>,
    pub sms: Arc<SmsSender>,
    pub captcha: Arc<Captcha>,
    pub started_at: i64,
}

pub type SharedState = Arc<AppState>;

impl AppState {
    pub async fn build(cfg: Config) -> Result<Arc<Self>, String> {
        let pool = crate::db::connect(&cfg.database)
            .await
            .map_err(|e| format!("cannot connect to postgres: {e}"))?;
        if cfg.database.migrate {
            crate::db::migrate(&pool)
                .await
                .map_err(|e| format!("cannot run migrations: {e}"))?;
        }

        let redis_conn = crate::store::connect(&cfg.redis.url)
            .await
            .map_err(|e| format!("cannot connect to redis: {e}"))?;

        let jwt = Jwt::new(&cfg.jwt.signing_key, &cfg.jwt.verifier_key)
            .map_err(|e| format!("cannot initialise jwt keys: {e}"))?;

        let ids = Arc::new(IdGenerator::new(
            cfg.auth.snowflake.machine_id,
            cfg.auth.snowflake.data_center_id,
            cfg.auth.snowflake.start_timestamp,
            &cfg.auth.captcha.code.chars,
            cfg.auth.captcha.code.length,
        ));

        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .user_agent("auth-server/1.3")
            .build()
            .map_err(|e| format!("cannot build http client: {e}"))?;

        let storage = Arc::new(Storage::new(&cfg.auth.storage));
        let mail = Arc::new(Mailer::new(&cfg.auth.smtp));
        let sms = Arc::new(SmsSender::new(cfg.auth.sms.clone(), http.clone()));
        let store = RedisStore::new(redis_conn, cfg.auth.authorization_code.key_prefix.clone());
        let captcha = Arc::new(Captcha::new(
            cfg.auth.captcha.clone(),
            http.clone(),
            store.clone(),
            ids.clone(),
            mail.clone(),
            sms.clone(),
        ));

        Ok(Arc::new(Self {
            cfg: Arc::new(cfg),
            db: pool,
            store,
            jwt: Arc::new(jwt),
            ids,
            http,
            storage,
            mail,
            sms,
            captcha,
            started_at: crate::store::now_ms(),
        }))
    }

    /// Base URL used for issuer/endpoint discovery: configured value or the request origin.
    pub fn base_url(&self, forwarded_scheme: Option<&str>, forwarded_host: Option<&str>, host: Option<&str>) -> String {
        if !self.cfg.server.public_url.trim().is_empty() {
            return self.cfg.server.public_url.trim_end_matches('/').to_string();
        }
        let scheme = forwarded_scheme
            .map(|s| s.to_string())
            .unwrap_or_else(|| "http".to_string());
        let host = forwarded_host
            .or(host)
            .unwrap_or("localhost")
            .to_string();
        format!("{scheme}://{host}")
    }
}

impl AppState {
    pub fn oauth(&self) -> ApiError {
        ApiError::oauth("internal state error")
    }
}