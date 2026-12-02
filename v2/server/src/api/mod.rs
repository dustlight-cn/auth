//! HTTP layer.

pub mod admin;
pub mod apps;
pub mod auth;
pub mod captcha;
pub mod docs;
pub mod files;
pub mod groups;
mod health;
pub mod me;
pub mod password;
mod phone;
pub mod resources;
mod settings;

use std::collections::BTreeMap;

use axum::extract::{FromRequest, Request};
use axum::http::header;
use axum::response::IntoResponse;
use axum::routing::{delete, get, patch, post, put};
use axum::Router;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};

use crate::error::{code, ApiError, Result};
use crate::state::SharedState;

/// `Json` extractor that reports failures with the project error envelope instead of axum's
/// default 422 payload.
pub struct AppJson<T>(pub T);

impl<T, S> FromRequest<S> for AppJson<T>
where
    T: serde::de::DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        use axum::extract::rejection::JsonRejection;
        // reject oversized bodies before buffering them, with the project envelope
        const MAX_BODY: usize = 2 * 1024 * 1024;
        if let Some(length) = req
            .headers()
            .get(axum::http::header::CONTENT_LENGTH)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<usize>().ok())
        {
            if length > MAX_BODY {
                return Err(ApiError::payload_too_large(format!(
                    "request body exceeds {} bytes",
                    MAX_BODY
                )));
            }
        }
        match axum::Json::<T>::from_request(req, state).await {
            Ok(axum::Json(value)) => Ok(AppJson(value)),
            Err(rejection) => {
                let message = match rejection {
                    JsonRejection::JsonDataError(err) => err.body_text(),
                    JsonRejection::JsonSyntaxError(err) => err.body_text(),
                    JsonRejection::MissingJsonContentType(_) => {
                        "Content-Type must be application/json".to_string()
                    }
                    other => other.body_text(),
                };
                Err(ApiError::details(code::INPUT_INVALID, message))
            }
        }
    }
}

/// Query string + `application/x-www-form-urlencoded` body, merged.
pub struct Params(pub BTreeMap<String, String>);

impl Params {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(|v| v.as_str())
    }

    pub fn required(&self, key: &str) -> Result<String> {
        self.get(key)
            .filter(|v| !v.is_empty())
            .map(|v| v.to_string())
            .ok_or_else(|| {
                ApiError::details(code::INPUT_INVALID, format!("Missing parameter: {key}"))
            })
    }

    pub fn bool(&self, key: &str) -> bool {
        matches!(self.get(key), Some("true") | Some("1") | Some("yes"))
    }
}

impl FromRequest<SharedState> for Params {
    type Rejection = ApiError;

    async fn from_request(req: Request, _state: &SharedState) -> Result<Self, Self::Rejection> {
        let (parts, body) = req.into_parts();
        let mut map = BTreeMap::new();
        if let Some(query) = parts.uri.query() {
            for (k, v) in url::form_urlencoded::parse(query.as_bytes()) {
                map.insert(k.into_owned(), v.into_owned());
            }
        }
        let content_type = parts
            .headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if content_type.starts_with("application/x-www-form-urlencoded") {
            let bytes = axum::body::to_bytes(body, 1024 * 1024)
                .await
                .map_err(|e| ApiError::input_invalid(format!("Cannot read body: {e}")))?;
            for (k, v) in url::form_urlencoded::parse(&bytes) {
                map.insert(k.into_owned(), v.into_owned());
            }
        }
        Ok(Params(map))
    }
}


/// `GET /`, `/login`, `/register`, `/forgot-password`, `/reset-password` -- the console used to
/// live on this origin. When `AUTH_CONSOLE_URL` points at a static deployment, redirect there
/// so old bookmarks and links from other apps keep working.
async fn console_redirect(
    axum::extract::State(state): axum::extract::State<SharedState>,
    uri: axum::http::Uri,
) -> axum::response::Response {
    let base = state.cfg.server.console_url.trim_end_matches('/');
    if base.is_empty() {
        return (axum::http::StatusCode::NOT_FOUND, "not found").into_response();
    }
    let path = uri.path_and_query().map(|p| p.as_str()).unwrap_or("/");
    (
        axum::http::StatusCode::FOUND,
        [(header::LOCATION, format!("{base}{path}"))],
    )
        .into_response()
}

