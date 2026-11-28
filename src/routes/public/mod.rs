use crate::{
    Context,
    services::rate_limiter::{EndpointIpPolicy, RateLimiter},
};
use axum::{Router, routing::get};
use std::sync::Arc;
mod creation;
mod join;
mod login;
mod organization;
mod profile;

pub(super) const LOGIN_PATH: &str = "/login";
pub(super) const CREATE_PATH: &str = "/create";
pub(super) const JOIN_PATH: &str = "/join";
pub(super) const ORGANIZATION_PATH: &str = "/organization";

/// Routes for pages that are publicly accessible without authentication.
///
/// Organization profiles are exposed at the root using their unique slug,
/// for example `/obama-robotics`.
pub fn router(rate_limiter: Arc<RateLimiter>) -> Router<Context> {
    Router::new().route(LOGIN_PATH, get(login::get_page)).route(CREATE_PATH, get(creation::get_page)).route(JOIN_PATH, get(join::get_page)).route(ORGANIZATION_PATH, get(organization::get_page)).route("/{slug}", crate::middleware::rate_limit::ip_limited(get(profile::get_page), rate_limiter, EndpointIpPolicy::PublicResourceRead))
}
