use crate::Context;
use crate::api::rate_limited_api_route;
use crate::services::rate_limiter::EndpointIpPolicy;
use axum::{Router, extract::DefaultBodyLimit, routing::post};

mod registration;

/// Composes anonymous organization registration endpoints.
pub fn router(context: Context) -> Router<Context> {
    rate_limited_api_route("/registration", post(registration::register).layer(DefaultBodyLimit::max(16 * 1024)), context.rate_limiter.clone(), EndpointIpPolicy::AccountOnboarding)
}
