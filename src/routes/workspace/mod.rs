use crate::Context;
use crate::auth::middleware::session_required;
use crate::services::rate_limiter::EndpointIpPolicy;
use axum::{
    Router,
    routing::{get, post},
};

mod dashboard;
mod members;
mod settings;

pub(super) const DASHBOARD_PATH: &str = "/dashboard";
pub(super) const MEMBERS_PATH: &str = "/members";
pub(super) const SETTINGS_PATH: &str = "/settings";

/// Composes pages for the signed-in organization workspace.
pub fn router(context: Context) -> Router<Context> {
    session_required(
        Router::new()
            .route(DASHBOARD_PATH, get(dashboard::get_page))
            .route(MEMBERS_PATH, get(members::get_page))
            .route("/members/invitations", crate::middleware::rate_limit::ip_limited(post(members::create_invitation), context.rate_limiter.clone(), EndpointIpPolicy::Signup))
            .route("/members/invitations/{invitation_id}/revoke", post(members::revoke_invitation))
            .route("/members/{member_id}/role", post(members::change_role))
            .route("/members/{member_id}/remove", post(members::remove_member))
            .route(SETTINGS_PATH, get(settings::get_page))
            .route("/settings/slug", post(settings::update_slug)),
        &context,
    )
}
