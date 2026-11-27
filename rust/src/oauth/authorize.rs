//! Authorization endpoint helpers: redirect resolution/assembly, approvals and the pending
//! authorization request that the legacy service kept in the servlet `HttpSession`.

use std::collections::BTreeMap;

use crate::error::{ApiError, Result};
use crate::models::{Client, Scope};
use crate::state::AppState;
use crate::store::{ApprovalEntry, PendingAuthorization, now_ms};

pub const SESSION_COOKIE: &str = "AUTH_SESSION";
pub const SESSION_TTL_MS: i64 = 15 * 60 * 1000;

pub fn new_session_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub async fn store_pending(state: &AppState, sid: &str, pending: &PendingAuthorization) -> Result<()> {
    state.store.put_session(sid, pending, SESSION_TTL_MS).await
}

pub async fn load_pending(state: &AppState, sid: &str) -> Result<Option<PendingAuthorization>> {
    state.store.get_session(sid).await
}

pub async fn drop_pending(state: &AppState, sid: &str) -> Result<()> {
    state.store.del_session(sid).await
}

/// `RedirectResolver#resolveRedirect` (`DefaultRedirectResolver`).
pub fn resolve_redirect(client: &Client, requested: Option<&str>) -> Result<String> {
    let registered = client.redirect_uris();
    if registered.is_empty() {
        return Err(ApiError::oauth(
            "A redirectUri must be either supplied or preconfigured in the ClientDetails",
        ));
    }
    match requested.map(str::trim).filter(|value| !value.is_empty()) {
        Some(requested) => {
            if registered.iter().any(|uri| uri == requested) {
                Ok(requested.to_string())
            } else {
                Err(ApiError::oauth("Invalid redirect URI"))
            }
        }
        None => {
            if registered.len() == 1 {
                Ok(registered[0].clone())
            } else {
                Err(ApiError::oauth("Could not determine redirect uri"))
            }
        }
    }
}

fn encode(value: &str) -> String {
    percent_encoding::utf8_percent_encode(value, percent_encoding::NON_ALPHANUMERIC).to_string()
}

/// Append parameters as the query string (`AuthorizationEndpoint#getSuccessfulRedirect`).
pub fn append_query(base: &str, params: &[(String, String)]) -> String {
    if params.is_empty() {
        return base.to_string();
    }
    let query = params
        .iter()
        .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
        .collect::<Vec<_>>()
        .join("&");
    let separator = if base.contains('?') { '&' } else { '?' };
    format!("{base}{separator}{query}")
}

/// Append parameters as the fragment (`getImplicitGrantRedirect`).
pub fn append_fragment(base: &str, params: &[(String, String)]) -> String {
    if params.is_empty() {
        return base.to_string();
    }
    let fragment = params
        .iter()
        .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
        .collect::<Vec<_>>()
        .join("&");
    let separator = if base.contains('#') { '&' } else { '#' };
    format!("{base}{separator}{fragment}")
}

/// Error redirect used when authorization fails (`getUnsuccessfulRedirect`).
pub fn error_redirect(
    redirect_uri: &str,
    error: &str,
    description: &str,
    state: Option<&str>,
    fragment: bool,
) -> String {
    let mut params = vec![
        ("error".to_string(), error.to_string()),
        ("error_description".to_string(), description.to_string()),
    ];
    if let Some(state) = state {
        params.push(("state".to_string(), state.to_string()));
    }
    if fragment {
        append_fragment(redirect_uri, &params)
    } else {
        append_query(redirect_uri, &params)
    }
}

/// `ApprovalStoreUserApprovalHandler#checkForPreApproval`
pub fn pre_approved(client: &Client, scope: &[String]) -> bool {
    scope.iter().any(|item| client.is_auto_approve(item))
}

