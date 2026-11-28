use crate::Context;
use crate::api::error::{ApiErrorCode, api_error};
use crate::auth::middleware::session_required;
use crate::storage::database::{DatabaseProfile, ProfileRepository};
use axum::http::StatusCode;
use axum::response::Response;
use axum::{Router, extract::DefaultBodyLimit, routing::post};

mod graph;
mod image;
mod update;

/// Composes profile editing endpoints, all of which require a valid session.
pub fn router(context: Context) -> Router<Context> {
    session_required(
        Router::new().route("/update", post(update::update)).route("/update-graph", post(graph::update)).route("/image", post(image::image::upload).layer(DefaultBodyLimit::max(image::MAX_REQUEST_SIZE))),
        &context,
    )
}

pub(super) async fn get_profile(profiles: &dyn ProfileRepository, organization_id: i64) -> Result<DatabaseProfile, Response> {
    match profiles.find_profile_by_organization_id(organization_id).await {
        Ok(Some(profile)) => Ok(profile),

        Ok(None) => {
            tracing::error!(organization_id, "organization exists without a profile");
            Err(api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::ProfileNotFound, "The organization profile could not be found."))
        }

        Err(error) => {
            tracing::error!(?error, organization_id, "failed to load organization profile");
            Err(api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::ServerError, "Something went wrong. Please try again."))
        }
    }
}
