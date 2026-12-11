use askama::Template;
use askama_web::WebTemplate;
use axum::response::{IntoResponse, Response};

use crate::{
    auth::CurrentUser,
    config::{APP_NAME, APP_YEAR},
};

#[derive(Template, WebTemplate)]
#[template(path = "workspace/settings.html")]
struct SettingsTemplate {
    app_name: &'static str,
    year: u16,
    organization_name: String,
    can_edit_profiles: bool,
}

pub async fn get_page(CurrentUser(user): CurrentUser) -> Response {
    SettingsTemplate { app_name: APP_NAME, year: APP_YEAR, organization_name: user.organization.name, can_edit_profiles: user.role.can_edit_profiles() }.into_response()
}
