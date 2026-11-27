//! OAuth2 endpoints: token issuance, JWS/JWK, authorization, OIDC discovery and userinfo.

use std::collections::BTreeMap;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde_json::{Map, Value, json};

use crate::api::extract::{Ctx, avatar_url, with_client_logo};
use crate::error::{ApiError, Result, code};
use crate::models::{
    AuthorizationClient, AuthorizationResponse, Client, OAuth2AccessToken, TokenRecord,
    token_claims,
};
use crate::oauth::{authorize, token_service};
use crate::security::Auth;
use crate::state::SharedState;

fn token_response(state: &SharedState, record: &TokenRecord) -> Result<Response> {
    let token = OAuth2AccessToken::from_record(record);
    let _ = state;
    let body = serde_json::to_vec(&token)?;
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json; charset=UTF-8")
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::PRAGMA, "no-cache")
        .body(axum::body::Body::from(body))
        .unwrap())
}

/// Verify the client credentials presented with HTTP Basic authentication.
pub fn basic_client(header_value: Option<&str>) -> Option<(String, String)> {
    let value = header_value?;
    let encoded = value.strip_prefix("Basic ").or_else(|| value.strip_prefix("basic "))?;
    let decoded = B64.decode(encoded.trim()).ok()?;
    let text = String::from_utf8(decoded).ok()?;
    let (user, pass) = text.split_once(':')?;
    Some((
        percent_encoding::percent_decode_str(user)
            .decode_utf8_lossy()
            .to_string(),
        percent_encoding::percent_decode_str(pass)
            .decode_utf8_lossy()
            .to_string(),
    ))
}

async fn authenticate_client(
    state: &SharedState,
    header_value: Option<&str>,
) -> Result<crate::repo::clients::ClientRow> {
    let Some((client_id, secret)) = basic_client(header_value) else {
        return Err(ApiError::unauthorized());
    };
    let row = crate::repo::clients::row(&state.db, &client_id)
        .await?
        .ok_or_else(|| ApiError::new(code::CLIENT_NOT_FOUND))?;
    match (&row.secret, secret.is_empty()) {
        (None, _) => {}
        (Some(hash), _) if hash.is_empty() => {}
        (Some(hash), false) => {
            if !bcrypt::verify(&secret, hash).unwrap_or(false) {
                return Err(ApiError::oauth("client secret incorrect"));
            }
        }
        (Some(_), true) => return Err(ApiError::oauth("client secret incorrect")),
    }
    Ok(row)
}

fn base_scope(client: &Client) -> Vec<String> {
    client.scope_names()
}


/// Convert an issued token into a signed JWT (`JwtAccessTokenConverter#enhance`).

async fn is_member_async(state: &SharedState, client_id: &str, uid: Option<i64>) -> bool {
    let Some(uid) = uid else { return false };
    crate::repo::clients::is_owner_or_member(&state.db, client_id, uid)
        .await
        .unwrap_or(false)
}

pub async fn to_jwt_async(state: &SharedState, record: &TokenRecord) -> Result<TokenRecord> {
    let member = is_member_async(state, &record.auth.client_id, record.auth.uid()).await;
    let mut claims = token_claims(record, member);
    // `JwtAccessTokenConverter` writes the opaque access token id into `jti`.
    claims.insert("jti".into(), Value::String(record.access_token.clone()));
    let signed = state.jwt.sign(&claims)?;
    let mut converted = record.clone();
    converted.access_token = signed;
    Ok(converted)
}

