//! PostgreSQL access for applications (`clients`) and their relations.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};

use crate::error::{ApiError, Result, code};
use crate::models::{Client, ClientScope, GrantType, PublicUser, QueryResults, Scope, User};
use crate::repo::users;

#[derive(Debug, Clone, FromRow)]
pub struct ClientRow {
    pub cid: String,
    pub uid: i64,
    pub secret: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub redirect_uri: Option<String>,
    pub access_token_validity: Option<i32>,
    pub refresh_token_validity: Option<i32>,
    pub additional_information: Option<String>,
    pub status: Option<i32>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

const CLIENT_COLUMNS: &str = "cid, uid, secret, name, description, redirect_uri, \
     access_token_validity, refresh_token_validity, additional_information, status, \
     created_at, updated_at";

pub fn split_redirect(redirect_uri: Option<&str>) -> Vec<String> {
    redirect_uri
        .map(|value| {
            value
                .split(',')
                .map(|item| item.trim().to_string())
                .filter(|item| !item.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

pub async fn row(db: &PgPool, cid: &str) -> Result<Option<ClientRow>> {
    let sql = format!("SELECT {CLIENT_COLUMNS} FROM clients WHERE cid = $1 LIMIT 1");
    Ok(sqlx::query_as::<_, ClientRow>(&sql)
        .bind(cid)
        .fetch_optional(db)
        .await?)
}

pub async fn scopes_of(db: &PgPool, cid: &str) -> Result<Vec<ClientScope>> {
    let rows: Vec<(i64, String, Option<String>, Option<String>, Option<bool>)> = sqlx::query_as(
        "SELECT s.sid, s.name, s.subtitle, s.description, cs.auto_approve \
         FROM client_scope cs JOIN scopes s ON s.sid = cs.sid \
         WHERE cs.cid = $1 ORDER BY s.sid",
    )
    .bind(cid)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(sid, name, subtitle, description, auto_approve)| ClientScope {
            sid: Some(sid),
            name: Some(name),
            subtitle,
            description,
            auto_approve,
        })
        .collect())
}

pub async fn authority_names(db: &PgPool, cid: &str) -> Result<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT a.authority_name FROM client_authority ca \
         JOIN authorities a ON a.aid = ca.aid WHERE ca.cid = $1 ORDER BY a.aid",
    )
    .bind(cid)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(name,)| name).collect())
}

pub async fn grant_types_of(db: &PgPool, cid: &str) -> Result<Vec<GrantType>> {
    let rows: Vec<(i64, String, Option<String>)> = sqlx::query_as(
        "SELECT t.tid, t.name, t.description FROM client_grant_types ct \
         JOIN grant_types t ON t.tid = ct.tid WHERE ct.cid = $1 ORDER BY t.tid",
    )
    .bind(cid)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(tid, name, description)| GrantType {
            tid: Some(tid),
            name: Some(name),
            description,
            ..Default::default()
        })
        .collect())
}

pub async fn member_ids(db: &PgPool, cid: &str) -> Result<Vec<i64>> {
    let rows: Vec<(i64,)> =
        sqlx::query_as("SELECT uid FROM client_members WHERE cid = $1 ORDER BY uid")
            .bind(cid)
            .fetch_all(db)
            .await?;
    Ok(rows.into_iter().map(|(uid,)| uid).collect())
}

pub async fn resource_ids(db: &PgPool, cid: &str) -> Result<Vec<String>> {
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT rid FROM client_resource WHERE cid = $1 ORDER BY rid")
            .bind(cid)
            .fetch_all(db)
            .await?;
    Ok(rows.into_iter().map(|(rid,)| rid).collect())
}

fn parse_extra(raw: Option<&str>) -> Option<serde_json::Map<String, serde_json::Value>> {
    let raw = raw?;
    serde_json::from_str::<serde_json::Value>(raw)
        .ok()
        .and_then(|value| value.as_object().cloned())
}

