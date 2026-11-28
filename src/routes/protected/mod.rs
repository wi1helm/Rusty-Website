use axum::{
    Router, middleware,
    routing::{get, post},
};

use crate::Context;
use crate::auth::middleware::{AuthState, require_auth};
use axum::extract::FromRef;

mod dashboard;
mod members;
mod profile;

pub(super) const DASHBOARD_PATH: &str = "/dashboard";
pub(super) const PROFILE_PATH: &str = "/profile";
pub(super) const MEMBERS_PATH: &str = "/members";
const INVITATIONS_PATH: &str = "/members/invitations";

/// Routes that require an authenticated session.
///
/// The authentication middleware is attached to this router, meaning every
/// route defined here must have a valid session before its handler is called.
///
/// This lets us avoid adding authentication logic to every individual
/// protected handler.
pub fn router(context: Context) -> Router<Context> {
    let auth_state = AuthState::from_ref(&context);

    Router::new().route(DASHBOARD_PATH, get(dashboard::get_page)).route(PROFILE_PATH, get(profile::get_page)).route(MEMBERS_PATH, get(members::get_page)).route(INVITATIONS_PATH, post(members::create_invitation)).layer(middleware::from_fn_with_state(auth_state, require_auth))
}