/// `POST /v1/token` -- issue a token for the default client with username/password.
pub async fn grant_default_token(
    State(state): State<SharedState>,
    ctx: Ctx,
) -> Result<Response> {
    let params = &ctx.params;
    let username = params.required("username")?;
    let password = params.required("password")?;
    let recaptcha = params
        .optional("g-recaptcha-response")
        .unwrap_or_default();
    state
        .captcha
        .verify_recaptcha(&recaptcha, ctx.remote_ip().as_deref())
        .await?;

    let user = token_service::authenticate_user(&state.db, &username, &password).await?;
    let client = crate::repo::clients::load_or_err(&state.db, "default").await?;
    let scope = base_scope(&client);
    if !scope.is_empty() {
        token_service::validate_scope(&client, &scope)?;
    }
    let auth = crate::models::Authentication {
        client_id: client.cid_str().to_string(),
        scope,
        client_authorities: client.authorities.clone().unwrap_or_default(),
        resource_ids: client.resources.clone().unwrap_or_default(),
        user: Some(user),
        request_params: BTreeMap::new(),
    };
    let record = token_service::create_access_token(&state, auth).await?;
    token_response(&state, &record)
}

/// `DELETE /v1/token`
pub async fn delete_token(State(state): State<SharedState>, auth: Auth) -> Result<()> {
    let record = auth.record.clone();
    if let Some(refresh) = record.refresh_token.as_deref() {
        state.store.remove_refresh_token(refresh).await?;
    }
    state.store.remove_access_token(&record).await?;
    Ok(())
}

async fn validity_claims(state: &SharedState, record: &TokenRecord) -> Value {
    let member = is_member_async(state, &record.auth.client_id, record.auth.uid()).await;
    Value::Object(token_claims(record, member))
}

/// `GET /v1/token/validity?token=...`
pub async fn token_validity(State(state): State<SharedState>, ctx: Ctx) -> Result<Json<Value>> {
    let token = ctx.params.required("token")?;
    match crate::security::load_auth(&state, &token).await {
        Ok(auth) => Ok(Json(validity_claims(&state, &auth.record).await)),
        Err(_) => Err(ApiError::oauth("Token was not recognised")),
    }
}

/// `POST /v1/token/validity` (form body `token=...`)
pub async fn token_validity_post(
    State(state): State<SharedState>,
    ctx: Ctx,
) -> Result<Json<Value>> {
    let token = ctx.params.required("token")?;
    match crate::security::load_auth(&state, &token).await {
        Ok(auth) => Ok(Json(validity_claims(&state, &auth.record).await)),
        Err(_) => Err(ApiError::oauth("Token was not recognised")),
    }
}

async fn issue_token(
    state: &SharedState,
    ctx: &Ctx,
    realm: Option<&str>,
) -> Result<Response> {
    let client_row = authenticate_client(state, ctx.header(header::AUTHORIZATION.as_str())).await?;
    let client = crate::repo::clients::load_or_err(&state.db, &client_row.cid).await?;

    let request = token_service::TokenRequest::new(&client_row.cid, &ctx.params.0.clone().into_iter().map(|(k, v)| (k, v.last().cloned().unwrap_or_default())).collect());

    if !request.client_id.is_empty() && request.client_id != client_row.cid {
        return Err(ApiError::oauth("Given client ID does not match authenticated client"));
    }
    if !request.grant_type.trim().is_empty() {
        token_service::validate_scope(&client, request.scope.as_deref().unwrap_or_default())?;
    }
    if request.grant_type.trim().is_empty() {
        return Err(ApiError::oauth("Missing grant type"));
    }
    if request.grant_type == "implicit" {
        return Err(ApiError::oauth(
            "Implicit grant type not supported from token endpoint",
        ));
    }

    let mut request = request;
    if request.grant_type == "authorization_code" && request.code.is_some() {
        request.scope = None;
    }
    if request.grant_type == "refresh_token" {
        request.scope = ctx
            .params
            .get("scope")
            .map(|value| value.split_whitespace().map(|s| s.to_string()).collect());
    }

    let mut record = token_service::grant(state, &client, &request).await?;

    if record.auth.scope.iter().any(|s| s == "openid") {
        let issuer = state.cfg.oidc.issuer.trim_end_matches('/').to_string();
        let mut issuer = if issuer.is_empty() {
            ctx.base_url(state)
        } else {
            issuer
        };
        if let Some(realm) = realm {
            if !issuer.ends_with('/') {
                issuer.push('/');
            }
            issuer.push_str(&format!("realms/{realm}"));
        }
        record.additional.clear();
        record
            .additional
            .insert("iss".to_string(), Value::String(issuer));
        record.additional.insert(
            "aud".to_string(),
            Value::String(client_row.cid.clone()),
        );
        let id_token = to_jwt_async(state, &record).await?.access_token;
        record.additional.clear();
        record
            .additional
            .insert("id_token".to_string(), Value::String(id_token));
    }

    token_response(state, &record)
}

