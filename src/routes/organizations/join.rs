use askama::Template;
use askama_web::WebTemplate;

#[derive(Template, WebTemplate)]
#[template(path = "organizations/join.html")]
pub struct JoinTemplate {
    app_name: &'static str,
    year: u16,
}

pub async fn get_page() -> JoinTemplate {
    JoinTemplate { app_name: crate::config::APP_NAME, year: crate::config::APP_YEAR }
}
