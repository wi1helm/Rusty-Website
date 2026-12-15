use crate::Context;
use crate::api::error::{ApiErrorCode, api_error};
use crate::auth::middleware::session_required;
use crate::storage::database::{Profile, ProfileRepository};
use axum::http::StatusCode;
use axum::response::Response;
use axum::{Router, extract::DefaultBodyLimit, routing::post};

mod graph;
mod image;
mod update;

const MAX_GRAPH_UPDATE_REQUEST_SIZE: usize = 16 * 1024 * 1024;

/// Composes profile editing endpoints, all of which require a valid session.
pub fn router(context: Context) -> Router<Context> {
    session_required(
        Router::new().route("/update", post(update::update)).route("/update-graph", post(graph::update).layer(DefaultBodyLimit::max(MAX_GRAPH_UPDATE_REQUEST_SIZE))).route("/image", post(image::image::upload).layer(DefaultBodyLimit::max(image::MAX_REQUEST_SIZE))),
        &context,
    )
}

pub(super) async fn get_profile(profiles: &dyn ProfileRepository, organization_id: i64) -> Result<Profile, Response> {
    match profiles.find_profile_by_organization_id(organization_id).await {
        Ok(Some(profile)) => Ok(profile),

        Ok(None) => {
            tracing::error!(organization_id, "organization exists without a profile");
            Err(api_error(StatusCode::NOT_FOUND, ApiErrorCode::NotFound, "The organization profile could not be found.", "api.profile.notFound"))
        }

        Err(error) => {
            tracing::error!(?error, organization_id, "failed to load organization profile");
            Err(api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::Server, "Something went wrong. Please try again.", "api.error.generic"))
        }
    }
}