/// `POST /v1/oauth/token`
pub async fn grant_oauth_token(
    State(state): State<SharedState>,
    ctx: Ctx,
) -> Result<Response> {
    issue_token(&state, &ctx, None).await
}

/// `POST /v1/realms/{realm}/oauth/token`
pub async fn grant_oauth_token_realm(
    State(state): State<SharedState>,
    Path(realm): Path<String>,
    ctx: Ctx,
) -> Result<Response> {
    issue_token(&state, &ctx, Some(&realm)).await
}

/// `POST /v1/jws`
pub async fn grant_jws(State(state): State<SharedState>, ctx: Ctx) -> Result<Response> {
    let client_row = authenticate_client(&state, ctx.header(header::AUTHORIZATION.as_str())).await?;
    let client = crate::repo::clients::load_or_err(&state.db, &client_row.cid).await?;
    let request = token_service::TokenRequest::new(
        &client_row.cid,
        &ctx.params
            .0
            .clone()
            .into_iter()
            .map(|(k, v)| (k, v.last().cloned().unwrap_or_default()))
            .collect(),
    );
    let mut request = request;
    if request.grant_type == "authorization_code" {
        request.scope = None;
    }
    let record = token_service::grant(&state, &client, &request).await?;
    let jwt = to_jwt_async(&state, &record).await?;
    token_response(&state, &jwt)
}

/// `GET /v1/jws`
pub async fn get_jws(State(state): State<SharedState>, auth: Auth) -> Result<Response> {
    let record = token_service::create_access_token(&state, auth.record.auth.clone()).await?;
    let jwt = to_jwt_async(&state, &record).await?;
    token_response(&state, &jwt)
}

/// `GET /v1/jwk`
pub async fn get_jwk(State(state): State<SharedState>) -> Result<Response> {
    let body = serde_json::to_vec(state.jwt.jwk_set())?;
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json; charset=UTF-8")
        .body(axum::body::Body::from(body))
        .unwrap())
}

// ----------------------------------------------------------------------------- authorization

