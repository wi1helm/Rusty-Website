use askama::Template;
use askama_web::WebTemplate;
use axum::response::{IntoResponse, Response};

use crate::{
    auth::CurrentUser,
    config::{APP_NAME, APP_YEAR},
    localization::Locale,
};

#[derive(Template, WebTemplate)]
#[template(path = "workspace/settings.html")]
struct SettingsTemplate {
    app_name: &'static str,
    year: u16,
    locale: Locale,
    organization_name: String,
    can_edit_profiles: bool,
}

pub async fn get_page(CurrentUser(user): CurrentUser, locale: Locale) -> Response {
    SettingsTemplate { app_name: APP_NAME, year: APP_YEAR, locale, organization_name: user.organization.name, can_edit_profiles: user.role.can_edit_profiles() }.into_response()
}
