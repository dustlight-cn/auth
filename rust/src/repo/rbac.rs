//! PostgreSQL access for roles, authorities, scopes, grant types and the role/authority
//! relations.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};

use crate::error::Result;
use crate::models::{Authority, GrantType, Resource, Role, Scope, UserRole, UserRoleClient};

fn now() -> DateTime<Utc> {
    Utc::now()
}

// ---------------------------------------------------------------------------- roles

#[derive(FromRow)]
struct RoleRow {
    rid: i64,
    role_name: String,
    role_description: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<RoleRow> for Role {
    fn from(row: RoleRow) -> Self {
        Role {
            rid: Some(row.rid),
            role_name: Some(row.role_name),
            role_description: row.role_description,
            created_at: Some(row.created_at),
            updated_at: Some(row.updated_at),
        }
    }
}

const ROLE_COLUMNS: &str = "rid, role_name, role_description, created_at, updated_at";

pub async fn list_roles(db: &PgPool) -> Result<Vec<Role>> {
    let sql = format!("SELECT {ROLE_COLUMNS} FROM roles ORDER BY rid");
    let rows: Vec<RoleRow> = sqlx::query_as(&sql).fetch_all(db).await?;
    Ok(rows.into_iter().map(Role::from).collect())
}

pub async fn list_roles_by_client(db: &PgPool, cid: &str) -> Result<Vec<Role>> {
    let sql = format!("SELECT {ROLE_COLUMNS} FROM roles WHERE cid = $1 ORDER BY rid");
    let rows: Vec<RoleRow> = sqlx::query_as(&sql).bind(cid).fetch_all(db).await?;
    Ok(rows.into_iter().map(Role::from).collect())
}

pub async fn roles_by_ids(db: &PgPool, rids: &[i64]) -> Result<Vec<Role>> {
    if rids.is_empty() {
        return Ok(Vec::new());
    }
    let sql = format!("SELECT {ROLE_COLUMNS} FROM roles WHERE rid = ANY($1) ORDER BY rid");
    let rows: Vec<RoleRow> = sqlx::query_as(&sql).bind(rids).fetch_all(db).await?;
    Ok(rows.into_iter().map(Role::from).collect())
}

pub async fn role(db: &PgPool, rid: i64) -> Result<Option<Role>> {
    let sql = format!("SELECT {ROLE_COLUMNS} FROM roles WHERE rid = $1 LIMIT 1");
    let row: Option<RoleRow> = sqlx::query_as(&sql).bind(rid).fetch_optional(db).await?;
    Ok(row.map(Role::from))
}

/// MySQL `ON DUPLICATE KEY UPDATE` semantics for the composite unique key.
pub async fn upsert_roles(
    db: &PgPool,
    cid: &str,
    roles: &[(Option<i64>, Option<String>, Option<String>)],
) -> Result<()> {
    for (rid, name, description) in roles {
        let Some(rid) = rid else { continue };
        sqlx::query(
            "INSERT INTO roles (rid, role_name, role_description, cid) VALUES ($1,$2,$3,$4) \
             ON CONFLICT (rid) DO UPDATE SET role_name = EXCLUDED.role_name, \
             role_description = EXCLUDED.role_description, cid = EXCLUDED.cid",
        )
        .bind(rid)
        .bind(name.clone().unwrap_or_default())
        .bind(description.clone())
        .bind(cid)
        .execute(db)
        .await?;
    }
    Ok(())
}

pub async fn delete_roles(db: &PgPool, rids: &[i64], cid: Option<&str>) -> Result<bool> {
    let r = match cid {
        Some(cid) => {
            sqlx::query("DELETE FROM roles WHERE cid = $2 AND rid = ANY($1)")
                .bind(rids)
                .bind(cid)
                .execute(db)
                .await?
        }
        None => {
            sqlx::query("DELETE FROM roles WHERE rid = ANY($1)")
                .bind(rids)
                .execute(db)
                .await?
        }
    };
    Ok(r.rows_affected() > 0)
}

/// All roles of a user across clients, as `UserRole` (the runtime type of `GET /users/{uid}/roles`).
pub async fn user_roles(db: &PgPool, uid: i64) -> Result<Vec<UserRole>> {
    #[derive(FromRow)]
    struct Row {
        rid: i64,
        role_name: String,
        role_description: Option<String>,
        expired_at: Option<DateTime<Utc>>,
    }
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT r.rid, r.role_name, r.role_description, ur.expired_at \
         FROM user_role ur JOIN roles r ON ur.rid = r.rid WHERE ur.uid = $1 ORDER BY r.rid",
    )
    .bind(uid)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let mut role = UserRole {
                rid: Some(row.rid),
                role_name: Some(row.role_name),
                role_description: row.role_description,
                expired_at: row.expired_at,
                expired: None,
                authorities: Vec::new(),
            };
            role.expired = Some(role.is_expired());
            role
        })
        .collect())
}

