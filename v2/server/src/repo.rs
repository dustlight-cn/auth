//! PostgreSQL access layer for v2.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};

use crate::error::{code, ApiError, Result};
use crate::models::{
    App, AppOwner, AppWithSecret, Grant, Group, GroupMember, GroupRef, MemberRole, OwnerType, User,
    UserRef,
};

// ------------------------------------------------------------------ users

#[derive(Debug, Clone, FromRow)]
pub struct UserRow {
    pub id: i64,
    pub username: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub password_hash: String,
    pub display_name: String,
    pub avatar_key: Option<String>,
    pub email_verified: bool,
    pub phone_verified: bool,
    pub status: i16,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

const USER_COLUMNS: &str = "id, username, email, phone, password_hash, display_name, avatar_key, \
     email_verified, phone_verified, status, created_at, updated_at";

impl UserRow {
    pub fn to_user(&self, groups: Option<Vec<GroupRef>>, is_platform_admin: bool) -> User {
        User {
            uid: Some(self.id),
            username: self.username.clone(),
            display_name: self.display_name.clone(),
            email: self.email.clone(),
            phone: self.phone.clone(),
            avatar: self
                .avatar_key
                .as_ref()
                .map(|_| format!("/v2/users/{}/avatar", self.id)),
            email_verified: self.email_verified,
            phone_verified: self.phone_verified,
            status: self.status,
            created_at: Some(self.created_at),
            updated_at: Some(self.updated_at),
            groups,
            is_platform_admin,
        }
    }