/// `ApprovalStoreUserApprovalHandler#isApproved`
pub async fn is_approved(
    state: &AppState,
    uid: i64,
    client: &Client,
    scope: &[String],
) -> Result<bool> {
    if scope.is_empty() {
        return Ok(false);
    }
    if pre_approved(client, scope) {
        return Ok(true);
    }
    let approvals = state.store.list_approvals(uid, client.cid_str()).await?;
    let all = scope
        .iter()
        .all(|item| approvals.get(item).map(|a| a.is_approved()).unwrap_or(false));
    Ok(all)
}

/// `ApprovalStoreUserApprovalHandler#updateAfterApproval`
pub async fn update_after_approval(
    state: &AppState,
    uid: i64,
    client: &Client,
    scope: &[String],
    approved: bool,
    scope_approved: &[String],
) -> Result<()> {
    let expiry = state.cfg.auth.approval.expiry as i64 * 1000;
    let expires_at = if approved {
        now_ms() + expiry
    } else {
        now_ms()
    };
    for item in scope {
        // The legacy implementation recorded every requested scope; the per-scope checkboxes
        // sent by the UI only affected `scope.<name>` parameters which the handler ignored.
        let _ = scope_approved;
        state
            .store
            .store_approval(
                uid,
                client.cid_str(),
                item,
                ApprovalEntry {
                    status: if approved { "APPROVED" } else { "DENIED" }.to_string(),
                    expires_at,
                    last_updated_at: now_ms(),
                },
            )
            .await?;
    }
    Ok(())
}

/// Scopes shown on the authorization screen (`getUserApprovalScopes`).
pub async fn user_approval_scopes(
    state: &AppState,
    uid: i64,
    client: &Client,
    requested: &[String],
) -> Result<Vec<crate::models::AuthorizationClientScope>> {
    let approvals = state.store.list_approvals(uid, client.cid_str()).await?;
    let mut result = Vec::new();
    for scope in client.scopes.clone().unwrap_or_default() {
        if !requested.iter().any(|r| r == scope.name_str()) {
            continue;
        }
        let mut entry = crate::models::AuthorizationClientScope::from(&scope);
        entry.approved = Some(
            approvals
                .get(scope.name_str())
                .map(|a| a.is_approved())
                .unwrap_or(false),
        );
        result.push(entry);
    }
    Ok(result)
}

/// Parse `scope` parameters (space or comma separated, repeated keys supported).
pub fn parse_scope(values: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    for value in values {
        for item in value.split(|c: char| c == ' ' || c == ',') {
            let item = item.trim();
            if !item.is_empty() && !result.iter().any(|s| s == item) {
                result.push(item.to_string());
            }
        }
    }
    result
}

/// Validate that the requested scopes are registered for the client
/// (`OAuth2RequestValidator#validateScope` for authorization requests).
pub fn validate_scope(client: &Client, requested: &[String]) -> Result<()> {
    if !client.is_scoped() {
        if requested.is_empty() {
            return Err(ApiError::oauth(
                "Empty scope (either the client or the user is not allowed access to the requested scope)",
            ));
        }
        return Ok(());
    }
    let valid = client.scope_names();
    for item in requested {
        if !valid.iter().any(|s| s == item) {
            return Err(ApiError::oauth(format!(
                "Invalid scope: {item}. Expected e.g. {}",
                valid.join(",")
            )));
        }
    }
    Ok(())
}

/// Map requested scope names onto `Scope` rows for the client (used for auto approval).
pub fn scope_rows(client: &Client, requested: &[String]) -> Vec<Scope> {
    client
        .scopes
        .clone()
        .unwrap_or_default()
        .into_iter()
        .filter(|s| requested.iter().any(|r| r == s.name_str()))
        .map(|s| Scope {
            sid: s.sid,
            name: s.name,
            subtitle: s.subtitle,
            description: s.description,
            created_at: None,
            updated_at: None,
        })
        .collect()
}

/// Build the `request_params` map kept with the authentication (needed for `nonce`).
pub fn request_params(params: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    params.clone()
}