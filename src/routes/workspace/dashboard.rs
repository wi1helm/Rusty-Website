use crate::auth::CurrentUser;
use crate::config::{APP_NAME, APP_YEAR};
use askama::Template;
use askama_web::WebTemplate;
use axum::response::{IntoResponse, Response};

#[derive(Template, WebTemplate)]
#[template(path = "workspace/dashboard.html")]
struct DashboardTemplate {
    app_name: &'static str,
    year: u16,
    organization_name: String,
    can_edit_profiles: bool,
}

pub async fn get_page(CurrentUser(user): CurrentUser) -> Response {
    //TODO add and load statistics seperatly and remkae template add them.
    DashboardTemplate { app_name: APP_NAME, year: APP_YEAR, organization_name: user.organization.name, can_edit_profiles: user.role.can_edit_profiles() }.into_response()
}
