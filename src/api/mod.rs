use crate::Context;
use axum::{
    Router,
    extract::DefaultBodyLimit,
    extract::Request,
    middleware::{self, Next},
    response::Response,
    routing::{MethodRouter, post},
};
use std::sync::Arc;

use crate::services::rate_limiter::{EndpointIpPolicy, RateLimiter};

pub(crate) mod creation;
pub mod error;
pub(crate) mod join;
pub(crate) mod login;
mod protected;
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
        // Public API routes.
        //
        // These do not require an authenticated session.
        // Register each public endpoint through `public_api_route` and choose its IP policy.
        // TODO(AUDIT): [LOW] Provide a secure password recovery flow (AUDIT-008)
        // Problem: No password-reset endpoint or public recovery page is registered.
        // Impact: A user who forgets the owner password cannot regain organization access.
        // Suggested fix: Add single-use, expiring reset tokens, verified delivery, and abuse limits.
        // Reference: Public authentication routes; templates/public/login.html.
        .merge(public_api_route("/organizations/create", post(creation::create).layer(DefaultBodyLimit::max(16 * 1024)), context.rate_limiter.clone(), EndpointIpPolicy::Signup))
        .merge(public_api_route("/join", post(join::join).layer(DefaultBodyLimit::max(16 * 1024)), context.rate_limiter.clone(), EndpointIpPolicy::Join))
        .merge(public_api_route("/auth/login", post(login::login).layer(DefaultBodyLimit::max(16 * 1024)), context.rate_limiter.clone(), EndpointIpPolicy::Login))
        // Protected API routes.
        //
        // The nested router applies authentication middleware to all
        // routes defined inside it.
        .nest("/profile", protected::router(context))
        .layer(middleware::from_fn(mark_as_api_request))
}

/// Registers an anonymous API route only when its IP policy is chosen explicitly.
fn public_api_route(path: &'static str, methods: MethodRouter<Context>, limiter: Arc<RateLimiter>, policy: EndpointIpPolicy) -> Router<Context> {
    Router::new().route(path, crate::middleware::rate_limit::ip_limited(methods, limiter, policy))
}
