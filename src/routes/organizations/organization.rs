use crate::localization::Locale;
use askama::Template;
use askama_web::WebTemplate;

#[derive(Template, WebTemplate)]
#[template(path = "organizations/organization.html")]
pub struct OrganizationTemplate {
    pub app_name: &'static str,
    pub year: u16,
    pub locale: Locale,
}

pub async fn get_page(locale: Locale) -> OrganizationTemplate {
    OrganizationTemplate { app_name: crate::config::APP_NAME, year: crate::config::APP_YEAR, locale }
}
