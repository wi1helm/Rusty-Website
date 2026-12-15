use crate::{auth::cookie::with_language_cookie, config::CookieConfig, localization::Locale};
use axum::{
    Form,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use serde::Deserialize;
use url::Url;

pub(crate) const LANGUAGE_PATH: &str = "/language";

#[derive(Deserialize)]
pub(crate) struct LanguageForm {
    locale: String,
}

pub(crate) async fn set_language(State(cookies): State<CookieConfig>, headers: HeaderMap, Form(form): Form<LanguageForm>) -> Response {
    let Some(locale) = Locale::parse(&form.locale) else {
        return StatusCode::BAD_REQUEST.into_response();
    };

    let redirect = Redirect::to(&same_origin_return_to(&headers)).into_response();
    with_language_cookie(redirect, locale, &cookies)
}

fn same_origin_return_to(headers: &HeaderMap) -> String {
    let Some(referer) = headers.get(header::REFERER).and_then(|value| value.to_str().ok()).and_then(|value| Url::parse(value).ok()) else {
        return "/".to_owned();
    };
    if !referer.username().is_empty() || referer.password().is_some() || !matches!(referer.scheme(), "http" | "https") {
        return "/".to_owned();
    }

    let Some(host) = headers.get(header::HOST).and_then(|value| value.to_str().ok()) else {
        return "/".to_owned();
    };
    let scheme = headers.get("x-forwarded-proto").and_then(|value| value.to_str().ok()).unwrap_or("http").trim();
    let Ok(request_origin) = Url::parse(&format!("{scheme}://{host}")) else {
        return "/".to_owned();
    };
    if referer.origin() != request_origin.origin() {
        return "/".to_owned();
    }

    let path = referer.path();
    if !path.starts_with('/') || path.starts_with("//") || path.contains('\\') {
        return "/".to_owned();
    }

    let mut return_to = path.to_owned();
    if let Some(query) = referer.query() {
        return_to.push('?');
        return_to.push_str(query);
    }
    return_to
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::CookieSameSite;
    use axum::{
        Router,
        body::Body,
        http::{Request, header},
        routing::post,
    };
    use tower::ServiceExt;

    fn app() -> Router {
        Router::new().route(LANGUAGE_PATH, post(set_language)).with_state(CookieConfig { secure: true, http_only: true, same_site: CookieSameSite::Lax })
    }

    async fn submit_language(locale: &str, referer: Option<&str>) -> Response {
        let mut request = Request::builder().method("POST").uri(LANGUAGE_PATH).header(header::HOST, "app.example").header("x-forwarded-proto", "https").header(header::ORIGIN, "https://app.example").header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
        if let Some(referer) = referer {
            request = request.header(header::REFERER, referer);
        }
        app().oneshot(request.body(Body::from(format!("locale={locale}"))).unwrap()).await.unwrap()
    }

    #[tokio::test]
    async fn supported_selection_sets_cookie_and_returns_to_same_origin_page() {
        let response = submit_language("sv", Some("https://app.example/members?notice=done")).await;

        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(response.headers()[header::LOCATION], "/members?notice=done");
        let cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
        assert!(cookie.starts_with("ui_language=sv"));
        assert!(cookie.contains("Max-Age=31536000"));
    }

    #[tokio::test]
    async fn unsupported_selection_is_rejected_without_setting_cookie() {
        let response = submit_language("fr", Some("https://app.example/")).await;

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert!(!response.headers().contains_key(header::SET_COOKIE));
    }

    #[test]
    fn external_referrers_fall_back_to_home() {
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, "app.example".parse().unwrap());
        headers.insert("x-forwarded-proto", "https".parse().unwrap());
        headers.insert(header::REFERER, "https://outside.example/path".parse().unwrap());

        assert_eq!(same_origin_return_to(&headers), "/");
    }
}
