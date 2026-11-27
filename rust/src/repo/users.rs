//! PostgreSQL access for users, roles of users and user search.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};

use crate::error::{ApiError, Result};
use crate::models::{PublicUser, QueryResults, User, UserRole};

#[derive(Debug, Clone, FromRow)]
pub struct UserRow {
    pub uid: i64,
    pub username: String,
    pub password: String,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub nickname: String,
    pub gender: i32,
    pub account_expired_at: Option<DateTime<Utc>>,
    pub credentials_expired_at: Option<DateTime<Utc>>,
    pub unlocked_at: Option<DateTime<Utc>>,
    pub enabled: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

const USER_COLUMNS: &str = "uid, username, password, phone, email, nickname, gender, \
     account_expired_at, credentials_expired_at, unlocked_at, enabled, created_at, updated_at";

/// Translate the legacy `order` syntax (`col`, `-col`) into a safe SQL fragment.
pub fn order_clause(order: &[String], allowed: &[(&str, &str)]) -> String {
    let mut parts = Vec::new();
    for item in order {
        let (name, desc) = match item.strip_prefix('-') {
            Some(rest) => (rest, true),
            None => (item.as_str(), false),
        };
        if let Some((_, column)) = allowed.iter().find(|(key, _)| *key == name) {
            parts.push(format!("{column} {}", if desc { "DESC" } else { "ASC" }));
        }
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!(" ORDER BY {}", parts.join(", "))
    }
}

pub async fn row_by_uid(db: &PgPool, uid: i64) -> Result<Option<UserRow>> {
    let sql = format!("SELECT {USER_COLUMNS} FROM users WHERE uid = $1 LIMIT 1");
    Ok(sqlx::query_as::<_, UserRow>(&sql)
        .bind(uid)
        .fetch_optional(db)
        .await?)
}

pub async fn row_by_account(db: &PgPool, account: &str) -> Result<Option<UserRow>> {
    let sql = format!(
        "SELECT {USER_COLUMNS} FROM users WHERE username = $1 OR email = $1 OR phone = $1 LIMIT 1"
    );
    Ok(sqlx::query_as::<_, UserRow>(&sql)
        .bind(account)
        .fetch_optional(db)
        .await?)
}

pub async fn row_by_username(db: &PgPool, username: &str) -> Result<Option<UserRow>> {
    let sql = format!("SELECT {USER_COLUMNS} FROM users WHERE username = $1 LIMIT 1");
    Ok(sqlx::query_as::<_, UserRow>(&sql)
        .bind(username)
        .fetch_optional(db)
        .await?)
}

/// Roles of a user inside one client, including the authorities of each role.
pub async fn roles_of(db: &PgPool, uid: i64, cid: &str) -> Result<Vec<UserRole>> {
    #[derive(FromRow)]
    struct RoleRow {
        rid: i64,
        role_name: String,
        role_description: Option<String>,
        expired_at: Option<DateTime<Utc>>,
    }

    let rows: Vec<RoleRow> = sqlx::query_as(
        "SELECT r.rid, r.role_name, r.role_description, ur.expired_at \
         FROM user_role ur JOIN roles r ON ur.rid = r.rid \
         WHERE ur.uid = $1 AND r.cid = $2 ORDER BY r.rid",
    )
    .bind(uid)
    .bind(cid)
    .fetch_all(db)
    .await?;

    if rows.is_empty() {
        return Ok(Vec::new());
    }

    let rids: Vec<i64> = rows.iter().map(|r| r.rid).collect();
    #[derive(FromRow)]
    struct AuthorityRow {
        rid: i64,
        authority_name: String,
    }
    let authorities: Vec<AuthorityRow> = sqlx::query_as(
        "SELECT ra.rid, a.authority_name FROM role_authority ra \
         JOIN authorities a ON a.aid = ra.aid WHERE ra.rid = ANY($1)",
    )
    .bind(&rids)
    .fetch_all(db)
    .await?;

    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        let mut role = UserRole {
            rid: Some(row.rid),
            role_name: Some(row.role_name),
            role_description: row.role_description,
            expired_at: row.expired_at,
            expired: None,
            authorities: Vec::new(),
        };
        role.expired = Some(role.is_expired());
        role.authorities = authorities
            .iter()
            .filter(|a| a.rid == row.rid)
            .map(|a| a.authority_name.clone())
            .collect();
        result.push(role);
    }
    Ok(result)
}

