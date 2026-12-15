use crate::config::{APP_NAME, APP_YEAR};
use crate::localization::Locale;
use crate::routes::errors::not_found;
use crate::routes::profile::ProfileView;
use crate::services::profile::ProfileService;
use askama::Template;
use askama_web::__askama_web_impl::axum_core_0_5::Response;
use askama_web::WebTemplate;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Redirect};
use std::sync::Arc;

#[derive(Template, WebTemplate)]
#[template(path = "profile/view.html")]
pub struct ProfileViewTemplate {
    pub app_name: &'static str,
    pub year: u16,
    pub locale: Locale,
    pub profile_view: ProfileView,
    pub graph_json: String,
}

pub async fn get_page(State(profile_service): State<Arc<ProfileService>>, Path(slug): Path<String>, locale: Locale) -> Response {
    let profile = match profile_service.load_by_slug(&slug).await {
        Ok(Some(profile)) => profile,
        Ok(None) => return not_found::get_page(locale),
        Err(error) => {
            tracing::error!(?error, slug, "failed to load public profile");
            return axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    if profile.organization.slug != slug {
        return Redirect::permanent(&format!("/{}", profile.organization.slug)).into_response();
    }

    let graph_json = match serde_json::to_string(&profile.graph) {
        Ok(json) => json.replace('<', "\\u003c").replace('>', "\\u003e").replace('&', "\\u0026"),
        Err(error) => {
            tracing::error!(?error, "failed to serialize organization graph");
            return axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    ProfileViewTemplate { app_name: APP_NAME, year: APP_YEAR, locale, profile_view: profile, graph_json }.into_response()
}
