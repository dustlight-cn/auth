//! Shared state.

use std::sync::Arc;

use sqlx::PgPool;

use crate::config::Config;
use crate::ids::IdGenerator;
use crate::jwt::Jwt;
use crate::mail::Mailer;
use crate::settings::Settings;
use crate::store::Store;

pub struct AppState {
    pub cfg: Arc<Config>,
    pub db: PgPool,
    pub store: Store,
    pub jwt: Jwt,
    pub mailer: Mailer,
    pub sms: crate::sms::SmsClient,
    /// Runtime settings, editable by platform administrators.
    pub settings: tokio::sync::RwLock<Settings>,
    pub ids: IdGenerator,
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
        let redis = crate::store::connect(&cfg.redis.url)
            .await
            .map_err(|e| format!("cannot connect to redis: {e}"))?;
        let jwt = Jwt::new(&cfg.jwt.signing_key, &cfg.jwt.verifier_key)
            .map_err(|e| format!("cannot initialise jwt keys: {e}"))?;
        let ids = IdGenerator::new(None, None, None, "0123456789", 6);
        let mailer = Mailer::new(cfg.mail.clone());
        let sms = crate::sms::SmsClient::new(cfg.sms.clone());
        let settings = Settings::load(&pool, &cfg).await;
        Ok(Arc::new(Self {
            cfg: Arc::new(cfg),
            db: pool,
            store: Store::new(redis),
            jwt,
            mailer,
            sms,
            settings: tokio::sync::RwLock::new(settings),
            ids,
            started_at: chrono::Utc::now().timestamp_millis(),
        }))
    }

    /// Public base URL of this deployment: configured value or derived from the request.
    pub fn base_url(
        &self,
        forwarded_scheme: Option<&str>,
        forwarded_host: Option<&str>,
        host: Option<&str>,
    ) -> String {
        if !self.cfg.server.public_url.trim().is_empty() {
            return self.cfg.server.public_url.trim_end_matches('/').to_string();
        }
        let scheme = forwarded_scheme.unwrap_or("http");
        let host = forwarded_host.or(host).unwrap_or("localhost");
        format!("{scheme}://{host}")
    }
}
