//! Authorization rules: organization role + app ownership + platform admin.
//!
//! There is no per-app role table in v2: an app is owned by a user or a group, and group owners
//! manage everything the group owns (see docs/V2-DESIGN.md section 2.2).

use sqlx::PgPool;

use crate::authn::Principal;
use crate::error::{ApiError, Result};
use crate::models::{MemberRole, OwnerType};
use crate::repo::{self, AppRow};

#[derive(Debug, Clone, Copy)]
pub struct AppAccess {
    pub read: bool,
    pub write: bool,
    pub secret: bool,
    pub grants: bool,
}

impl AppAccess {
    pub fn full() -> Self {
        Self {
            read: true,
            write: true,
            secret: true,
            grants: true,
        }
    }

    pub fn none() -> Self {
        Self {
            read: false,
            write: false,
            secret: false,
            grants: false,
        }
    }
}

/// Access of the caller to an application.
pub async fn app_access(db: &PgPool, principal: &Principal, app: &AppRow) -> Result<AppAccess> {
    if principal.is_platform_admin {
        return Ok(AppAccess::full());
    }
    let Some(user_id) = principal.user_id() else {
        // client credentials tokens can only act on their own app
        return Ok(if principal.token.app_id == app.id {
            AppAccess::full()
        } else {
            AppAccess::none()
        });
    };

    match app.owner_kind() {
        OwnerType::User => {
            if app.owner_id == user_id {
                return Ok(AppAccess::full());
            }
        }
        OwnerType::Group => match repo::group_role(db, app.owner_id, user_id).await? {
            Some(MemberRole::Owner) => return Ok(AppAccess::full()),
            Some(MemberRole::Member) => {
                let is_admin = repo::is_app_admin(db, app.id, user_id).await?;
                return Ok(AppAccess {
                    read: true,
                    write: is_admin || app.created_by == Some(user_id),
                    secret: is_admin || app.created_by == Some(user_id),
                    grants: is_admin || app.created_by == Some(user_id),
                });
            }
            None => {}
        },
    }

    if repo::is_app_admin(db, app.id, user_id).await? {
        return Ok(AppAccess {
            read: true,
            write: true,
            secret: true,
            grants: true,
        });
    }
    Ok(AppAccess::none())
}

/// Load an app and require the caller to be able to manage it.
pub async fn require_app_manage(
    db: &PgPool,
    principal: &Principal,
    app_id: i64,
) -> Result<(AppRow, AppAccess)> {
    let app = repo::app_by_id(db, app_id)
        .await?
        .ok_or_else(|| ApiError::new(crate::error::code::RESOURCE_NOT_FOUND))?;
    let access = app_access(db, principal, &app).await?;
    if !access.write {
        return Err(ApiError::access_denied(
            "You cannot manage this application",
        ));
    }
    Ok((app, access))
}

/// Role of the caller in a group; requires at least `member` (or platform admin).
pub async fn require_group_read(
    db: &PgPool,
    principal: &Principal,
    group_id: i64,
) -> Result<Option<MemberRole>> {
    if principal.is_platform_admin {
        return Ok(Some(MemberRole::Owner));
    }
    let Some(user_id) = principal.user_id() else {
        return Err(ApiError::access_denied("User token required"));
    };
    match repo::group_role(db, group_id, user_id).await? {
        Some(role) => Ok(Some(role)),
        None => Err(ApiError::access_denied(
            "You are not a member of this group",
        )),
    }
}

/// Requires `owner` role in the group (or platform admin).
pub async fn require_group_manage(
    db: &PgPool,
    principal: &Principal,
    group_id: i64,
) -> Result<MemberRole> {
    if principal.is_platform_admin {
        return Ok(MemberRole::Owner);
    }
    let Some(user_id) = principal.user_id() else {
        return Err(ApiError::access_denied("User token required"));
    };
    match repo::group_role(db, group_id, user_id).await? {
        Some(MemberRole::Owner) => Ok(MemberRole::Owner),
        Some(MemberRole::Member) => Err(ApiError::access_denied("Group owner role required")),
        None => Err(ApiError::access_denied(
            "You are not a member of this group",
        )),
    }
}

/// Can the caller see the group (members / public groups / platform admin)?
pub async fn require_group_visible(
    db: &PgPool,
    principal: Option<&Principal>,
    group: &repo::GroupRow,
) -> Result<Option<MemberRole>> {
    if let Some(principal) = principal {
        if principal.is_platform_admin {
            return Ok(Some(MemberRole::Owner));
        }
        if let Some(user_id) = principal.user_id() {
            if let Some(role) = repo::group_role(db, group.id, user_id).await? {
                return Ok(Some(role));
            }
        }
    }
    if group.is_public {
        Ok(None)
    } else {
        Err(ApiError::new(crate::error::code::RESOURCE_NOT_FOUND))
    }
}
