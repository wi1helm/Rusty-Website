use crate::Context;
use crate::services::rate_limiter::EndpointIpPolicy;
use axum::{Router, routing::get};

mod join;
mod organization;
mod registration;

pub(super) const REGISTRATION_PATH: &str = "/registration";
pub(super) const ORGANIZATION_PATH: &str = "/organization";
pub(super) const JOIN_PATH: &str = "/join";

/// Composes anonymous organization registration and information pages.
pub fn router(context: Context) -> Router<Context> {
    let join_route = crate::middleware::rate_limit::ip_limited_by_method(get(join::get_page).post(join::accept), context.rate_limiter.clone(), EndpointIpPolicy::PublicPageRead, EndpointIpPolicy::AccountOnboarding);

    Router::new().route(REGISTRATION_PATH, get(registration::get_page)).route(ORGANIZATION_PATH, get(organization::get_page)).route(JOIN_PATH, join_route)
}