/// Build the API model (relations included) from a row.
pub async fn model_from_row(db: &PgPool, row: ClientRow) -> Result<Client> {
    let scopes = scopes_of(db, &row.cid).await?;
    let authorities = authority_names(db, &row.cid).await?;
    let grant_types = grant_types_of(db, &row.cid).await?;
    let members = member_ids(db, &row.cid).await?;
    let resources = resource_ids(db, &row.cid).await?;
    Ok(Client {
        uid: Some(row.uid),
        cid: Some(row.cid.clone()),
        name: Some(row.name),
        description: row.description,
        logo: None,
        status: row.status,
        members: Some(members),
        scopes: Some(scopes),
        authorities: Some(authorities),
        resources: Some(resources),
        redirect_uri: Some(split_redirect(row.redirect_uri.as_deref())),
        grant_types: Some(grant_types.into_iter().map(|t| t.name_str().to_string()).collect()),
        access_token_validity: row.access_token_validity,
        refresh_token_validity: row.refresh_token_validity,
        extra: parse_extra(row.additional_information.as_deref()),
        created_at: Some(row.created_at),
        updated_at: Some(row.updated_at),
    })
}

pub async fn load(db: &PgPool, cid: &str) -> Result<Option<Client>> {
    match row(db, cid).await? {
        Some(row) => Ok(Some(model_from_row(db, row).await?)),
        None => Ok(None),
    }
}

pub async fn load_or_err(db: &PgPool, cid: &str) -> Result<Client> {
    load(db, cid).await?.ok_or_else(|| ApiError::new(code::CLIENT_NOT_FOUND))
}

pub async fn load_or_err_without_secret(db: &PgPool, cid: &str) -> Result<Client> {
    load_or_err(db, cid).await
}

const CLIENT_ORDER: &[(&str, &str)] = &[
    ("uid", "uid"),
    ("cid", "cid"),
    ("createdAt", "created_at"),
    ("name", "name"),
    ("updatedAt", "updated_at"),
    ("accessTokenValidity", "access_token_validity"),
    ("refreshTokenValidity", "refresh_token_validity"),
    ("status", "status"),
];

pub async fn list(
    db: &PgPool,
    order: &[String],
    offset: Option<i32>,
    limit: Option<i32>,
) -> Result<QueryResults<Client>> {
    let order_sql = users::order_clause(order, CLIENT_ORDER);
    let sql = format!("SELECT {CLIENT_COLUMNS} FROM clients{order_sql} LIMIT $1 OFFSET $2");
    let rows: Vec<ClientRow> = sqlx::query_as(&sql)
        .bind(limit.unwrap_or(10) as i64)
        .bind(offset.unwrap_or(0) as i64)
        .fetch_all(db)
        .await?;
    let count: i64 = sqlx::query_scalar("SELECT count(cid) FROM clients")
        .fetch_one(db)
        .await?;
    let mut data = Vec::with_capacity(rows.len());
    for row in rows {
        data.push(model_from_row(db, row).await?);
    }
    Ok(QueryResults::new(data, count as i32))
}

const KEYWORD_FILTER: &str = "(name ILIKE $1 OR coalesce(description,'') ILIKE $1 \
     OR coalesce(redirect_uri,'') ILIKE $1 OR cid ILIKE $1)";

pub async fn count_search(db: &PgPool, keywords: &str) -> Result<i32> {
    let sql = format!("SELECT count(cid) FROM clients WHERE {KEYWORD_FILTER}");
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
) -> Result<QueryResults<Client>> {
    let order_sql = users::order_clause(order, CLIENT_ORDER);
    let sql = format!(
        "SELECT {CLIENT_COLUMNS} FROM clients WHERE {KEYWORD_FILTER}{order_sql} LIMIT $2 OFFSET $3"
    );
    let rows: Vec<ClientRow> = sqlx::query_as(&sql)
        .bind(format!("%{}%", keywords))
        .bind(limit.unwrap_or(10) as i64)
        .bind(offset.unwrap_or(0) as i64)
        .fetch_all(db)
        .await?;
    let mut data = Vec::with_capacity(rows.len());
    for row in rows {
        data.push(model_from_row(db, row).await?);
    }
    Ok(QueryResults::new(data, count_search(db, keywords).await?))
}

