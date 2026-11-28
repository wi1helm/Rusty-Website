use crate::Context;
use axum::{Router, routing::get};

mod create;
mod organization;

pub(super) const CREATE_PATH: &str = "/create";
pub(super) const ORGANIZATION_PATH: &str = "/organization";

/// Composes anonymous organization registration and information pages.
pub fn router() -> Router<Context> {
    Router::new().route(CREATE_PATH, get(create::get_page)).route(ORGANIZATION_PATH, get(organization::get_page))
}
