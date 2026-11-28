use crate::Context;
use axum::{
    Router,
    extract::Request,
    middleware::{self, Next},
    response::Response,
    routing::MethodRouter,
};
use std::sync::Arc;

use crate::services::rate_limiter::{EndpointIpPolicy, RateLimiter};

mod auth;
pub mod error;
mod organizations;
mod profile;
pub(crate) mod response;
pub(crate) mod validation;

#[derive(Clone)]
pub(crate) struct ApiRequest;

pub(crate) async fn mark_as_api_request(mut request: Request, next: Next) -> Response {
    request.extensions_mut().insert(ApiRequest);
    next.run(request).await
}

/// Builds the `/api/*` routes.
///
/// Returns a `Router<Context>` rather than a fully built `Router` because
/// this is nested into the top-level router, which is the one that
/// actually attaches `Context` via `.with_state(...)`.
pub fn router(context: Context) -> Router<Context> {
    Router::new()
        // Each domain router chooses the appropriate access requirement for its endpoints.
        .nest("/auth", auth::router(context.clone()))
        .nest("/organizations", organizations::router(context.clone()))
        .nest("/profile", profile::router(context))
        .layer(middleware::from_fn(mark_as_api_request))
}

/// Registers an API route with an explicit IP rate-limit policy.
pub(super) fn rate_limited_api_route(path: &'static str, methods: MethodRouter<Context>, limiter: Arc<RateLimiter>, policy: EndpointIpPolicy) -> Router<Context> {
    Router::new().route(path, crate::middleware::rate_limit::ip_limited(methods, limiter, policy))
}