async fn method_not_allowed() -> impl IntoResponse {
    ApiError::method_not_allowed()
}

async fn not_found() -> impl IntoResponse {
    ApiError::not_found()
}

pub fn router(state: SharedState) -> Router {
    // Restrict origins when the deployment lists them; otherwise keep mirroring so every
    // registered client app keeps working out of the box.
    let allow_origin = if state.cfg.server.cors_origins.is_empty() {
        AllowOrigin::mirror_request()
    } else {
        AllowOrigin::list(
            state
                .cfg
                .server
                .cors_origins
                .iter()
                .filter_map(|origin| origin.parse::<axum::http::HeaderValue>().ok()),
        )
    };
    let cors = CorsLayer::new()
        .allow_origin(allow_origin)
        .allow_methods([
            axum::http::Method::GET,
            axum::http::Method::POST,
            axum::http::Method::PATCH,
            axum::http::Method::PUT,
            axum::http::Method::DELETE,
            axum::http::Method::OPTIONS,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            header::ACCEPT,
            header::ORIGIN,
            header::COOKIE,
            header::CACHE_CONTROL,
            axum::http::HeaderName::from_static("x-requested-with"),
            axum::http::HeaderName::from_static("x-forwarded-proto"),
            axum::http::HeaderName::from_static("x-forwarded-host"),
        ])
        .expose_headers([header::LOCATION, header::SET_COOKIE, header::CONTENT_TYPE]);

    Router::new()
        // ------------------------------------------------------------ oauth / oidc
        .route(
            "/oauth/authorize",
            get(crate::oauth::authorize_get).post(crate::oauth::authorize_post),
        )
        .route("/oauth/token", post(crate::oauth::token_endpoint))
        .route("/oauth/register", post(crate::oauth::register_client))
        // v1 clients (Rancher among them) were configured with these paths; keep them working.
        .route("/v1/oauth/token", post(crate::oauth::token_endpoint))
        .route("/oauth/logout", get(crate::oauth::end_session))
        .route("/oauth/revoke", post(crate::oauth::revoke))
        .route("/oauth/introspect", post(crate::oauth::introspect))
        .route(
            "/userinfo",
            get(crate::oauth::userinfo).post(crate::oauth::userinfo),
        )
        .route(
            "/v1/userinfo",
            get(crate::oauth::userinfo).post(crate::oauth::userinfo),
        )
        .route("/jwks", get(crate::oauth::jwks))
        .route("/v1/jwk", get(crate::oauth::jwks))
        .route(
            "/.well-known/openid-configuration",
            get(crate::oauth::discovery),
        )
        .route(
            "/.well-known/oauth-authorization-server",
            get(crate::oauth::discovery),
        )
        // ------------------------------------------------------------ auth
        .route("/v2/auth/config", get(captcha::public_config))
        .route("/healthz", get(health::healthz))
        .route("/readyz", get(health::readyz))
        .route("/v2/auth/available", get(auth::available))
        .route("/v2/auth/captcha", get(captcha::issue))
        .route("/v2/auth/register", post(auth::register))
        .route("/v2/auth/login", post(auth::login))
        .route("/v2/auth/logout", post(auth::logout))
        .route("/v2/auth/password/forgot", post(password::forgot_password))
        .route("/v2/auth/password/reset", post(password::reset_password))
        .route("/v2/auth/phone/code", post(phone::request_code))
        .route("/v2/auth/phone/verify", post(phone::verify))
        .route("/v2/auth/phone/reset", post(phone::reset))
        .route("/v2/auth/email/code", post(password::request_email_code))
        .route("/v2/auth/email/verify", post(password::verify_email))
        // ------------------------------------------------------------ me
        .route("/v2/me", get(me::get_me).patch(me::patch_me))
        .route("/v2/me/password", put(me::change_password))
        .route("/v2/me/groups", get(me::my_groups))
        .route("/v2/me/grants", get(me::my_grants))
        .route("/v2/me/grants/{grant_id}", delete(me::revoke_grant))
        .route("/v2/me/sessions", get(me::my_sessions))
        .route("/v2/me/sessions/{sid}", delete(me::revoke_session))
        // ------------------------------------------------------------ groups
        .route(
            "/v2/groups",
            get(groups::list_groups).post(groups::create_group),
        )
        .route(
            "/v2/groups/{gid}",
            get(groups::get_group)
                .patch(groups::update_group)
                .delete(groups::delete_group),
        )
        .route(
            "/v2/groups/{gid}/logo",
            get(files::get_group_logo)
                .put(files::put_group_logo)
                .delete(files::delete_group_logo),
        )
        .route("/v2/groups/{gid}/members", get(groups::list_members))
        .route(
            "/v2/groups/{gid}/members/{uid}",
            put(groups::add_member).delete(groups::remove_member),
        )
        .route(
            "/v2/groups/{gid}/apps",
            get(apps::list_group_apps).post(apps::create_group_app),
        )
        // ------------------------------------------------------------ apps
        .route(
            "/v2/apps",
            get(apps::list_my_apps).post(apps::create_personal_app),
        )
        .route(
            "/v2/apps/{aid}",
            get(apps::get_app)
                .patch(apps::update_app)
                .delete(apps::delete_app),
        )
        .route("/v2/apps/{aid}/secret", put(apps::rotate_secret))
        .route(
            "/v2/apps/{aid}/logo",
            get(files::get_logo)
                .put(files::put_logo)
                .delete(files::delete_logo),
        )
        .route(
            "/v2/users/{uid}/avatar",
            get(files::get_avatar)
                .put(files::put_avatar)
                .delete(files::delete_avatar),
        )
        // ------------------------------------------------------------ platform admin
        .route("/v2/admin/users", get(admin::list_users))
        .route(
            "/v2/admin/users/{uid}",
            patch(admin::set_user_status).delete(admin::delete_user),
        )
        .route("/v2/admin/groups", get(admin::list_groups))
        .route("/v2/users/{uid}", get(me::user_profile))
        .route(
            "/v2/apps/by-client-id/{client_id}",
            get(apps::app_by_client_id),
        )
        .route("/", get(console_redirect))
        .route("/login", get(console_redirect))
        .route("/register", get(console_redirect))
        .route("/forgot-password", get(console_redirect))
        .route("/reset-password", get(console_redirect))
        .route("/v2/site/icon", get(settings::get_site_icon))
        .route(
            "/v2/admin/site-icon",
            put(settings::put_site_icon).delete(settings::delete_site_icon),
        )
        .route("/v2/admin/mail/test", post(settings::test_mail))
        .route("/v2/admin/audit-logs", get(admin::audit_logs))
        .route(
            "/v2/admin/resources",
            get(resources::list_resources)
                .put(resources::upsert_resource)
                .delete(resources::delete_resource),
        )
        .route(
            "/v2/admin/settings",
            get(settings::get_settings).patch(settings::patch_settings),
        )
        .route("/v2/apps/{aid}/grants", get(apps::list_app_grants))
        .route("/v2/openapi.json", get(docs::openapi))
        .method_not_allowed_fallback(method_not_allowed)
        .fallback(not_found)
        .layer(tower_http::request_id::SetRequestIdLayer::new(
            axum::http::HeaderName::from_static("x-request-id"),
            tower_http::request_id::MakeRequestUuid,
        ))
        .layer(tower_http::request_id::PropagateRequestIdLayer::new(
            axum::http::HeaderName::from_static("x-request-id"),
        ))
        .layer(CatchPanicLayer::custom(|_| {
            ApiError::internal("unexpected server error").into_response()
        }))
        .layer(cors)
        .with_state(state)
}
