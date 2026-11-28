use crate::Context;
use crate::api::rate_limited_api_route;
use crate::services::rate_limiter::EndpointIpPolicy;
use axum::{Router, extract::DefaultBodyLimit, routing::post};

mod create;
mod join;

/// Composes anonymous organization registration endpoints.
pub fn router(context: Context) -> Router<Context> {
    let create = rate_limited_api_route("/create", post(create::create).layer(DefaultBodyLimit::max(16 * 1024)), context.rate_limiter.clone(), EndpointIpPolicy::Signup);
    let join = rate_limited_api_route("/join", post(join::join).layer(DefaultBodyLimit::max(16 * 1024)), context.rate_limiter.clone(), EndpointIpPolicy::Join);

    create.merge(join)
}