fn to_model(row: UserRow, roles: Vec<UserRole>) -> User {
    let now = Utc::now();
    let authorities = User::collect_authorities(&roles);
    User {
        uid: Some(row.uid),
        username: Some(row.username),
        nickname: Some(row.nickname),
        email: row.email,
        phone: row.phone,
        avatar: None,
        gender: Some(row.gender),
        enabled: Some(row.enabled),
        created_at: Some(row.created_at),
        updated_at: Some(row.updated_at),
        account_expired_at: row.account_expired_at,
        credentials_expired_at: row.credentials_expired_at,
        unlocked_at: row.unlocked_at,
        roles: Some(roles),
        authorities: Some(authorities),
        account_non_expired: Some(row.account_expired_at.map(|t| t > now).unwrap_or(true)),
        credentials_non_expired: Some(row.credentials_expired_at.map(|t| t > now).unwrap_or(true)),
        account_non_locked: Some(row.unlocked_at.map(|t| t <= now).unwrap_or(true)),
    }
}

fn to_public(row: &UserRow) -> PublicUser {
    let now = Utc::now();
    PublicUser {
        uid: Some(row.uid),
        username: Some(row.username.clone()),
        nickname: Some(row.nickname.clone()),
        avatar: None,
        gender: Some(row.gender),
        enabled: Some(row.enabled),
        created_at: Some(row.created_at),
        unlocked_at: row.unlocked_at,
        account_non_expired: Some(row.account_expired_at.map(|t| t > now).unwrap_or(true)),
        account_non_locked: Some(row.unlocked_at.map(|t| t <= now).unwrap_or(true)),
        credentials_non_expired: Some(
            row.credentials_expired_at.map(|t| t > now).unwrap_or(true),
        ),
    }
}

/// Full user with the roles of the `default` client (legacy `loadUserByUsername`).
pub async fn load_by_username(db: &PgPool, username: &str) -> Result<Option<User>> {
    let Some(row) = row_by_username(db, username).await? else {
        return Ok(None);
    };
    let roles = roles_of(db, row.uid, "default").await?;
    Ok(Some(to_model(row, roles)))
}

pub async fn load_by_uid(db: &PgPool, uid: i64) -> Result<Option<User>> {
    let Some(row) = row_by_uid(db, uid).await? else {
        return Ok(None);
    };
    let roles = roles_of(db, row.uid, "default").await?;
    Ok(Some(to_model(row, roles)))
}

pub async fn load_by_uid_with_client(db: &PgPool, uid: i64, cid: &str) -> Result<Option<User>> {
    let Some(row) = row_by_uid(db, uid).await? else {
        return Ok(None);
    };
    let roles = roles_of(db, row.uid, cid).await?;
    Ok(Some(to_model(row, roles)))
}

pub async fn load_public(db: &PgPool, uid: i64) -> Result<Option<PublicUser>> {
    Ok(row_by_uid(db, uid).await?.as_ref().map(to_public))
}

pub async fn load_public_many(db: &PgPool, uids: &[i64]) -> Result<Vec<PublicUser>> {
    if uids.is_empty() {
        return Ok(Vec::new());
    }
    let sql = format!("SELECT {USER_COLUMNS} FROM users WHERE uid = ANY($1)");
    let rows: Vec<UserRow> = sqlx::query_as(&sql).bind(uids).fetch_all(db).await?;
    Ok(rows.iter().map(to_public).collect())
}

