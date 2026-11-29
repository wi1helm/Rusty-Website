mod api;
mod app;
mod auth;
mod config;
mod middleware;
mod routes;
mod services;
mod storage;

use axum::extract::FromRef;
use std::sync::Arc;

#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("Application error: {error:#}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    // Load and validate application configuration.
    let config = config::AppConfig::from_env()?;

    // Initialize logging.
    tracing_subscriber::fmt().with_env_filter(&config.log_filter).init();
    tracing::info!(environment = ?config.environment, "Starting application");

    // Build application.
    let app = app::App::build(config).await?;

    // Start HTTP server.
    app.run().await?;

    Ok(())
}

/// Shared application state attached to the Axum router.
///
/// Handlers extract only the dependencies they need through `FromRef`.
#[derive(Clone)]
pub struct Context {
    pub organization_repository: Arc<dyn storage::database::OrganizationRepository>,
    pub member_repository: Arc<dyn storage::database::MemberRepository>,
    pub profile_repository: Arc<dyn storage::database::ProfileRepository>,
    pub position_repository: Arc<dyn storage::database::PositionRepository>,
    pub profile_service: Arc<services::profile::ProfileService>,
    pub organization_management_service: Arc<services::organization_management::OrganizationManagementService>,
    pub public_object_storage: Arc<dyn storage::object::ObjectStorage>,
    pub authenticator: Arc<auth::Authenticator>,
    pub(crate) password_service: Arc<auth::password::PasswordService>,
    pub rate_limiter: Arc<services::rate_limiter::RateLimiter>,
    pub session_manager: Arc<auth::session::SessionManager>,
    pub cookies: config::CookieConfig,
}

impl FromRef<Context> for Arc<dyn storage::database::OrganizationRepository> {
    fn from_ref(context: &Context) -> Self {
        context.organization_repository.clone()
    }
}
impl FromRef<Context> for Arc<dyn storage::database::MemberRepository> {
    fn from_ref(context: &Context) -> Self {
        context.member_repository.clone()
    }
}
impl FromRef<Context> for Arc<dyn storage::database::ProfileRepository> {
    fn from_ref(context: &Context) -> Self {
        context.profile_repository.clone()
    }
}
impl FromRef<Context> for Arc<dyn storage::database::PositionRepository> {
    fn from_ref(context: &Context) -> Self {
        context.position_repository.clone()
    }
}
impl FromRef<Context> for Arc<services::profile::ProfileService> {
    fn from_ref(context: &Context) -> Self {
        context.profile_service.clone()
    }
}
impl FromRef<Context> for Arc<services::organization_management::OrganizationManagementService> {
    fn from_ref(context: &Context) -> Self {
        context.organization_management_service.clone()
    }
}
impl FromRef<Context> for Arc<dyn storage::object::ObjectStorage> {
    fn from_ref(context: &Context) -> Self {
        context.public_object_storage.clone()
    }
}
impl FromRef<Context> for Arc<auth::Authenticator> {
    fn from_ref(context: &Context) -> Self {
        context.authenticator.clone()
    }
}
impl FromRef<Context> for Arc<auth::session::SessionManager> {
    fn from_ref(context: &Context) -> Self {
        context.session_manager.clone()
    }
}
impl FromRef<Context> for Arc<auth::password::PasswordService> {
    fn from_ref(context: &Context) -> Self {
        context.password_service.clone()
    }
}
impl FromRef<Context> for Arc<services::rate_limiter::RateLimiter> {
    fn from_ref(context: &Context) -> Self {
        context.rate_limiter.clone()
    }
}
impl FromRef<Context> for config::CookieConfig {
    fn from_ref(context: &Context) -> Self {
        context.cookies.clone()
    }
}