pub async fn list_by_user(
    db: &PgPool,
    uid: i64,
    order: &[String],
    offset: Option<i32>,
    limit: Option<i32>,
) -> Result<QueryResults<Client>> {
    let order_sql = users::order_clause(order, CLIENT_ORDER);
    let sql = format!(
        "SELECT {CLIENT_COLUMNS} FROM clients WHERE uid = $1{order_sql} LIMIT $2 OFFSET $3"
    );
    let rows: Vec<ClientRow> = sqlx::query_as(&sql)
        .bind(uid)
        .bind(limit.unwrap_or(10) as i64)
        .bind(offset.unwrap_or(0) as i64)
        .fetch_all(db)
        .await?;
    let count: i64 = sqlx::query_scalar("SELECT count(cid) FROM clients WHERE uid = $1")
        .bind(uid)
        .fetch_one(db)
        .await?;
    let mut data = Vec::with_capacity(rows.len());
    for row in rows {
        data.push(model_from_row(db, row).await?);
    }
    Ok(QueryResults::new(data, count as i32))
}

pub async fn count_search_by_user(db: &PgPool, uid: i64, keywords: &str) -> Result<i32> {
    let sql = format!("SELECT count(cid) FROM clients WHERE uid = $2 AND {KEYWORD_FILTER}");
    let count: i64 = sqlx::query_scalar(&sql)
        .bind(format!("%{}%", keywords))
        .bind(uid)
        .fetch_one(db)
        .await?;
    Ok(count as i32)
}

pub async fn search_by_user(
    db: &PgPool,
    uid: i64,
    keywords: &str,
    order: &[String],
    offset: Option<i32>,
    limit: Option<i32>,
) -> Result<QueryResults<Client>> {
    let order_sql = users::order_clause(order, CLIENT_ORDER);
    let sql = format!(
        "SELECT {CLIENT_COLUMNS} FROM clients WHERE uid = $1 AND {KEYWORD_FILTER}{order_sql} LIMIT $2 OFFSET $3"
    );
    let rows: Vec<ClientRow> = sqlx::query_as(&sql)
        .bind(uid)
        .bind(format!("%{}%", keywords))
        .bind(limit.unwrap_or(10) as i64)
        .bind(offset.unwrap_or(0) as i64)
        .fetch_all(db)
        .await?;
    let mut data = Vec::with_capacity(rows.len());
    for row in rows {
        data.push(model_from_row(db, row).await?);
    }
    Ok(QueryResults::new(
        data,
        count_search_by_user(db, uid, keywords).await?,
    ))
}

#[allow(clippy::too_many_arguments)]
pub async fn insert(
    db: &PgPool,
    cid: &str,
    uid: i64,
    secret: Option<&str>,
    name: &str,
    description: &str,
    redirect_uri: &str,
    access_token_validity: Option<i32>,
    refresh_token_validity: Option<i32>,
    additional_information: Option<&str>,
    status: i32,
) -> Result<bool> {
    let result = sqlx::query(
        "INSERT INTO clients (cid, uid, secret, name, description, redirect_uri, \
         access_token_validity, refresh_token_validity, additional_information, status) \
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
    )
    .bind(cid)
    .bind(uid)
    .bind(secret)
    .bind(name)
    .bind(description)
    .bind(redirect_uri)
    .bind(access_token_validity)
    .bind(refresh_token_validity)
    .bind(additional_information)
    .bind(status)
    .execute(db)
    .await;
    match result {
        Ok(r) => Ok(r.rows_affected() > 0),
        Err(e) if crate::error::is_unique_violation(&e) => {
            Err(ApiError::new(code::CLIENT_EXISTS))
        }
        Err(e) if crate::error::is_foreign_key_violation(&e) => {
            Err(ApiError::new(code::USER_NOT_FOUND))
        }
        Err(e) => Err(e.into()),
    }
}