pub async fn load_many(db: &PgPool, uids: &[i64]) -> Result<Vec<User>> {
    if uids.is_empty() {
        return Ok(Vec::new());
    }
    let sql = format!("SELECT {USER_COLUMNS} FROM users WHERE uid = ANY($1)");
    let rows: Vec<UserRow> = sqlx::query_as(&sql).bind(uids).fetch_all(db).await?;
    let mut users = Vec::with_capacity(rows.len());
    for row in rows {
        let roles = roles_of(db, row.uid, "default").await?;
        users.push(to_model(row, roles));
    }
    Ok(users)
}

const USER_ORDER: &[(&str, &str)] = &[
    ("uid", "uid"),
    ("createdAt", "created_at"),
    ("updatedAt", "updated_at"),
    ("accountExpiredAt", "account_expired_at"),
    ("credentialsExpiredAt", "credentials_expired_at"),
    ("unlockedAt", "unlocked_at"),
];

pub async fn list(
    db: &PgPool,
    order: &[String],
    offset: Option<i32>,
    limit: Option<i32>,
) -> Result<QueryResults<User>> {
    let order_sql = order_clause(order, USER_ORDER);
    let sql = format!("SELECT {USER_COLUMNS} FROM users{order_sql} LIMIT $1 OFFSET $2");
    let rows: Vec<UserRow> = sqlx::query_as(&sql)
        .bind(limit.unwrap_or(10) as i64)
        .bind(offset.unwrap_or(0) as i64)
        .fetch_all(db)
        .await?;
    let count: i64 = sqlx::query_scalar("SELECT count(uid) FROM users")
        .fetch_one(db)
        .await?;
    let mut data = Vec::with_capacity(rows.len());
    for row in rows {
        let roles = roles_of(db, row.uid, "default").await?;
        data.push(to_model(row, roles));
    }
    Ok(QueryResults::new(data, count as i32))
}

pub async fn count(db: &PgPool) -> Result<i32> {
    let count: i64 = sqlx::query_scalar("SELECT count(uid) FROM users")
        .fetch_one(db)
        .await?;
    Ok(count as i32)
}

const KEYWORD_FILTER: &str = "(username ILIKE $1 OR coalesce(phone,'') ILIKE $1 \
     OR coalesce(email,'') ILIKE $1 OR nickname ILIKE $1)";

pub async fn count_search(db: &PgPool, keywords: &str) -> Result<i32> {
    let sql = format!("SELECT count(uid) FROM users WHERE {KEYWORD_FILTER}");
    let count: i64 = sqlx::query_scalar(&sql)
        .bind(format!("%{}%", keywords))
        .fetch_one(db)
        .await?;
    Ok(count as i32)
}

pub async fn search(
    db: &PgPool,
    keywords: &str,
    order: &[String],
    offset: Option<i32>,
    limit: Option<i32>,
) -> Result<QueryResults<User>> {
    let order_sql = order_clause(order, USER_ORDER);
    let sql = format!(
        "SELECT {USER_COLUMNS} FROM users WHERE {KEYWORD_FILTER}{order_sql} LIMIT $2 OFFSET $3"
    );
    let rows: Vec<UserRow> = sqlx::query_as(&sql)
        .bind(format!("%{}%", keywords))
        .bind(limit.unwrap_or(10) as i64)
        .bind(offset.unwrap_or(0) as i64)
        .fetch_all(db)
        .await?;
    let mut data = Vec::with_capacity(rows.len());
    for row in rows {
        let roles = roles_of(db, row.uid, "default").await?;
        data.push(to_model(row, roles));
    }
    Ok(QueryResults::new(data, count_search(db, keywords).await?))
}

pub async fn search_public(
    db: &PgPool,
    keywords: &str,
    order: &[String],
    offset: Option<i32>,
    limit: Option<i32>,
) -> Result<QueryResults<PublicUser>> {
    let order_sql = order_clause(order, USER_ORDER);
    let sql = format!(
        "SELECT {USER_COLUMNS} FROM users WHERE {KEYWORD_FILTER}{order_sql} LIMIT $2 OFFSET $3"
    );
    let rows: Vec<UserRow> = sqlx::query_as(&sql)
        .bind(format!("%{}%", keywords))
        .bind(limit.unwrap_or(10) as i64)
        .bind(offset.unwrap_or(0) as i64)
        .fetch_all(db)
        .await?;
    let data: Vec<PublicUser> = rows.iter().map(to_public).collect();
    Ok(QueryResults::new(data, count_search(db, keywords).await?))
}