    pub fn to_ref(&self) -> UserRef {
        UserRef {
            uid: Some(self.id),
            username: self.username.clone(),
            display_name: self.display_name.clone(),
            avatar: self
                .avatar_key
                .as_ref()
                .map(|_| format!("/v2/users/{}/avatar", self.id)),
        }
    }
}

pub async fn user_by_id(db: &PgPool, id: i64) -> Result<Option<UserRow>> {
    let sql = format!("SELECT {USER_COLUMNS} FROM users WHERE id = $1");
    Ok(sqlx::query_as::<_, UserRow>(&sql)
        .bind(id)
        .fetch_optional(db)
        .await?)
}

pub async fn user_by_login(db: &PgPool, login: &str) -> Result<Option<UserRow>> {
    let sql = format!(
        "SELECT {USER_COLUMNS} FROM users          WHERE lower(username) = lower($1) OR lower(email) = lower($1) OR phone = $1 LIMIT 1"
    );
    Ok(sqlx::query_as::<_, UserRow>(&sql)
        .bind(login)
        .fetch_optional(db)
        .await?)
}

pub async fn user_by_username(db: &PgPool, username: &str) -> Result<Option<UserRow>> {
    let sql = format!("SELECT {USER_COLUMNS} FROM users WHERE lower(username) = lower($1)");
    Ok(sqlx::query_as::<_, UserRow>(&sql)
        .bind(username)
        .fetch_optional(db)
        .await?)
}

pub async fn user_by_email(db: &PgPool, email: &str) -> Result<Option<UserRow>> {
    let sql = format!("SELECT {USER_COLUMNS} FROM users WHERE lower(email) = lower($1)");
    Ok(sqlx::query_as::<_, UserRow>(&sql)
        .bind(email)
        .fetch_optional(db)
        .await?)
}

#[allow(clippy::too_many_arguments)]
pub async fn user_by_phone(db: &PgPool, phone: &str) -> Result<Option<UserRow>> {
    let sql = format!("SELECT {USER_COLUMNS} FROM users WHERE phone = $1");
    Ok(sqlx::query_as::<_, UserRow>(&sql)
        .bind(phone)
        .fetch_optional(db)
        .await?)
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_user(
    db: &PgPool,
    id: i64,
    username: &str,
    email: Option<&str>,
    password_hash: &str,
    display_name: &str,
) -> Result<UserRow> {
    let sql = format!(
        "INSERT INTO users (id, username, email, password_hash, display_name) VALUES ($1,$2,$3,$4,$5) \
         RETURNING {USER_COLUMNS}"
    );
    sqlx::query_as::<_, UserRow>(&sql)
        .bind(id)
        .bind(username)
        .bind(email)
        .bind(password_hash)
        .bind(display_name)
        .fetch_one(db)
        .await
        .map_err(|e| {
            if crate::error::is_unique_violation(&e) {
                ApiError::new(code::USER_EXISTS)
            } else {
                e.into()
            }
        })
}

pub async fn update_user_password(db: &PgPool, id: i64, password_hash: &str) -> Result<()> {
    sqlx::query("UPDATE users SET password_hash = $2 WHERE id = $1")
        .bind(id)
        .bind(password_hash)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn update_user_profile(
    db: &PgPool,
    id: i64,
    display_name: Option<&str>,
    email: Option<&str>,
) -> Result<()> {
    sqlx::query(
        "UPDATE users SET display_name = COALESCE($2, display_name), \
         email = COALESCE($3, email), email_verified = CASE WHEN $3::text IS NULL THEN email_verified ELSE false END \
         WHERE id = $1",
    )
    .bind(id)
    .bind(display_name)
    .bind(email)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn is_platform_admin(db: &PgPool, user_id: i64) -> Result<bool> {
    let found: Option<i64> =
        sqlx::query_scalar("SELECT 1::bigint FROM platform_admins WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(db)
            .await?;
    Ok(found.is_some())
}

pub async fn delete_user(db: &PgPool, id: i64) -> Result<()> {
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn owned_group_count(db: &PgPool, user_id: i64) -> Result<i64> {
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM groups WHERE owner_id = $1")
        .bind(user_id)
        .fetch_one(db)
        .await?;
    Ok(count)
}

pub async fn set_user_status(db: &PgPool, id: i64, status: i16) -> Result<()> {
    sqlx::query("UPDATE users SET status = $2 WHERE id = $1")
        .bind(id)
        .bind(status)
        .execute(db)
        .await?;
    Ok(())
}

/// Cursor pagination over users (ordered by id).
pub async fn list_users(
    db: &PgPool,
    after: Option<i64>,
    limit: i64,
    search: Option<&str>,
) -> Result<(Vec<UserRow>, bool)> {
    let sql = format!(
        "SELECT {USER_COLUMNS} FROM users \
         WHERE ($1::bigint IS NULL OR id > $1) \
           AND ($3::text IS NULL OR username ILIKE $3 OR display_name ILIKE $3 OR coalesce(email,'') ILIKE $3) \
         ORDER BY id LIMIT $2"
    );
    let pattern = search.map(|s| format!("%{s}%"));
    let rows: Vec<UserRow> = sqlx::query_as(&sql)
        .bind(after)
        .bind(limit + 1)
        .bind(pattern)
        .fetch_all(db)
        .await?;
    let more = rows.len() as i64 > limit;
    Ok((rows.into_iter().take(limit as usize).collect(), more))
}

// ------------------------------------------------------------------ groups

#[derive(Debug, Clone, FromRow)]
pub struct GroupRow {
    pub id: i64,
    pub logo_key: Option<String>,
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
    pub is_public: bool,
    pub owner_id: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub member_count: i64,
    pub app_count: i64,
}

const GROUP_COLUMNS: &str = "g.id, g.logo_key, g.slug, g.name, g.description, g.is_public, g.owner_id, \
     g.created_at, g.updated_at, \
     (SELECT count(*) FROM group_members m WHERE m.group_id = g.id) AS member_count, \
     (SELECT count(*) FROM apps a WHERE a.owner_type = 1 AND a.owner_id = g.id) AS app_count";

impl GroupRow {
    pub fn to_group(&self, role: Option<MemberRole>) -> Group {
        Group {
            gid: Some(self.id),
            slug: self.slug.clone(),
            name: self.name.clone(),
            description: self.description.clone(),
            is_public: self.is_public,
            owner_id: Some(self.owner_id),
            role,
            logo: self.logo_key.as_ref().map(|_| format!("/v2/groups/{}/logo", self.id)),
            member_count: self.member_count,
            app_count: self.app_count,
            created_at: Some(self.created_at),
            updated_at: Some(self.updated_at),
        }
    }
}

pub async fn group_by_id(db: &PgPool, id: i64) -> Result<Option<GroupRow>> {
    let sql = format!("SELECT {GROUP_COLUMNS} FROM groups g WHERE g.id = $1");
    Ok(sqlx::query_as::<_, GroupRow>(&sql)
        .bind(id)
        .fetch_optional(db)
        .await?)
}

/// Group allowed to obtain tokens for a resource indicator, if the resource is restricted.
pub async fn resource_group(db: &PgPool, resource: &str) -> Result<Option<i64>> {
    let group: Option<i64> =
        sqlx::query_scalar("SELECT group_id FROM protected_resources WHERE resource_uri = $1")
            .bind(resource)
            .fetch_optional(db)
            .await?;
    Ok(group)
}

pub async fn list_protected_resources(db: &PgPool) -> Result<Vec<(String, i64)>> {
    Ok(sqlx::query_as("SELECT resource_uri, group_id FROM protected_resources ORDER BY resource_uri")
        .fetch_all(db)
        .await?)
}

pub async fn upsert_protected_resource(db: &PgPool, resource: &str, group_id: i64) -> Result<()> {
    sqlx::query(
        "INSERT INTO protected_resources (resource_uri, group_id) VALUES ($1, $2) \
         ON CONFLICT (resource_uri) DO UPDATE SET group_id = EXCLUDED.group_id",
    )
    .bind(resource)
    .bind(group_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn delete_protected_resource(db: &PgPool, resource: &str) -> Result<bool> {
    let result = sqlx::query("DELETE FROM protected_resources WHERE resource_uri = $1")
        .bind(resource)
        .execute(db)
        .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn group_by_slug(db: &PgPool, slug: &str) -> Result<Option<GroupRow>> {
    let sql = format!("SELECT {GROUP_COLUMNS} FROM groups g WHERE lower(g.slug) = lower($1)");
    Ok(sqlx::query_as::<_, GroupRow>(&sql)
        .bind(slug)
        .fetch_optional(db)
        .await?)
}

pub async fn group_role(db: &PgPool, group_id: i64, user_id: i64) -> Result<Option<MemberRole>> {
    let role: Option<i16> =
        sqlx::query_scalar("SELECT role FROM group_members WHERE group_id = $1 AND user_id = $2")
            .bind(group_id)
            .bind(user_id)
            .fetch_optional(db)
            .await?;
    Ok(role.map(MemberRole::from_i16))
}

pub async fn insert_group(
    db: &PgPool,
    id: i64,
    slug: &str,
    name: &str,
    description: Option<&str>,
    is_public: bool,
    owner_id: i64,
) -> Result<GroupRow> {
    sqlx::query("INSERT INTO groups (id, slug, name, description, is_public, owner_id) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(id)
        .bind(slug)
        .bind(name)
        .bind(description)
        .bind(is_public)
        .bind(owner_id)
        .execute(db)
        .await
        .map_err(|e| {
            if crate::error::is_unique_violation(&e) {
                ApiError::details(code::RESOURCE_EXISTS, "group slug already exists")
            } else {
                e.into()
            }
        })?;
    sqlx::query("INSERT INTO group_members (group_id, user_id, role) VALUES ($1,$2,0)")
        .bind(id)
        .bind(owner_id)
        .execute(db)
        .await?;
    group_by_id(db, id)
        .await?
        .ok_or_else(|| ApiError::new(code::CREATE_RESOURCE_FAIL))
}

pub async fn update_group(
    db: &PgPool,
    id: i64,
    name: Option<&str>,
    description: Option<&str>,
    is_public: Option<bool>,
) -> Result<()> {
    sqlx::query(
        "UPDATE groups SET name = COALESCE($2, name), description = COALESCE($3, description), \
         is_public = COALESCE($4, is_public) WHERE id = $1",
    )
    .bind(id)
    .bind(name)
    .bind(description)
    .bind(is_public)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn delete_group(db: &PgPool, id: i64) -> Result<()> {
    sqlx::query("DELETE FROM groups WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn groups_for_user(db: &PgPool, user_id: i64) -> Result<Vec<(GroupRow, MemberRole)>> {
    let sql = format!(
        "SELECT {GROUP_COLUMNS}, m.role FROM groups g \
         JOIN group_members m ON m.group_id = g.id AND m.user_id = $1 ORDER BY g.id"
    );
    let rows: Vec<(
        i64,
        Option<String>,
        String,
        String,
        Option<String>,
        bool,
        i64,
        DateTime<Utc>,
        DateTime<Utc>,
        i64,
        i64,
        i16,
    )> = sqlx::query_as(&sql).bind(user_id).fetch_all(db).await?;
    Ok(rows
        .into_iter()
        .map(
            |(
                id,
                logo_key,
                slug,
                name,
                description,
                is_public,
                owner_id,
                created_at,
                updated_at,
                member_count,
                app_count,
                role,
            )| {
                (
                    GroupRow {
                        id,
                        logo_key,
                        slug,
                        name,
                        description,
                        is_public,
                        owner_id,
                        created_at,
                        updated_at,
                        member_count,
                        app_count,
                    },
                    MemberRole::from_i16(role),
                )
            },
        )
        .collect())
}

pub async fn list_groups(
    db: &PgPool,
    after: Option<i64>,
    limit: i64,
    search: Option<&str>,
) -> Result<(Vec<GroupRow>, bool)> {
    let sql = format!(
        "SELECT {GROUP_COLUMNS} FROM groups g \
         WHERE ($1::bigint IS NULL OR g.id > $1) \
           AND ($3::text IS NULL OR g.name ILIKE $3 OR g.slug ILIKE $3) \
         ORDER BY g.id LIMIT $2"
    );
    let pattern = search.map(|s| format!("%{s}%"));
    let rows: Vec<GroupRow> = sqlx::query_as(&sql)
        .bind(after)
        .bind(limit + 1)
        .bind(pattern)
        .fetch_all(db)
        .await?;
    let more = rows.len() as i64 > limit;
    Ok((rows.into_iter().take(limit as usize).collect(), more))
}

pub async fn group_members(db: &PgPool, group_id: i64) -> Result<Vec<GroupMember>> {
    #[derive(FromRow)]
    struct Row {
        id: i64,
        username: String,
        display_name: String,
        avatar_key: Option<String>,
        role: i16,
        created_at: DateTime<Utc>,
    }
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT u.id, u.username, u.display_name, u.avatar_key, m.role, m.created_at \
         FROM group_members m JOIN users u ON u.id = m.user_id \
         WHERE m.group_id = $1 ORDER BY m.role, u.id",
    )
    .bind(group_id)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| GroupMember {
            user: UserRef {
                uid: Some(row.id),
                username: row.username,
                display_name: row.display_name,
                avatar: row
                    .avatar_key
                    .as_ref()
                    .map(|_| format!("/v2/users/{}/avatar", row.id)),
            },
            role: MemberRole::from_i16(row.role),
            created_at: Some(row.created_at),
        })
        .collect())
}

pub async fn add_group_member(
    db: &PgPool,
    group_id: i64,
    user_id: i64,
    role: MemberRole,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO group_members (group_id, user_id, role) VALUES ($1,$2,$3) \
         ON CONFLICT (group_id, user_id) DO UPDATE SET role = EXCLUDED.role",
    )
    .bind(group_id)
    .bind(user_id)
    .bind(role.as_i16())
    .execute(db)
    .await?;
    Ok(())
}

pub async fn remove_group_member(db: &PgPool, group_id: i64, user_id: i64) -> Result<()> {
    sqlx::query("DELETE FROM group_members WHERE group_id = $1 AND user_id = $2")
        .bind(group_id)
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(())
}

// ------------------------------------------------------------------ apps

#[derive(Debug, Clone, FromRow)]
pub struct AppRow {
    pub id: i64,
    pub client_id: String,
    pub client_secret_hash: Option<String>,
    pub owner_type: i16,
    pub owner_id: i64,
    pub name: String,
    pub description: Option<String>,
    pub additional_information: serde_json::Value,
    pub redirect_uris: Vec<String>,
    pub grant_types: Vec<String>,
    pub scopes: Vec<String>,
    pub is_public: bool,
    pub access_token_ttl: i32,
    pub refresh_token_ttl: i32,
    pub logo_key: Option<String>,
    pub status: i16,
    pub created_by: Option<i64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

const APP_COLUMNS: &str =
    "id, client_id, client_secret_hash, owner_type, owner_id, name, description, \
     additional_information, redirect_uris, grant_types, scopes, is_public, access_token_ttl, \
     refresh_token_ttl, logo_key, status, created_by, created_at, updated_at";

impl AppRow {
    pub fn owner_kind(&self) -> OwnerType {
        OwnerType::from_i16(self.owner_type)
    }

    pub fn to_app(&self, owner_name: String, owner_slug: Option<String>) -> App {
        App {
            aid: Some(self.id),
            client_id: self.client_id.clone(),
            name: self.name.clone(),
            description: self.description.clone(),
            owner: AppOwner {
                kind: self.owner_kind(),
                id: Some(self.owner_id),
                name: owner_name,
                slug: owner_slug,
            },
            additional_information: self.additional_information.clone(),
            redirect_uris: self.redirect_uris.clone(),
            grant_types: self.grant_types.clone(),
            scopes: self.scopes.clone(),
            is_public: self.is_public,
            access_token_ttl: self.access_token_ttl,
            refresh_token_ttl: self.refresh_token_ttl,
            status: self.status,
            logo: self
                .logo_key
                .as_ref()
                .map(|_| format!("/v2/apps/{}/logo", self.id)),
            created_by: self.created_by,
            has_secret: self.client_secret_hash.is_some(),
            created_at: Some(self.created_at),
            updated_at: Some(self.updated_at),
        }
    }
}

pub async fn app_by_id(db: &PgPool, id: i64) -> Result<Option<AppRow>> {
    let sql = format!("SELECT {APP_COLUMNS} FROM apps WHERE id = $1");
    Ok(sqlx::query_as::<_, AppRow>(&sql)
        .bind(id)
        .fetch_optional(db)
        .await?)
}

pub async fn app_by_client_id(db: &PgPool, client_id: &str) -> Result<Option<AppRow>> {
    let sql = format!("SELECT {APP_COLUMNS} FROM apps WHERE client_id = $1");
    Ok(sqlx::query_as::<_, AppRow>(&sql)
        .bind(client_id)
        .fetch_optional(db)
        .await?)
}

pub async fn owner_display(db: &PgPool, row: &AppRow) -> Result<(String, Option<String>)> {
    match row.owner_kind() {
        OwnerType::User => {
            let user = user_by_id(db, row.owner_id).await?;
            Ok((user.map(|u| u.username).unwrap_or_default(), None))
        }
        OwnerType::Group => {
            let group = group_by_id(db, row.owner_id).await?;
            Ok((
                group.as_ref().map(|g| g.name.clone()).unwrap_or_default(),
                group.map(|g| g.slug),
            ))
        }
    }
}

pub async fn to_app(db: &PgPool, row: &AppRow) -> Result<App> {
    let (name, slug) = owner_display(db, row).await?;
    Ok(row.to_app(name, slug))
}

pub async fn to_app_with_secret(
    db: &PgPool,
    row: &AppRow,
    secret: String,
) -> Result<AppWithSecret> {
    Ok(AppWithSecret {
        app: to_app(db, row).await?,
        client_secret: secret,
    })
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_app(
    db: &PgPool,
    id: i64,
    client_id: &str,
    client_secret_hash: Option<&str>,
    owner_type: OwnerType,
    owner_id: i64,
    name: &str,
    description: Option<&str>,
    redirect_uris: &[String],
    grant_types: &[String],
    scopes: &[String],
    is_public: bool,
    created_by: i64,
) -> Result<AppRow> {
    let sql = format!(
        "INSERT INTO apps (id, client_id, client_secret_hash, owner_type, owner_id, name, description, \
         redirect_uris, grant_types, scopes, is_public, created_by) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12) \
         RETURNING {APP_COLUMNS}"
    );
    sqlx::query_as::<_, AppRow>(&sql)
        .bind(id)
        .bind(client_id)
        .bind(client_secret_hash)
        .bind(owner_type.as_i16())
        .bind(owner_id)
        .bind(name)
        .bind(description)
        .bind(redirect_uris)
        .bind(grant_types)
        .bind(scopes)
        .bind(is_public)
        .bind(created_by)
        .fetch_one(db)
        .await
        .map_err(|e| {
            if crate::error::is_unique_violation(&e) {
                ApiError::details(
                    code::RESOURCE_EXISTS,
                    "application name or client id already exists",
                )
            } else {
                e.into()
            }
        })
}

pub async fn update_app_secret(db: &PgPool, id: i64, hash: &str) -> Result<()> {
    sqlx::query("UPDATE apps SET client_secret_hash = $2 WHERE id = $1")
        .bind(id)
        .bind(hash)
        .execute(db)
        .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn update_app(
    db: &PgPool,
    id: i64,
    name: Option<&str>,
    description: Option<&str>,
    redirect_uris: Option<&[String]>,
    grant_types: Option<&[String]>,
    scopes: Option<&[String]>,
    status: Option<i16>,
    is_public: Option<bool>,
    access_token_ttl: Option<i32>,
    refresh_token_ttl: Option<i32>,
) -> Result<()> {
    sqlx::query(
        "UPDATE apps SET name = COALESCE($2, name), description = COALESCE($3, description), \
         redirect_uris = COALESCE($4, redirect_uris), grant_types = COALESCE($5, grant_types), \
         scopes = COALESCE($6, scopes), status = COALESCE($7, status), \
         is_public = COALESCE($8, is_public), access_token_ttl = COALESCE($9, access_token_ttl), \
         refresh_token_ttl = COALESCE($10, refresh_token_ttl), updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(name)
    .bind(description)
    .bind(redirect_uris)
    .bind(grant_types)
    .bind(scopes)
    .bind(status)
    .bind(is_public)
    .bind(access_token_ttl)
    .bind(refresh_token_ttl)
    .execute(db)
    .await?;
    Ok(())
}

/// Change who owns an application (a user or a group).
pub async fn move_app(
    db: &PgPool,
    id: i64,
    owner_type: crate::models::OwnerType,
    owner_id: i64,
) -> Result<()> {
    sqlx::query("UPDATE apps SET owner_type = $2, owner_id = $3, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(owner_type.as_i16())
        .bind(owner_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn delete_app(db: &PgPool, id: i64) -> Result<()> {
    sqlx::query("DELETE FROM apps WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Apps visible to a user: owned by them, owned by a group they belong to, or where they are app admin.
pub async fn list_apps_for_user(
    db: &PgPool,
    user_id: i64,
    after: Option<i64>,
    limit: i64,
    search: Option<&str>,
) -> Result<(Vec<AppRow>, bool)> {
    let sql = format!(
        "SELECT {APP_COLUMNS} FROM apps a WHERE ($1::bigint IS NULL OR a.id > $1) \
           AND ($3::text IS NULL OR a.name ILIKE $3 OR a.client_id ILIKE $3) \
           AND ( \
             (a.owner_type = 0 AND a.owner_id = $4) \
             OR (a.owner_type = 1 AND EXISTS (SELECT 1 FROM group_members m WHERE m.group_id = a.owner_id AND m.user_id = $4)) \
             OR EXISTS (SELECT 1 FROM app_admins ad WHERE ad.app_id = a.id AND ad.user_id = $4) \
           ) ORDER BY a.id LIMIT $2"
    );
    let pattern = search.map(|s| format!("%{s}%"));
    let rows: Vec<AppRow> = sqlx::query_as(&sql)
        .bind(after)
        .bind(limit + 1)
        .bind(pattern)
        .bind(user_id)
        .fetch_all(db)
        .await?;
    let more = rows.len() as i64 > limit;
    Ok((rows.into_iter().take(limit as usize).collect(), more))
}

pub async fn list_apps_for_group(
    db: &PgPool,
    group_id: i64,
    after: Option<i64>,
    limit: i64,
    search: Option<&str>,
) -> Result<(Vec<AppRow>, bool)> {
    let sql = format!(
        "SELECT {APP_COLUMNS} FROM apps a WHERE a.owner_type = 1 AND a.owner_id = $1 \
           AND ($2::bigint IS NULL OR a.id > $2) \
           AND ($4::text IS NULL OR a.name ILIKE $4 OR a.client_id ILIKE $4) \
         ORDER BY a.id LIMIT $3"
    );
    let pattern = search.map(|s| format!("%{s}%"));
    let rows: Vec<AppRow> = sqlx::query_as(&sql)
        .bind(group_id)
        .bind(after)
        .bind(limit + 1)
        .bind(pattern)
        .fetch_all(db)
        .await?;
    let more = rows.len() as i64 > limit;
    Ok((rows.into_iter().take(limit as usize).collect(), more))
}

pub async fn is_app_admin(db: &PgPool, app_id: i64, user_id: i64) -> Result<bool> {
    let found: Option<i64> =
        sqlx::query_scalar("SELECT 1::bigint FROM app_admins WHERE app_id = $1 AND user_id = $2")
            .bind(app_id)
            .bind(user_id)
            .fetch_optional(db)
            .await?;
    Ok(found.is_some())
}

pub async fn add_app_admin(db: &PgPool, app_id: i64, user_id: i64, granted_by: i64) -> Result<()> {
    sqlx::query(
        "INSERT INTO app_admins (app_id, user_id, granted_by) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING",
    )
    .bind(app_id)
    .bind(user_id)
    .bind(granted_by)
    .execute(db)
    .await?;
    Ok(())
}

// ------------------------------------------------------------------ grants

#[derive(Debug, Clone, FromRow)]
pub struct GrantRow {
    pub id: i64,
    pub user_id: i64,
    pub app_id: i64,
    pub scopes: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
}

pub async fn upsert_grant(
    db: &PgPool,
    id: i64,
    user_id: i64,
    app_id: i64,
    scopes: &[String],
) -> Result<i64> {
    let row: (i64,) = sqlx::query_as(
        "INSERT INTO oauth_grants (id, user_id, app_id, scopes) VALUES ($1,$2,$3,$4) \
         ON CONFLICT (user_id, app_id) DO UPDATE SET scopes = EXCLUDED.scopes, revoked_at = NULL \
         RETURNING id",
    )
    .bind(id)
    .bind(user_id)
    .bind(app_id)
    .bind(scopes)
    .fetch_one(db)
    .await?;
    Ok(row.0)
}

pub async fn grant_for_user_app(
    db: &PgPool,
    user_id: i64,
    app_id: i64,
) -> Result<Option<GrantRow>> {
    Ok(sqlx::query_as::<_, GrantRow>(
        "SELECT id, user_id, app_id, scopes, created_at, last_used_at, revoked_at \
         FROM oauth_grants WHERE user_id = $1 AND app_id = $2 AND revoked_at IS NULL",
    )
    .bind(user_id)
    .bind(app_id)
    .fetch_optional(db)
    .await?)
}

pub async fn touch_grant(db: &PgPool, id: i64) -> Result<()> {
    sqlx::query("UPDATE oauth_grants SET last_used_at = now() WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn revoke_grant(db: &PgPool, id: i64) -> Result<()> {
    sqlx::query("UPDATE oauth_grants SET revoked_at = now() WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Whether a consent grant is still valid (used to cut off tokens after the user revokes it).
pub async fn grant_is_active(db: &PgPool, id: i64) -> Result<bool> {
    let row: Option<(i64,)> =
        sqlx::query_as("SELECT id FROM oauth_grants WHERE id = $1 AND revoked_at IS NULL")
            .bind(id)
            .fetch_optional(db)
            .await?;
    Ok(row.is_some())
}

/// Revoke every session of the user that belongs to `client_id`, returning the ids.
pub async fn revoke_sessions_for_client(
    db: &PgPool,
    user_id: i64,
    client_id: &str,
) -> Result<Vec<uuid::Uuid>> {
    let rows: Vec<(uuid::Uuid,)> = sqlx::query_as(
        "UPDATE sessions SET revoked_at = now() WHERE user_id = $1 AND client_id = $2 AND revoked_at IS NULL RETURNING id",
    )
    .bind(user_id)
    .bind(client_id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(id,)| id).collect())
}

pub async fn grants_for_user(db: &PgPool, user_id: i64) -> Result<Vec<GrantRow>> {
    Ok(sqlx::query_as::<_, GrantRow>(
        "SELECT id, user_id, app_id, scopes, created_at, last_used_at, revoked_at \
         FROM oauth_grants WHERE user_id = $1 AND revoked_at IS NULL ORDER BY created_at DESC",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?)
}

pub async fn grants_for_app(db: &PgPool, app_id: i64) -> Result<Vec<GrantRow>> {
    Ok(sqlx::query_as::<_, GrantRow>(
        "SELECT id, user_id, app_id, scopes, created_at, last_used_at, revoked_at \
         FROM oauth_grants WHERE app_id = $1 AND revoked_at IS NULL ORDER BY created_at DESC",
    )
    .bind(app_id)
    .fetch_all(db)
    .await?)
}

pub async fn grant_to_model(db: &PgPool, row: &GrantRow) -> Result<Option<Grant>> {
    let Some(app) = app_by_id(db, row.app_id).await? else {
        return Ok(None);
    };
    let (owner_name, owner_slug) = owner_display(db, &app).await?;
    Ok(Some(Grant {
        id: Some(row.id),
        aid: Some(app.id),
        client_id: app.client_id.clone(),
        app_name: app.name.clone(),
        owner: AppOwner {
            kind: app.owner_kind(),
            id: Some(app.owner_id),
            name: owner_name,
            slug: owner_slug,
        },
        scopes: row.scopes.clone(),
        created_at: Some(row.created_at),
        last_used_at: row.last_used_at,
    }))
}

// ------------------------------------------------------------------ sessions & audit

pub async fn insert_session(
    db: &PgPool,
    id: uuid::Uuid,
    user_id: i64,
    client_id: &str,
    ip: Option<&str>,
    user_agent: Option<&str>,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO sessions (id, user_id, client_id, ip, user_agent) \
         VALUES ($1,$2,$3,$4::inet,$5)",
    )
    .bind(id)
    .bind(user_id)
    .bind(client_id)
    .bind(ip)
    .bind(user_agent)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn revoke_session(db: &PgPool, id: uuid::Uuid, user_id: i64) -> Result<bool> {
    let result = sqlx::query(
        "UPDATE sessions SET revoked_at = now() WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL",
    )
    .bind(id)
    .bind(user_id)
    .execute(db)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Revoke every session of the user except `keep`, returning the ids that were revoked.
pub async fn revoke_other_sessions(
    db: &PgPool,
    user_id: i64,
    keep: Option<uuid::Uuid>,
) -> Result<Vec<uuid::Uuid>> {
    let rows: Vec<(uuid::Uuid,)> = match keep {
        Some(keep) => {
            sqlx::query_as(
                "UPDATE sessions SET revoked_at = now() WHERE user_id = $1 AND id <> $2 AND revoked_at IS NULL RETURNING id",
            )
            .bind(user_id)
            .bind(keep)
            .fetch_all(db)
            .await?
        }
        None => {
            sqlx::query_as(
                "UPDATE sessions SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL RETURNING id",
            )
            .bind(user_id)
            .fetch_all(db)
            .await?
        }
    };
    Ok(rows.into_iter().map(|(id,)| id).collect())
}

pub async fn audit(
    db: &PgPool,
    id: i64,
    actor_id: Option<i64>,
    action: &str,
    target_type: Option<&str>,
    target_id: Option<i64>,
    group_id: Option<i64>,
    data: Option<serde_json::Value>,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO audit_logs (id, actor_id, action, target_type, target_id, group_id, data) \
         VALUES ($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(id)
    .bind(actor_id)
    .bind(action)
    .bind(target_type)
    .bind(target_id)
    .bind(group_id)
    .bind(data)
    .execute(db)
    .await?;
    Ok(())
}
