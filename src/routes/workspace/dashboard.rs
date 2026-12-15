use crate::auth::CurrentUser;
use crate::config::{APP_NAME, APP_YEAR};
use crate::localization::Locale;
use askama::Template;
use askama_web::WebTemplate;
use axum::response::{IntoResponse, Response};

#[derive(Template, WebTemplate)]
#[template(path = "workspace/dashboard.html")]
struct DashboardTemplate {
    app_name: &'static str,
    year: u16,
    locale: Locale,
    organization_name: String,
    can_edit_profiles: bool,
}

pub async fn get_page(CurrentUser(user): CurrentUser, locale: Locale) -> Response {
    //TODO add and load statistics seperatly and remkae template add them.
    DashboardTemplate { app_name: APP_NAME, year: APP_YEAR, locale, organization_name: user.organization.name, can_edit_profiles: user.role.can_edit_profiles() }.into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use askama::Template;

    #[test]
    fn workspace_template_uses_selected_language_and_shared_selector() {
        let template = DashboardTemplate { app_name: APP_NAME, year: APP_YEAR, locale: Locale::Swedish, organization_name: "Example Organization".to_owned(), can_edit_profiles: true };
        let html = template.render().unwrap();

        assert!(html.contains("<html lang=\"sv\">"));
        assert!(html.contains("action=\"/language\""));
        assert!(html.contains("name=\"locale\" value=\"en\""));
        assert!(html.contains("aria-label=\"Byt till engelska\""));
        assert!(html.contains("🇬🇧"));
    }
}
