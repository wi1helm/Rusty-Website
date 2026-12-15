use crate::config::{APP_NAME, APP_YEAR};
use crate::localization::Locale;
use askama::Template;
use askama_web::WebTemplate;

#[derive(Template, WebTemplate)]
#[template(path = "root/home.html")]
pub struct HomeTemplate {
    app_name: &'static str,
    year: u16,
    locale: Locale,
}

pub async fn get_page(locale: Locale) -> HomeTemplate {
    HomeTemplate { app_name: APP_NAME, year: APP_YEAR, locale }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        Router,
        body::Body,
        http::{Request, header},
        routing::get,
    };
    use tower::ServiceExt;

    #[tokio::test]
    async fn home_page_uses_saved_language_for_initial_html_and_selector() {
        let app = Router::new().route("/", get(get_page));
        let request = Request::builder().uri("/").header(header::COOKIE, "ui_language=sv").body(Body::empty()).unwrap();

        let response = app.oneshot(request).await.unwrap();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let html = std::str::from_utf8(&body).unwrap();

        assert!(html.contains("<html lang=\"sv\">"));
        assert!(html.contains("data-locale=\"sv\""));
        assert!(html.contains("name=\"locale\" value=\"en\""));
        assert!(html.contains("aria-label=\"Byt till engelska\""));
        assert!(html.contains("🇬🇧"));
    }
}