#[allow(clippy::too_many_arguments)]
pub async fn insert(
    db: &PgPool,
    uid: i64,
    username: &str,
    password: &str,
    phone: Option<&str>,
    email: Option<&str>,
    nickname: &str,
    gender: i32,
    account_expired_at: Option<DateTime<Utc>>,
    credentials_expired_at: Option<DateTime<Utc>>,
    unlocked_at: Option<DateTime<Utc>>,
    enabled: bool,
) -> Result<bool> {
    let result = sqlx::query(
        "INSERT INTO users (uid, username, password, phone, email, nickname, gender, \
         account_expired_at, credentials_expired_at, unlocked_at, enabled) \
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
    )
    .bind(uid)
    .bind(username)
    .bind(password)
    .bind(phone)
    .bind(email)
    .bind(nickname)
    .bind(gender)
    .bind(account_expired_at)
    .bind(credentials_expired_at)
    .bind(unlocked_at)
    .bind(enabled)
    .execute(db)
    .await;
    match result {
        Ok(r) => Ok(r.rows_affected() > 0),
        Err(e) if crate::error::is_unique_violation(&e) => {
            Err(ApiError::new(crate::error::code::USER_EXISTS))
        }
        Err(e) => Err(e.into()),
    }
}

pub async fn update_password(db: &PgPool, uid: i64, password: &str) -> Result<bool> {
    let r = sqlx::query("UPDATE users SET password = $2 WHERE uid = $1")
        .bind(uid)
        .bind(password)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn update_password_by_email(db: &PgPool, email: &str, password: &str) -> Result<bool> {
    let r = sqlx::query("UPDATE users SET password = $2 WHERE email = $1")
        .bind(email)
        .bind(password)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn update_password_by_phone(db: &PgPool, phone: &str, password: &str) -> Result<bool> {
    let r = sqlx::query("UPDATE users SET password = $2 WHERE phone = $1")
        .bind(phone)
        .bind(password)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn update_nickname(db: &PgPool, uid: i64, nickname: &str) -> Result<bool> {
    let r = sqlx::query("UPDATE users SET nickname = $2 WHERE uid = $1")
        .bind(uid)
        .bind(nickname)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn update_gender(db: &PgPool, uid: i64, gender: i32) -> Result<bool> {
    let r = sqlx::query("UPDATE users SET gender = $2 WHERE uid = $1")
        .bind(uid)
        .bind(gender)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn update_email(db: &PgPool, uid: i64, email: &str) -> Result<bool> {
    let r = sqlx::query("UPDATE users SET email = $2 WHERE uid = $1")
        .bind(uid)
        .bind(email)
        .execute(db)
        .await;
    match r {
        Ok(r) => Ok(r.rows_affected() > 0),
        Err(e) if crate::error::is_unique_violation(&e) => {
            Err(ApiError::new(crate::error::code::EMAIL_EXISTS))
        }
        Err(e) => Err(e.into()),
    }
}

pub async fn update_phone(db: &PgPool, uid: i64, phone: &str) -> Result<bool> {
    let r = sqlx::query("UPDATE users SET phone = $2 WHERE uid = $1")
        .bind(uid)
        .bind(phone)
        .execute(db)
        .await;
    match r {
        Ok(r) => Ok(r.rows_affected() > 0),
        Err(e) if crate::error::is_unique_violation(&e) => {
            Err(ApiError::new(crate::error::code::PHONE_EXISTS))
        }
        Err(e) => Err(e.into()),
    }
}

pub async fn update_enabled(db: &PgPool, uids: &[i64], enabled: bool) -> Result<bool> {
    let r = sqlx::query("UPDATE users SET enabled = $2 WHERE uid = ANY($1)")
        .bind(uids)
        .bind(enabled)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn update_unlocked_at(
    db: &PgPool,
    uids: &[i64],
    unlocked_at: Option<DateTime<Utc>>,
) -> Result<bool> {
    let r = sqlx::query("UPDATE users SET unlocked_at = $2 WHERE uid = ANY($1)")
        .bind(uids)
        .bind(unlocked_at)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn update_account_expired_at(
    db: &PgPool,
    uids: &[i64],
    expired_at: Option<DateTime<Utc>>,
) -> Result<bool> {
    let r = sqlx::query("UPDATE users SET account_expired_at = $2 WHERE uid = ANY($1)")
        .bind(uids)
        .bind(expired_at)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn update_credentials_expired_at(
    db: &PgPool,
    uids: &[i64],
    expired_at: Option<DateTime<Utc>>,
) -> Result<bool> {
    let r = sqlx::query("UPDATE users SET credentials_expired_at = $2 WHERE uid = ANY($1)")
        .bind(uids)
        .bind(expired_at)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn delete_many(db: &PgPool, uids: &[i64]) -> Result<bool> {
    let r = sqlx::query("DELETE FROM users WHERE uid = ANY($1)")
        .bind(uids)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn exists_username(db: &PgPool, username: &str) -> Result<bool> {
    let found: Option<i64> = sqlx::query_scalar("SELECT uid FROM users WHERE username = $1 LIMIT 1")
        .bind(username)
        .fetch_optional(db)
        .await?;
    Ok(found.is_some())
}

pub async fn exists_email(db: &PgPool, email: &str) -> Result<bool> {
    let found: Option<i64> = sqlx::query_scalar("SELECT uid FROM users WHERE email = $1 LIMIT 1")
        .bind(email)
        .fetch_optional(db)
        .await?;
    Ok(found.is_some())
}

pub async fn exists_phone(db: &PgPool, phone: &str) -> Result<bool> {
    let found: Option<i64> = sqlx::query_scalar("SELECT uid FROM users WHERE phone = $1 LIMIT 1")
        .bind(phone)
        .fetch_optional(db)
        .await?;
    Ok(found.is_some())
}

/// Insert `(uid, rid, expired_at)` rows, resolving the role id by name inside a client.
pub async fn add_roles(
    db: &PgPool,
    uid: i64,
    cid: &str,
    roles: &[(Option<i64>, Option<String>, Option<DateTime<Utc>>)],
) -> Result<bool> {
    let mut affected = 0u64;
    for (rid, role_name, expired_at) in roles {
        let resolved: Option<i64> = if let Some(rid) = rid {
            sqlx::query_scalar("SELECT rid FROM roles WHERE rid = $1 AND cid = $2 LIMIT 1")
                .bind(rid)
                .bind(cid)
                .fetch_optional(db)
                .await?
        } else if let Some(name) = role_name {
            sqlx::query_scalar("SELECT rid FROM roles WHERE role_name = $1 AND cid = $2 LIMIT 1")
                .bind(name)
                .bind(cid)
                .fetch_optional(db)
                .await?
        } else {
            None
        };
        let Some(rid) = resolved else { continue };
        let r = sqlx::query(
            "INSERT INTO user_role (uid, rid, expired_at) VALUES ($1,$2,$3) \
             ON CONFLICT (uid, rid) DO UPDATE SET expired_at = EXCLUDED.expired_at",
        )
        .bind(uid)
        .bind(rid)
        .bind(expired_at)
        .execute(db)
        .await?;
        affected += r.rows_affected();
    }
    Ok(affected > 0)
}

pub async fn remove_roles(db: &PgPool, uid: i64, rids: &[i64]) -> Result<bool> {
    let r = sqlx::query("DELETE FROM user_role WHERE uid = $1 AND rid = ANY($2)")
        .bind(uid)
        .bind(rids)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}