/// `GET /v1/oauth/authorization`
pub async fn authorize_get(
    State(state): State<SharedState>,
    auth: Auth,
    ctx: Ctx,
) -> Result<Response> {
    auth.require_client_role("AUTHORIZE")?;
    let params = &ctx.params;
    let client_id = params.required("client_id")?;
    let response_type = params
        .optional("response_type")
        .unwrap_or_else(|| "code".to_string());
    if response_type != "code" && response_type != "token" {
        return Err(ApiError::oauth(format!(
            "Unsupported response types: [{response_type}]"
        )));
    }
    let scopes = authorize::parse_scope(&params.0.get("scope").cloned().unwrap_or_default());
    let state_param = params.optional("state");
    let want_jwt = params.optional_bool("jwt")?.unwrap_or(false);

    let client = crate::repo::clients::load_or_err(&state.db, &client_id).await?;
    let owner = crate::repo::clients::owner_public(&state.db, &client_id).await?;
    let redirect_uri = authorize::resolve_redirect(&client, params.get("redirect_uri"))?;
    authorize::validate_scope(&client, &scopes)?;

    let uid = auth
        .uid()
        .ok_or_else(|| ApiError::unauthenticated("User must be authenticated"))?;

    let request_params: BTreeMap<String, String> = params
        .0
        .iter()
        .map(|(k, v)| (k.clone(), v.last().cloned().unwrap_or_default()))
        .collect();

    let mut pending = crate::store::PendingAuthorization {
        client_id: client_id.clone(),
        response_type: response_type.clone(),
        redirect_uri: redirect_uri.clone(),
        scope: scopes.clone(),
        state: state_param.clone(),
        approved: false,
        uid: Some(uid),
        username: auth.username().map(|s| s.to_string()),
        request_params,
    };

    let approved = authorize::is_approved(&state, uid, &client, &scopes).await?;
    pending.approved = approved;

    let mut redirect: Option<String> = None;
    if approved {
        if response_type == "token" {
            redirect = Some(
                implicit_redirect(&state, &auth, &client, &pending, want_jwt, &ctx).await?,
            );
        } else {
            redirect = Some(code_redirect(&state, &auth, &client, &pending, want_jwt).await?);
        }
    }

    let sid = authorize::new_session_id();
    authorize::store_pending(&state, &sid, &pending).await?;

    let base = ctx.base_url(&state);
    let scopes_info = authorize::user_approval_scopes(&state, uid, &client, &scopes).await?;
    let count = state.store.count_client_token(&client_id).await.unwrap_or(0);
    let mut auth_client = AuthorizationClient::from(&with_client_logo(&base, client.clone()));
    auth_client.scopes = Some(scopes_info);
    let response = AuthorizationResponse {
        client: Some(auth_client),
        owner: owner.map(|mut user| {
            if let Some(uid) = user.uid {
                user.avatar = Some(avatar_url(&base, uid));
            }
            user
        }),
        redirect,
        count: Some(count),
        approved,
    };

    let body = serde_json::to_vec(&response)?;
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json; charset=UTF-8")
        .header(
            header::SET_COOKIE,
            format!(
                "{}={}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}",
                authorize::SESSION_COOKIE,
                sid,
                authorize::SESSION_TTL_MS / 1000
            ),
        )
        .body(axum::body::Body::from(body))
        .unwrap())
}

/// `POST /v1/oauth/authorization`
pub async fn authorize_post(
    State(state): State<SharedState>,
    auth: Auth,
    ctx: Ctx,
) -> Result<Response> {
    auth.require_client_role("AUTHORIZE")?;
    let approved = ctx.params.boolean("approved")?;
    let want_jwt = ctx.params.optional_bool("jwt")?.unwrap_or(false);
    let scope_param = authorize::parse_scope(&ctx.params.0.get("scope").cloned().unwrap_or_default());

    let Some(sid) = ctx.cookie(authorize::SESSION_COOKIE) else {
        return Err(ApiError::oauth("Cannot approve uninitialized authorization request."));
    };
    let Some(pending) = authorize::load_pending(&state, &sid).await? else {
        return Err(ApiError::oauth("Cannot approve uninitialized authorization request."));
    };
    if pending.redirect_uri.is_empty() {
        authorize::drop_pending(&state, &sid).await?;
        return Err(ApiError::oauth(
            "Cannot approve request when no redirect URI is provided.",
        ));
    }
    let client = crate::repo::clients::load_or_err(&state.db, &pending.client_id).await?;
    let uid = auth
        .uid()
        .ok_or_else(|| ApiError::unauthenticated("User must be authenticated"))?;

    authorize::update_after_approval(&state, uid, &client, &pending.scope, approved, &scope_param)
        .await?;
    let is_approved = authorize::is_approved(&state, uid, &client, &pending.scope).await?;

    let mut pending = pending;
    pending.approved = is_approved;
    let redirect = if !is_approved {
        authorize::error_redirect(
            &pending.redirect_uri,
            "access_denied",
            "User denied access",
            pending.state.as_deref(),
            pending.response_type == "token",
        )
    } else if pending.response_type == "token" {
        implicit_redirect(&state, &auth, &client, &pending, want_jwt, &ctx).await?
    } else {
        code_redirect(&state, &auth, &client, &pending, want_jwt).await?
    };
    authorize::drop_pending(&state, &sid).await?;

    let response = AuthorizationResponse {
        redirect: Some(redirect),
        approved: is_approved,
        ..Default::default()
    };
    let body = serde_json::to_vec(&response)?;
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json; charset=UTF-8")
        .header(
            header::SET_COOKIE,
            format!("{}=; Path=/; HttpOnly; Max-Age=0", authorize::SESSION_COOKIE),
        )
        .body(axum::body::Body::from(body))
        .unwrap())
}