pub async fn role_authority_names(db: &PgPool, rid: i64) -> Result<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT a.authority_name FROM role_authority ra \
         JOIN authorities a ON a.aid = ra.aid WHERE ra.rid = $1 ORDER BY a.aid",
    )
    .bind(rid)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(name,)| name).collect())
}

/// Only inserts pairs where both the role and the authorities belong to `cid`
/// (the legacy SQL used correlated sub-selects against `cid`).
pub async fn add_role_authorities(
    db: &PgPool,
    rid: i64,
    aids: &[i64],
    cid: &str,
) -> Result<bool> {
    let r = sqlx::query(
        "INSERT INTO role_authority (rid, aid) \
         SELECT r.rid, a.aid FROM roles r, authorities a \
         WHERE r.rid = $1 AND r.cid = $3 AND a.aid = ANY($2) AND a.cid = $3 \
         ON CONFLICT DO NOTHING",
    )
    .bind(rid)
    .bind(aids)
    .bind(cid)
    .execute(db)
    .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn remove_role_authorities(db: &PgPool, rid: i64, aids: &[i64]) -> Result<bool> {
    let r = sqlx::query("DELETE FROM role_authority WHERE rid = $1 AND aid = ANY($2)")
        .bind(rid)
        .bind(aids)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

// ---------------------------------------------------------------------------- authorities

#[derive(FromRow)]
struct AuthorityRow {
    aid: i64,
    authority_name: String,
    authority_description: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<AuthorityRow> for Authority {
    fn from(row: AuthorityRow) -> Self {
        Authority {
            aid: Some(row.aid),
            authority_name: Some(row.authority_name),
            authority_description: row.authority_description,
            created_at: Some(row.created_at),
            updated_at: Some(row.updated_at),
        }
    }
}

const AUTHORITY_COLUMNS: &str = "aid, authority_name, authority_description, created_at, updated_at";

pub async fn list_authorities(db: &PgPool, cid: &str) -> Result<Vec<Authority>> {
    let sql = format!("SELECT {AUTHORITY_COLUMNS} FROM authorities WHERE cid = $1 ORDER BY aid");
    let rows: Vec<AuthorityRow> = sqlx::query_as(&sql).bind(cid).fetch_all(db).await?;
    Ok(rows.into_iter().map(Authority::from).collect())
}

pub async fn authorities_by_ids(db: &PgPool, aids: &[i64]) -> Result<Vec<Authority>> {
    if aids.is_empty() {
        return Ok(Vec::new());
    }
    let sql = format!("SELECT {AUTHORITY_COLUMNS} FROM authorities WHERE aid = ANY($1) ORDER BY aid");
    let rows: Vec<AuthorityRow> = sqlx::query_as(&sql).bind(aids).fetch_all(db).await?;
    Ok(rows.into_iter().map(Authority::from).collect())
}

pub async fn upsert_authorities(
    db: &PgPool,
    cid: &str,
    list: &[(Option<i64>, Option<String>, Option<String>)],
) -> Result<()> {
    for (aid, name, description) in list {
        let Some(aid) = aid else { continue };
        sqlx::query(
            "INSERT INTO authorities (aid, authority_name, authority_description, cid) \
             VALUES ($1,$2,$3,$4) \
             ON CONFLICT (aid) DO UPDATE SET authority_name = EXCLUDED.authority_name, \
             authority_description = EXCLUDED.authority_description, cid = EXCLUDED.cid",
        )
        .bind(aid)
        .bind(name.clone().unwrap_or_default())
        .bind(description.clone())
        .bind(cid)
        .execute(db)
        .await?;
    }
    Ok(())
}

pub async fn delete_authorities(db: &PgPool, aids: &[i64], cid: Option<&str>) -> Result<bool> {
    let r = match cid {
        Some(cid) => {
            sqlx::query("DELETE FROM authorities WHERE cid = $2 AND aid = ANY($1)")
                .bind(aids)
                .bind(cid)
                .execute(db)
                .await?
        }
        None => {
            sqlx::query("DELETE FROM authorities WHERE aid = ANY($1)")
                .bind(aids)
                .execute(db)
                .await?
        }
    };
    Ok(r.rows_affected() > 0)
}

// ---------------------------------------------------------------------------- scopes

#[derive(FromRow)]
struct ScopeRow {
    sid: i64,
    name: String,
    subtitle: Option<String>,
    description: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<ScopeRow> for Scope {
    fn from(row: ScopeRow) -> Self {
        Scope {
            sid: Some(row.sid),
            name: Some(row.name),
            subtitle: row.subtitle,
            description: row.description,
            created_at: Some(row.created_at),
            updated_at: Some(row.updated_at),
        }
    }
}

const SCOPE_COLUMNS: &str = "sid, name, subtitle, description, created_at, updated_at";

pub async fn list_scopes(db: &PgPool) -> Result<Vec<Scope>> {
    let sql = format!("SELECT {SCOPE_COLUMNS} FROM scopes ORDER BY sid");
    let rows: Vec<ScopeRow> = sqlx::query_as(&sql).fetch_all(db).await?;
    Ok(rows.into_iter().map(Scope::from).collect())
}

pub async fn scopes_by_ids(db: &PgPool, sids: &[i64]) -> Result<Vec<Scope>> {
    if sids.is_empty() {
        return Ok(Vec::new());
    }
    let sql = format!("SELECT {SCOPE_COLUMNS} FROM scopes WHERE sid = ANY($1) ORDER BY sid");
    let rows: Vec<ScopeRow> = sqlx::query_as(&sql).bind(sids).fetch_all(db).await?;
    Ok(rows.into_iter().map(Scope::from).collect())
}

pub async fn upsert_scopes(
    db: &PgPool,
    list: &[(Option<i64>, Option<String>, Option<String>, Option<String>)],
) -> Result<()> {
    for (sid, name, subtitle, description) in list {
        let Some(sid) = sid else { continue };
        sqlx::query(
            "INSERT INTO scopes (sid, name, subtitle, description) VALUES ($1,$2,$3,$4) \
             ON CONFLICT (sid) DO UPDATE SET name = EXCLUDED.name, subtitle = EXCLUDED.subtitle, \
             description = EXCLUDED.description",
        )
        .bind(sid)
        .bind(name.clone().unwrap_or_default())
        .bind(subtitle.clone())
        .bind(description.clone())
        .execute(db)
        .await?;
    }
    Ok(())
}

pub async fn delete_scopes(db: &PgPool, sids: &[i64]) -> Result<bool> {
    let r = sqlx::query("DELETE FROM scopes WHERE sid = ANY($1)")
        .bind(sids)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

// ---------------------------------------------------------------------------- grant types

#[derive(FromRow)]
struct GrantTypeRow {
    tid: i64,
    name: String,
    description: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<GrantTypeRow> for GrantType {
    fn from(row: GrantTypeRow) -> Self {
        GrantType {
            tid: Some(row.tid),
            name: Some(row.name),
            description: row.description,
            created_at: Some(row.created_at),
            updated_at: Some(row.updated_at),
        }
    }
}

const GRANT_TYPE_COLUMNS: &str = "tid, name, description, created_at, updated_at";

pub async fn list_grant_types(db: &PgPool) -> Result<Vec<GrantType>> {
    let sql = format!("SELECT {GRANT_TYPE_COLUMNS} FROM grant_types ORDER BY tid");
    let rows: Vec<GrantTypeRow> = sqlx::query_as(&sql).fetch_all(db).await?;
    Ok(rows.into_iter().map(GrantType::from).collect())
}

pub async fn grant_types_by_ids(db: &PgPool, tids: &[i64]) -> Result<Vec<GrantType>> {
    if tids.is_empty() {
        return Ok(Vec::new());
    }
    let sql = format!("SELECT {GRANT_TYPE_COLUMNS} FROM grant_types WHERE tid = ANY($1) ORDER BY tid");
    let rows: Vec<GrantTypeRow> = sqlx::query_as(&sql).bind(tids).fetch_all(db).await?;
    Ok(rows.into_iter().map(GrantType::from).collect())
}

pub async fn upsert_grant_types(
    db: &PgPool,
    list: &[(Option<i64>, Option<String>, Option<String>)],
) -> Result<()> {
    for (tid, name, description) in list {
        let Some(tid) = tid else { continue };
        sqlx::query(
            "INSERT INTO grant_types (tid, name, description) VALUES ($1,$2,$3) \
             ON CONFLICT (tid) DO UPDATE SET name = EXCLUDED.name, description = EXCLUDED.description",
        )
        .bind(tid)
        .bind(name.clone().unwrap_or_default())
        .bind(description.clone())
        .execute(db)
        .await?;
    }
    Ok(())
}

pub async fn delete_grant_types(db: &PgPool, tids: &[i64]) -> Result<bool> {
    let r = sqlx::query("DELETE FROM grant_types WHERE tid = ANY($1)")
        .bind(tids)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

// ---------------------------------------------------------------------------- role clients

#[derive(FromRow)]
struct RoleClientRow {
    cid: String,
    name: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    uid: i64,
    count: i64,
}

async fn role_clients_from(
    db: &PgPool,
    rows: Vec<RoleClientRow>,
) -> Result<Vec<UserRoleClient>> {
    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        let members = crate::repo::clients::member_ids(db, &row.cid).await?;
        result.push(UserRoleClient {
            uid: Some(row.uid),
            cid: Some(row.cid),
            name: Some(row.name),
            description: None,
            logo: None,
            status: None,
            members: Some(members),
            scopes: None,
            count: Some(row.count as i32),
            created_at: Some(row.created_at),
            updated_at: Some(row.updated_at),
        });
    }
    Ok(result)
}

/// Clients the user holds roles in (`selectUserRoleClients`).
pub async fn user_role_clients(db: &PgPool, uid: i64) -> Result<Vec<UserRoleClient>> {
    let rows: Vec<RoleClientRow> = sqlx::query_as(
        "SELECT c.cid, c.name, c.created_at, c.updated_at, c.uid, COUNT(r.rid) AS count \
         FROM user_role ur JOIN roles r ON ur.rid = r.rid JOIN clients c ON c.cid = r.cid \
         WHERE ur.uid = $1 GROUP BY c.cid, c.name, c.created_at, c.updated_at, c.uid \
         ORDER BY c.cid",
    )
    .bind(uid)
    .fetch_all(db)
    .await?;
    role_clients_from(db, rows).await
}

/// Clients the user owns or is a member of (`selectManagedUserRoleClients`).
pub async fn managed_role_clients(db: &PgPool, uid: i64) -> Result<Vec<UserRoleClient>> {
    let rows: Vec<RoleClientRow> = sqlx::query_as(
        "SELECT c.cid, c.name, c.created_at, c.updated_at, c.uid, COUNT(r.rid) AS count \
         FROM clients c \
         JOIN (SELECT cid FROM clients WHERE uid = $1 \
               UNION SELECT cid FROM client_members WHERE uid = $1) AS m ON c.cid = m.cid \
         JOIN roles r ON r.cid = c.cid \
         GROUP BY c.cid, c.name, c.created_at, c.updated_at, c.uid ORDER BY c.cid",
    )
    .bind(uid)
    .fetch_all(db)
    .await?;
    role_clients_from(db, rows).await
}

/// Resources are only used by the resource-server flow; kept for API completeness.
pub async fn resources(db: &PgPool) -> Result<Vec<Resource>> {
    let rows: Vec<(String, DateTime<Utc>, DateTime<Utc>)> =
        sqlx::query_as("SELECT rid, created_at, updated_at FROM resources ORDER BY rid")
            .fetch_all(db)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(rid, created_at, updated_at)| Resource {
            name: Some(rid.clone()),
            rid: Some(rid),
            created_at: Some(created_at),
            updated_at: Some(updated_at),
        })
        .collect())
}