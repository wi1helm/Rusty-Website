use crate::Context;
use crate::auth::middleware::session_required;
use crate::services::rate_limiter::EndpointIpPolicy;
use axum::{Router, routing::get};

mod edit;
mod view;

pub use crate::services::profile::ProfileView;

pub(super) const PROFILE_PATH: &str = "/profile";

/// Composes anonymous profile viewing and session-required profile editing pages.
pub fn router(context: Context) -> Router<Context> {
    let profile_view = Router::<Context>::new().route("/{slug}", crate::middleware::rate_limit::ip_limited(get(view::get_page), context.rate_limiter.clone(), EndpointIpPolicy::PublicResourceRead));
    let profile_editor = session_required(Router::<Context>::new().route(PROFILE_PATH, get(edit::get_page)), &context);

    profile_view.merge(profile_editor)
}
