// routes/mod.rs (top-level router)
//! Top-level HTTP router.
//!
//! Combines the HTML page routes (server-rendered pages the browser
//! navigates to directly) with the `/api/*` routes (form submission
//! targets that perform actions like registration/login/join), and serves static assets.

use crate::routes::root::home;
use crate::{Context, api, services::rate_limiter::EndpointIpPolicy};
use axum::{
    Router, middleware,
    response::Response,
    routing::{get, post},
};
use tower_http::services::{ServeDir, ServeFile};

mod auth;
pub(crate) mod errors;
mod images;
mod language;
mod organizations;
pub(crate) mod profile;
pub mod root;
mod workspace;

const API_PATH: &str = "/api";
const IMAGES_PATH: &str = "/images/{*key}";
const ASSETS_PATH: &str = "/assets";

pub(crate) fn is_reserved_organization_slug(slug: &str) -> bool {
    [auth::LOGIN_PATH, organizations::REGISTRATION_PATH, organizations::ORGANIZATION_PATH, workspace::DASHBOARD_PATH, workspace::MEMBERS_PATH, workspace::SETTINGS_PATH, organizations::JOIN_PATH, profile::PROFILE_PATH, language::LANGUAGE_PATH, API_PATH, IMAGES_PATH, ASSETS_PATH].iter().any(|path| path.strip_prefix('/').and_then(|path| path.split('/').next()) == Some(slug))
}

/// Builds the complete application router.
///
/// `context` is attached once here via `.with_state(...)`, which is why
/// this function, unlike `api::router()`, returns a plain `Router` rather
/// than `Router<Context>`. Handlers extract only the dependencies they need
/// from this root state through `FromRef`.
pub fn router(context: Context) -> Router {
    Router::new()
        .route("/", get(home::get_page))
        .route(language::LANGUAGE_PATH, post(language::set_language))
        .merge(auth::router())
        .merge(organizations::router(context.clone()))
        .merge(profile::router(context.clone()))
        .merge(workspace::router(context.clone()))
        .nest(API_PATH, api::router(context.clone()))
        .route(IMAGES_PATH, crate::middleware::rate_limit::ip_limited(get(images::get_image), context.rate_limiter.clone(), EndpointIpPolicy::PublicResourceRead))
        .route_service("/favicon.ico", ServeFile::new("frontend/static/favicon.svg"))
        // Expose the local frontend asset directory as `/assets/*` over HTTP.
        // The URL path is intentionally `/assets` rather than `/static` so the
        // filesystem layout stays an internal implementation detail.
        // For example: `/assets/shared/styles.css` -> `frontend/static/shared/styles.css`.
        .nest_service(ASSETS_PATH, ServeDir::new("frontend/static"))
        .fallback(not_found_page)
        .with_state(context)
        .layer(middleware::from_fn(crate::middleware::csrf::csrf_protection))
        .layer(middleware::from_fn(crate::middleware::error_handling::normalize_api_errors))
        .layer(middleware::from_fn(crate::middleware::error_handling::normalize_browser_errors))
        .layer(middleware::map_response(crate::middleware::security_headers::add_security_headers))
}

async fn not_found_page(locale: crate::localization::Locale) -> Response {
    errors::not_found::get_page(locale)
}
