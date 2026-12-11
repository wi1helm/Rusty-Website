use crate::auth::CurrentUser;
use crate::config::{APP_NAME, APP_YEAR};
use crate::routes::errors::not_found;
use crate::routes::profile::ProfileView;
use crate::services::profile::ProfileService;
use askama::Template;
use askama_web::WebTemplate;
use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use std::sync::Arc;

#[derive(Template, WebTemplate)]
#[template(path = "workspace/profile.html")]
pub struct ProfileTemplate {
    pub app_name: &'static str,
    pub year: u16,
    pub organization_name: String,
    pub can_edit_profiles: bool,
    pub profile_view: ProfileView,
    pub graph_json: String,
}

pub async fn get_page(State(profile_service): State<Arc<ProfileService>>, CurrentUser(user): CurrentUser) -> Response {
    if !user.role.can_edit_profiles() {
        return StatusCode::FORBIDDEN.into_response();
    }

    let profile = match profile_service.load_by_organization_id(user.organization.id).await {
        Ok(Some(profile)) => profile,
        Ok(None) => return not_found::get_page(),
        Err(error) => {
            tracing::error!(?error, organization_id = user.organization.id, "failed to load profile editor");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    let graph_json = match serde_json::to_string(&profile.graph) {
        Ok(json) => json.replace('<', "\\u003c").replace('>', "\\u003e").replace('&', "\\u0026"),

        Err(error) => {
            tracing::error!(?error, "failed to serialize organization graph");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    ProfileTemplate { app_name: APP_NAME, year: APP_YEAR, organization_name: profile.organization.name.clone(), can_edit_profiles: true, profile_view: profile, graph_json }.into_response()
}
