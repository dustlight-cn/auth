//! PostgreSQL connection pool and embedded migrations.

use sqlx::postgres::{PgPool, PgPoolOptions};
use std::time::Duration;

use crate::config::DatabaseConfig;

pub async fn connect(cfg: &DatabaseConfig) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(cfg.max_connections)
        .min_connections(cfg.min_connections)
        .acquire_timeout(Duration::from_secs(30))
        .connect(&cfg.url)
        .await
}

/// Run the embedded migrations (`migrations/*.sql`), equivalent to the legacy
/// `spring.datasource.initialization-mode: always` + `schema.sql` + `data.sql`.
pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(pool).await
}

/// Execute a statement and return the number of affected rows.
pub async fn exec<'e, E>(executor: E, sql: &str) -> Result<u64, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    sqlx::query(sql)
        .execute(executor)
        .await
        .map(|r| r.rows_affected())
}