async fn code_redirect(
    state: &SharedState,
    auth: &Auth,
    client: &Client,
    pending: &crate::store::PendingAuthorization,
    want_jwt: bool,
) -> Result<String> {
    let uid = pending.uid.unwrap_or_default();
    let user = token_service::user_snapshot(&state.db, uid, client.cid_str()).await?;
    let auth_ctx = crate::models::Authentication {
        client_id: client.cid_str().to_string(),
        scope: pending.scope.clone(),
        client_authorities: client.authorities.clone().unwrap_or_default(),
        resource_ids: client.resources.clone().unwrap_or_default(),
        user: Some(user),
        request_params: pending.request_params.clone().into_iter().collect(),
    };
    let code = state.ids.uuid();
    let stored = crate::store::StoredCode {
        auth: auth_ctx,
        code_challenge: pending.request_params.get("code_challenge").cloned(),
        code_challenge_method: pending
            .request_params
            .get("code_challenge_method")
            .cloned(),
    };
    state
        .store
        .store_code(&code, &stored, state.cfg.auth.authorization_code.duration as i64)
        .await?;
    let _ = auth;
    let mut params = vec![("code".to_string(), code)];
    if want_jwt {
        params.push(("jwt".to_string(), "true".to_string()));
    }
    if let Some(state_param) = pending.state.clone() {
        params.push(("state".to_string(), state_param));
    }
    Ok(authorize::append_query(&pending.redirect_uri, &params))
}

