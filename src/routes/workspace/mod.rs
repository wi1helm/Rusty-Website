use crate::Context;
use crate::auth::middleware::session_required;
use axum::{Router, routing::get};

mod dashboard;

pub(super) const DASHBOARD_PATH: &str = "/dashboard";

/// Composes pages for the signed-in organization workspace.
pub fn router(context: Context) -> Router<Context> {
    session_required(Router::new().route(DASHBOARD_PATH, get(dashboard::get_page)), &context)
}
