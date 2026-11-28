use crate::Context;
use crate::api::rate_limited_api_route;
use crate::auth::middleware::session_required;
use crate::services::rate_limiter::EndpointIpPolicy;
use axum::{Router, extract::DefaultBodyLimit, routing::post};

mod login;
mod logout;

/// Composes anonymous login and session-required logout endpoints.
// TODO(AUDIT): [LOW] Provide a secure password recovery flow (AUDIT-008).
// Use single-use, expiring reset tokens, verified delivery, and abuse limits.
pub fn router(context: Context) -> Router<Context> {
    let login = rate_limited_api_route("/login", post(login::login).layer(DefaultBodyLimit::max(16 * 1024)), context.rate_limiter.clone(), EndpointIpPolicy::Login);
    let logout = session_required(Router::new().route("/logout", post(logout::logout)), &context);

    login.merge(logout)
}
