//! Dustlight Auth v2 -- organizations, OAuth 2.1 and OpenID Connect.

// Query rows are returned as tuples and a few repository helpers take many bind parameters;
// splitting those up would only add noise without improving readability.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

pub mod api;
pub mod authn;
pub mod authz;
pub mod config;
pub mod db;
pub mod error;
pub mod ids;
pub mod jwt;
pub mod mail;
pub mod models;
pub mod oauth;
pub mod repo;
pub mod settings;
pub mod sms;
pub mod state;
pub mod storage;
pub mod store;
pub mod throttle;