async fn implicit_redirect(
    state: &SharedState,
    auth: &Auth,
    client: &Client,
    pending: &crate::store::PendingAuthorization,
    want_jwt: bool,
    ctx: &Ctx,
) -> Result<String> {
    let uid = pending.uid.unwrap_or_default();
    let user = token_service::user_snapshot(&state.db, uid, client.cid_str()).await?;
    let auth_ctx = crate::models::Authentication {
        client_id: client.cid_str().to_string(),
        scope: pending.scope.clone(),
        client_authorities: client.authorities.clone().unwrap_or_default(),
        resource_ids: client.resources.clone().unwrap_or_default(),
        user: Some(user),
        request_params: pending.request_params.clone().into_iter().collect(),
    };
    let mut record = token_service::create_access_token(state, auth_ctx).await?;
    if want_jwt {
        record = to_jwt_async(state, &record).await?;
    }
    let _ = auth;
    let _ = ctx;
    let mut params = vec![
        ("access_token".to_string(), record.access_token.clone()),
        ("token_type".to_string(), "bearer".to_string()),
    ];
    if let Some(state_param) = pending.state.clone() {
        params.push(("state".to_string(), state_param));
    }
    let expires_in = record.expires_in();
    if expires_in > 0 {
        params.push(("expires_in".to_string(), expires_in.to_string()));
    }
    if !pending.scope.is_empty() {
        params.push(("scope".to_string(), pending.scope.join(" ")));
    }
    for (key, value) in record.additional.iter() {
        let rendered = match value {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        params.push((format!("extra_{key}"), rendered));
    }
    Ok(authorize::append_fragment(&pending.redirect_uri, &params))
}

// ----------------------------------------------------------------------------- OIDC

async fn discovery(state: &SharedState, ctx: &Ctx, realm: Option<&str>) -> Value {
    let base = ctx.base_url(state);
    let mut issuer = state.cfg.oidc.issuer.clone();
    if issuer.trim().is_empty() {
        issuer = base.clone();
    }
    let mut authorize_endpoint = state.cfg.oidc.authorize_endpoint.clone();
    if authorize_endpoint.trim().is_empty() {
        authorize_endpoint = format!("{}/authorize", base.trim_end_matches('/'));
    }
    if let Some(realm) = realm {
        if !issuer.ends_with('/') {
            issuer.push('/');
        }
        issuer.push_str(&format!("realms/{realm}"));
    }
    let api = format!("{}/v1", base.trim_end_matches('/'));
    let token_endpoint = match realm {
        Some(realm) => format!("{api}/realms/{realm}/oauth/token"),
        None => format!("{api}/oauth/token"),
    };
    json!({
        "issuer": issuer,
        "authorization_endpoint": authorize_endpoint,
        "token_endpoint": token_endpoint,
        "userinfo_endpoint": format!("{api}/userinfo"),
        "jwks_uri": format!("{api}/jwk"),
        "scopes_supported": ["openid", "profile", "email", "phone"],
        "response_types_supported": ["code", "token", "id_token", "code token", "code id_token", "token id_token", "code token id_token"],
        "response_modes_supported": ["query", "fragment", "form_post"],
        "grant_types_supported": ["authorization_code", "implicit", "refresh_token", "client_credentials"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["RS256"],
        "token_endpoint_auth_methods_supported": ["client_secret_basic", "client_secret_post"],
        "claims_supported": ["sub", "name", "preferred_username", "picture", "email", "email_verified", "phone_number", "phone_number_verified", "gender", "updated_at"],
        "code_challenge_methods_supported": ["S256", "plain"],
        "revocation_endpoint": format!("{api}/token"),
        "introspection_endpoint": format!("{api}/token/validity"),
    })
}

pub async fn openid_configuration(
    State(state): State<SharedState>,
    ctx: Ctx,
) -> Result<Json<Value>> {
    Ok(Json(discovery(&state, &ctx, None).await))
}

pub async fn openid_configuration_realm(
    State(state): State<SharedState>,
    Path(realm): Path<String>,
    ctx: Ctx,
) -> Result<Json<Value>> {
    Ok(Json(discovery(&state, &ctx, Some(&realm)).await))
}

/// `GET/POST /v1/userinfo`
pub async fn userinfo(State(state): State<SharedState>, auth: Auth, ctx: Ctx) -> Result<Json<Value>> {
    let Some(user) = auth.user() else {
        return Err(ApiError::internal("User authentication is required"));
    };
    let scopes = auth.scopes();
    let mut claims = Map::new();
    claims.insert("sub".into(), Value::String(user.username.clone()));
    if scopes.iter().any(|s| s == "profile" || s == "openid") {
        if let Some(nickname) = user.nickname.clone().filter(|n| !n.is_empty()) {
            claims.insert("name".into(), Value::String(nickname));
            claims.insert(
                "preferred_username".into(),
                Value::String(user.username.clone()),
            );
        }
        let base = ctx.base_url(&state);
        claims.insert("picture".into(), Value::String(avatar_url(&base, user.uid)));
        if user.gender != 0 {
            let gender = match user.gender {
                1 => "male",
                2 => "female",
                _ => "other",
            };
            claims.insert("gender".into(), Value::String(gender.to_string()));
        }
        if let Some(updated) = user.updated_at {
            claims.insert("updated_at".into(), Value::from(updated.timestamp()));
        }
    }
    if scopes.iter().any(|s| s == "email") {
        if let Some(email) = user.email.clone().filter(|e| !e.is_empty()) {
            claims.insert("email".into(), Value::String(email));
            claims.insert("email_verified".into(), Value::Bool(true));
        }
    }
    if scopes.iter().any(|s| s == "phone") {
        if let Some(phone) = user.phone.clone().filter(|p| !p.is_empty()) {
            claims.insert("phone_number".into(), Value::String(phone));
            claims.insert("phone_number_verified".into(), Value::Bool(true));
        }
    }
    Ok(Json(Value::Object(claims)))
}
