//! OpenAPI documentation endpoints.
//!
//! The legacy service generated the document at runtime with SpringDoc and served it at
//! `/v1/api-doc`, `/v1/api-doc.yaml` and `/v1/swagger-ui`. Phase 1 serves the v1 contract
//! snapshot (`openapi/auth-v1.json`, identical to the Java service output) and a Swagger UI
//! page pointing at it; generating the document from the Rust handlers is a phase 2 task
//! tracked in `docs/rust-rewrite/README.md`.

use axum::Json;
use axum::http::{StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use serde_json::Value;

use crate::error::Result;

const SPEC: &str = include_str!("../../openapi/auth-v1.json");

/// `GET /v1/api-doc`
pub async fn api_doc() -> Response {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json; charset=UTF-8")],
        SPEC,
    )
        .into_response()
}

/// `GET /v1/api-doc.yaml`
pub async fn api_doc_yaml() -> Result<Response> {
    let value: Value = serde_json::from_str(SPEC)?;
    let yaml = serde_yaml::to_string(&value).unwrap_or_default();
    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/yaml; charset=UTF-8")],
        yaml,
    )
        .into_response())
}

/// `GET /v1/swagger-ui` (and `/v1/swagger-ui/index.html`)
pub async fn swagger_ui() -> Html<&'static str> {
    Html(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8"/>
  <meta name="viewport" content="width=device-width, initial-scale=1"/>
  <title>Auth Service - Swagger UI</title>
  <link rel="stylesheet" href="https://unpkg.com/swagger-ui-dist@5/swagger-ui.css"/>
  <style>body{margin:0;background:#fafafa}</style>
</head>
<body>
<div id="swagger-ui"></div>
<script src="https://unpkg.com/swagger-ui-dist@5/swagger-ui-bundle.js" crossorigin></script>
<script>
  window.ui = SwaggerUIBundle({
    url: '/v1/api-doc',
    dom_id: '#swagger-ui',
    deepLinking: true,
    persistAuthorization: true,
    withCredentials: true,
  });
</script>
</body>
</html>"#,
    )
}

/// `GET /v1/api-doc` as JSON when a client explicitly asks for `application/json`.
pub async fn api_doc_json() -> Json<Value> {
    Json(serde_json::from_str(SPEC).unwrap_or(Value::Null))
}