use crate::Context;
use crate::auth::middleware::session_required;
use axum::{Router, routing::get};

mod dashboard;
mod members;

pub(super) const DASHBOARD_PATH: &str = "/dashboard";
pub(super) const MEMBERS_PATH: &str = "/members";
const INVITATIONS_PATH: &str = "/members/invitations";

/// Composes pages for the signed-in organization workspace.
pub fn router(context: Context) -> Router<Context> {
    let workspace = Router::new().route(DASHBOARD_PATH, get(dashboard::get_page)).route(MEMBERS_PATH, get(members::get_page)).route(INVITATIONS_PATH, axum::routing::post(members::create_invitation));

    session_required(workspace, &context)
}