pub async fn update_secret(db: &PgPool, cid: &str, secret: &str) -> Result<bool> {
    let r = sqlx::query("UPDATE clients SET secret = $2 WHERE cid = $1")
        .bind(cid)
        .bind(secret)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn update_name(db: &PgPool, cid: &str, name: &str) -> Result<bool> {
    let r = sqlx::query("UPDATE clients SET name = $2 WHERE cid = $1")
        .bind(cid)
        .bind(name)
        .execute(db)
        .await;
    match r {
        Ok(r) => Ok(r.rows_affected() > 0),
        Err(e) if crate::error::is_unique_violation(&e) => {
            Err(ApiError::new(code::CLIENT_EXISTS))
        }
        Err(e) => Err(e.into()),
    }
}

pub async fn update_description(db: &PgPool, cid: &str, description: &str) -> Result<bool> {
    let r = sqlx::query("UPDATE clients SET description = $2 WHERE cid = $1")
        .bind(cid)
        .bind(description)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn update_redirect_uri(db: &PgPool, cid: &str, redirect_uri: &str) -> Result<bool> {
    let r = sqlx::query("UPDATE clients SET redirect_uri = $2 WHERE cid = $1")
        .bind(cid)
        .bind(redirect_uri)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn update_status(db: &PgPool, cid: &str, status: i32) -> Result<bool> {
    let r = sqlx::query("UPDATE clients SET status = $2 WHERE cid = $1")
        .bind(cid)
        .bind(status)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn update_access_token_validity(db: &PgPool, cid: &str, validity: i32) -> Result<bool> {
    let r = sqlx::query("UPDATE clients SET access_token_validity = $2 WHERE cid = $1")
        .bind(cid)
        .bind(validity)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn update_refresh_token_validity(db: &PgPool, cid: &str, validity: i32) -> Result<bool> {
    let r = sqlx::query("UPDATE clients SET refresh_token_validity = $2 WHERE cid = $1")
        .bind(cid)
        .bind(validity)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn delete_many(db: &PgPool, cids: &[String]) -> Result<bool> {
    let r = sqlx::query("DELETE FROM clients WHERE cid = ANY($1)")
        .bind(cids)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn delete_user_clients(db: &PgPool, uid: i64, cids: &[String]) -> Result<bool> {
    let r = sqlx::query("DELETE FROM clients WHERE uid = $1 AND cid = ANY($2)")
        .bind(uid)
        .bind(cids)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn add_scopes(db: &PgPool, cid: &str, sids: &[i64], auto_approve: bool) -> Result<bool> {
    let r = sqlx::query(
        "INSERT INTO client_scope (cid, sid, auto_approve) \
         SELECT $1, sid, $3 FROM unnest($2::bigint[]) AS sid ON CONFLICT DO NOTHING",
    )
    .bind(cid)
    .bind(sids)
    .bind(auto_approve)
    .execute(db)
    .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn remove_scopes(db: &PgPool, cid: &str, sids: &[i64]) -> Result<bool> {
    let r = sqlx::query("DELETE FROM client_scope WHERE cid = $1 AND sid = ANY($2)")
        .bind(cid)
        .bind(sids)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn add_grant_types(db: &PgPool, cid: &str, tids: &[i64]) -> Result<bool> {
    let r = sqlx::query(
        "INSERT INTO client_grant_types (cid, tid) \
         SELECT $1, tid FROM unnest($2::bigint[]) AS tid ON CONFLICT DO NOTHING",
    )
    .bind(cid)
    .bind(tids)
    .execute(db)
    .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn remove_grant_types(db: &PgPool, cid: &str, tids: &[i64]) -> Result<bool> {
    let r = sqlx::query("DELETE FROM client_grant_types WHERE cid = $1 AND tid = ANY($2)")
        .bind(cid)
        .bind(tids)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn add_authorities(db: &PgPool, cid: &str, aids: &[i64]) -> Result<bool> {
    let r = sqlx::query(
        "INSERT INTO client_authority (cid, aid) \
         SELECT $1, aid FROM unnest($2::bigint[]) AS aid ON CONFLICT DO NOTHING",
    )
    .bind(cid)
    .bind(aids)
    .execute(db)
    .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn remove_authorities(db: &PgPool, cid: &str, aids: &[i64]) -> Result<bool> {
    let r = sqlx::query("DELETE FROM client_authority WHERE cid = $1 AND aid = ANY($2)")
        .bind(cid)
        .bind(aids)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn add_members(db: &PgPool, cid: &str, uids: &[i64]) -> Result<bool> {
    let r = sqlx::query(
        "INSERT INTO client_members (cid, uid) \
         SELECT $1, uid FROM unnest($2::bigint[]) AS uid \
         ON CONFLICT DO NOTHING",
    )
    .bind(cid)
    .bind(uids)
    .execute(db)
    .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn remove_members(db: &PgPool, cid: &str, uids: &[i64]) -> Result<bool> {
    let r = sqlx::query("DELETE FROM client_members WHERE cid = $1 AND uid = ANY($2)")
        .bind(cid)
        .bind(uids)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn is_owner(db: &PgPool, cid: &str, uid: i64) -> Result<bool> {
    let found: Option<i64> = sqlx::query_scalar("SELECT 1::bigint FROM clients WHERE cid = $1 AND uid = $2")
        .bind(cid)
        .bind(uid)
        .fetch_optional(db)
        .await?;
    Ok(found.is_some())
}

pub async fn is_owner_or_member(db: &PgPool, cid: &str, uid: i64) -> Result<bool> {
    let found: Option<i64> = sqlx::query_scalar(
        "SELECT 1::bigint FROM clients WHERE cid = $1 AND uid = $2 \
         UNION SELECT 1::bigint FROM client_members WHERE cid = $1 AND uid = $2 LIMIT 1",
    )
    .bind(cid)
    .bind(uid)
    .fetch_optional(db)
    .await?;
    Ok(found.is_some())
}

pub async fn owner(db: &PgPool, cid: &str) -> Result<Option<User>> {
    let uid: Option<i64> = sqlx::query_scalar("SELECT uid FROM clients WHERE cid = $1")
        .bind(cid)
        .fetch_optional(db)
        .await?;
    match uid {
        Some(uid) => users::load_by_uid(db, uid).await,
        None => Ok(None),
    }
}

pub async fn owner_public(db: &PgPool, cid: &str) -> Result<Option<PublicUser>> {
    let uid: Option<i64> = sqlx::query_scalar("SELECT uid FROM clients WHERE cid = $1")
        .bind(cid)
        .fetch_optional(db)
        .await?;
    match uid {
        Some(uid) => users::load_public(db, uid).await,
        None => Ok(None),
    }
}

/// Scopes of a client as full `Scope` rows (used by `GET /v1/clients/{cid}/scopes`).
pub async fn scope_rows(db: &PgPool, cid: &str) -> Result<Vec<Scope>> {
    let rows: Vec<(i64, String, Option<String>, Option<String>, DateTime<Utc>, DateTime<Utc>)> =
        sqlx::query_as(
            "SELECT s.sid, s.name, s.subtitle, s.description, s.created_at, s.updated_at \
             FROM client_scope cs JOIN scopes s ON s.sid = cs.sid WHERE cs.cid = $1 ORDER BY s.sid",
        )
        .bind(cid)
        .fetch_all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(
            |(sid, name, subtitle, description, created_at, updated_at)| Scope {
                sid: Some(sid),
                name: Some(name),
                subtitle,
                description,
                created_at: Some(created_at),
                updated_at: Some(updated_at),
            },
        )
        .collect())
}