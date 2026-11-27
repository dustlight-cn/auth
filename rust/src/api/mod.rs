//! HTTP layer: routers and handlers.

pub mod clients;
pub mod code;
pub mod docs;
pub mod extract;
pub mod oauth;
pub mod rbac;
pub mod users;

use axum::routing::{delete, get, post, put};
use axum::{Router, response::IntoResponse};
use tower_http::cors::{AllowOrigin, CorsLayer};

use crate::error::ApiError;
use crate::state::SharedState;

async fn not_found() -> impl IntoResponse {
    ApiError::not_found()
}

pub fn router(state: SharedState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::mirror_request())
        .allow_credentials(true)
        .allow_methods([
            axum::http::Method::GET,
            axum::http::Method::POST,
            axum::http::Method::PUT,
            axum::http::Method::PATCH,
            axum::http::Method::DELETE,
            axum::http::Method::OPTIONS,
            axum::http::Method::HEAD,
        ])
        // A wildcard is not allowed together with credentials: list the headers we accept.
        .allow_headers([
            axum::http::header::AUTHORIZATION,
            axum::http::header::CONTENT_TYPE,
            axum::http::header::ACCEPT,
            axum::http::header::ORIGIN,
            axum::http::header::COOKIE,
            axum::http::header::CACHE_CONTROL,
            axum::http::header::PRAGMA,
            axum::http::HeaderName::from_static("x-requested-with"),
            axum::http::HeaderName::from_static("x-forwarded-proto"),
            axum::http::HeaderName::from_static("x-forwarded-host"),
        ])
        .expose_headers([
            axum::http::header::LOCATION,
            axum::http::header::SET_COOKIE,
            axum::http::header::CONTENT_TYPE,
        ]);

    let app = Router::new()
        // ---------------------------------------------------------------- tokens
        .route("/v1/token", post(oauth::grant_default_token).delete(oauth::delete_token))
        .route(
            "/v1/token/validity",
            get(oauth::token_validity).post(oauth::token_validity_post),
        )
        .route("/v1/oauth/token", post(oauth::grant_oauth_token))
        .route(
            "/v1/realms/{realm}/oauth/token",
            post(oauth::grant_oauth_token_realm),
        )
        .route("/v1/jws", get(oauth::get_jws).post(oauth::grant_jws))
        .route("/v1/jwk", get(oauth::get_jwk))
        .route("/v1/api-doc", get(docs::api_doc))
        .route("/v1/api-doc.yaml", get(docs::api_doc_yaml))
        .route("/v1/swagger-ui", get(docs::swagger_ui))
        .route("/v1/swagger-ui/index.html", get(docs::swagger_ui))
        .route(
            "/v1/oauth/authorization",
            get(oauth::authorize_get).post(oauth::authorize_post),
        )
        .route(
            "/.well-known/openid-configuration",
            get(oauth::openid_configuration),
        )
        .route(
            "/realms/{realm}/.well-known/openid-configuration",
            get(oauth::openid_configuration_realm),
        )
        .route("/v1/userinfo", get(oauth::userinfo).post(oauth::userinfo))
        // ---------------------------------------------------------------- verification codes
        .route("/v1/code/registration", post(code::registration_email))
        .route("/v1/code/registration/email", post(code::registration_email))
        .route("/v1/code/registration/phone", post(code::registration_phone))
        .route("/v1/code/email", post(code::change_email))
        .route("/v1/code/phone", post(code::change_phone))
        .route("/v1/code/password/email", post(code::reset_password_email))
        .route("/v1/code/password/phone", post(code::reset_password_phone))
        // ---------------------------------------------------------------- current user
        .route("/v1/user", get(users::current_user).post(users::register))
        .route("/v1/user/password", put(users::change_own_password))
        .route("/v1/password", put(users::reset_password))
        .route("/v1/user/email", put(users::change_own_email))
        .route("/v1/user/phone", put(users::change_own_phone))
        .route("/v1/username/{username}", get(users::username_exists))
        .route("/v1/email/{email}", get(users::email_exists))
        .route("/v1/phone/{phone}", get(users::phone_exists))
        // ---------------------------------------------------------------- users
        .route("/v1/users", get(users::list_users).post(users::create_user))
        .route("/v1/users/{uid}", get(users::get_user).delete(users::delete_user))
        .route("/v1/users/{uid}/password", put(users::update_user_password))
        .route("/v1/users/{uid}/unlock-at", put(users::update_user_unlock_at))
        .route("/v1/users/{uid}/expired-at", put(users::update_user_expired_at))
        .route("/v1/users/{uid}/ban", put(users::update_user_enabled))
        .route("/v1/users/{uid}/email", put(users::update_user_email))
        .route("/v1/users/{uid}/phone", put(users::update_user_phone))
        .route("/v1/users/{uid}/gender", put(users::update_user_gender))
        .route("/v1/users/{uid}/nickname", put(users::update_user_nickname))
        .route(
            "/v1/users/{uid}/avatar",
            get(users::get_user_avatar).put(users::update_user_avatar),
        )
        .route(
            "/v1/users/{uid}/roles",
            get(rbac::list_user_roles)
                .put(rbac::set_user_roles)
                .delete(rbac::delete_user_roles),
        )
        .route("/v1/users/{uid}/role-clients", get(rbac::list_user_role_clients))
        .route(
            "/v1/users/{uid}/clients/{cid}/roles",
            get(rbac::list_user_client_roles)
                .put(rbac::set_user_client_roles)
                .delete(rbac::delete_user_client_roles),
        )
        // ---------------------------------------------------------------- clients
        .route(
            "/v1/clients",
            get(clients::list_clients)
                .post(clients::create_client)
                .delete(clients::delete_clients),
        )
        .route(
            "/v1/clients/{cid}",
            get(clients::get_client).delete(clients::delete_client),
        )
        .route("/v1/clients/{cid}/secret", put(clients::update_secret))
        .route("/v1/clients/{cid}/name", put(clients::update_name))
        .route("/v1/clients/{cid}/description", put(clients::update_description))
        .route("/v1/clients/{cid}/redirect", put(clients::update_redirect))
        .route("/v1/clients/{cid}/status", put(clients::update_status))
        .route(
            "/v1/clients/{cid}/access-token-validity",
            put(clients::update_access_token_validity),
        )
        .route(
            "/v1/clients/{cid}/refresh-token-validity",
            put(clients::update_refresh_token_validity),
        )
        .route(
            "/v1/clients/{cid}/logo",
            get(clients::get_logo).put(clients::update_logo),
        )
        .route(
            "/v1/clients/{cid}/members",
            put(clients::add_members).delete(clients::remove_members),
        )
        .route(
            "/v1/clients/{cid}/authorities",
            get(clients::list_client_authorities)
                .put(clients::set_client_authorities)
                .delete(clients::delete_client_authorities),
        )
        .route(
            "/v1/clients/{cid}/scopes",
            get(clients::list_client_scopes)
                .put(clients::add_scopes)
                .delete(clients::remove_scopes),
        )
        .route(
            "/v1/clients/{cid}/types",
            get(clients::list_client_types)
                .put(clients::add_types)
                .delete(clients::remove_types),
        )
        .route(
            "/v1/users/{uid}/clients",
            get(clients::list_user_clients)
                .post(clients::create_user_client)
                .delete(clients::delete_user_clients),
        )
        .route(
            "/v1/users/{uid}/clients/{cid}",
            get(clients::get_user_client).delete(clients::delete_user_client),
        )
        .route(
            "/v1/users/{uid}/clients/{cid}/secret",
            put(clients::update_user_secret),
        )
        .route(
            "/v1/users/{uid}/clients/{cid}/name",
            put(clients::update_user_name),
        )
        .route(
            "/v1/users/{uid}/clients/{cid}/description",
            put(clients::update_user_description),
        )
        .route(
            "/v1/users/{uid}/clients/{cid}/redirect",
            put(clients::update_user_redirect),
        )
        .route(
            "/v1/users/{uid}/clients/{cid}/logo",
            get(clients::get_user_logo).put(clients::update_user_logo),
        )
        .route(
            "/v1/users/{uid}/clients/{cid}/members",
            put(clients::add_user_members).delete(clients::remove_user_members),
        )
        .route(
            "/v1/users/{uid}/clients/{cid}/authorities",
            get(clients::list_user_client_authorities),
        )
        .route(
            "/v1/users/{uid}/clients/{cid}/scopes",
            get(clients::list_user_client_scopes)
                .put(clients::add_user_scopes)
                .delete(clients::remove_user_scopes),
        )
        .route(
            "/v1/users/{uid}/clients/{cid}/types",
            get(clients::list_user_client_types)
                .put(clients::add_user_types)
                .delete(clients::remove_user_types),
        )
        // ---------------------------------------------------------------- rbac
        .route(
            "/v1/roles",
            get(rbac::list_roles)
                .put(rbac::set_roles)
                .delete(rbac::delete_roles),
        )
        .route(
            "/v1/roles/{rid}/authorities",
            get(rbac::list_role_authorities)
                .put(rbac::set_role_authorities)
                .delete(rbac::delete_role_authorities),
        )
        .route(
            "/v1/authorities",
            get(rbac::list_authorities)
                .put(rbac::set_authorities)
                .delete(rbac::delete_authorities),
        )
        .route(
            "/v1/scopes",
            get(rbac::list_scopes)
                .put(rbac::set_scopes)
                .delete(rbac::delete_scopes),
        )
        .route(
            "/v1/types",
            get(rbac::list_types)
                .put(rbac::set_types)
                .delete(rbac::delete_types),
        )
        .fallback(not_found)
        .layer(cors)
        .with_state(state);

    app
}