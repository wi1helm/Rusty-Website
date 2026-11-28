use crate::Context;
use axum::{Router, routing::get};

mod login;

pub(super) const LOGIN_PATH: &str = "/login";

/// Composes anonymous authentication pages.
pub fn router() -> Router<Context> {
    Router::new().route(LOGIN_PATH, get(login::get_page))
}
