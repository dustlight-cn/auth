//! Dustlight Auth -- OAuth2.1 / OpenID Connect authorization server and user center.
//!
//! Rust rewrite of the legacy Spring Boot service (`auth-service` + `auth-core`).
//! The public HTTP contract, error codes and JSON payloads are kept compatible with the
//! original implementation so the existing `auth-ui` front-end keeps working unchanged.

pub mod api;
pub mod config;
pub mod db;
pub mod error;
pub mod ids;
pub mod models;
pub mod oauth;
pub mod repo;
pub mod security;
pub mod services;
pub mod state;
pub mod store;