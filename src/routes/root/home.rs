use crate::config::{APP_NAME, APP_YEAR};
use askama::Template;
use askama_web::WebTemplate;

#[derive(Template, WebTemplate)]
#[template(path = "root/home.html")]
pub struct HomeTemplate {
    app_name: &'static str,
    year: u16,
}

pub async fn get_page() -> HomeTemplate {
    HomeTemplate { app_name: APP_NAME, year: APP_YEAR }
}
