use crate::Context;
use crate::services::rate_limiter::EndpointIpPolicy;
use axum::{Router, routing::get};

mod create;
mod invitations;
mod organization;

pub(super) const CREATE_PATH: &str = "/create";
pub(super) const ORGANIZATION_PATH: &str = "/organization";
pub(super) const JOIN_PATH: &str = "/join";

/// Composes anonymous organization registration and information pages.
pub fn router(context: Context) -> Router<Context> {
    Router::new().route(CREATE_PATH, get(create::get_page)).route(ORGANIZATION_PATH, get(organization::get_page)).route("/join/{code}", crate::middleware::rate_limit::ip_limited(get(invitations::get_page).post(invitations::accept), context.rate_limiter.clone(), EndpointIpPolicy::Signup))
}
