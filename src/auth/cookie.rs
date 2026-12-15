use crate::config::{CookieConfig, CookieSameSite};
use crate::localization::{LANGUAGE_COOKIE_NAME, Locale};
use axum::response::{IntoResponse, Redirect, Response};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use time::Duration;

pub(crate) fn redirect_with_session_cookie(location: &str, session_id: &str, config: &CookieConfig) -> Response {
    with_session_cookie(Redirect::to(location).into_response(), session_id, config)
}

fn session_cookie(session_id: &str, config: &CookieConfig) -> Cookie<'static> {
    Cookie::build(("session", session_id.to_owned())).http_only(config.http_only).secure(config.secure).same_site(same_site(config)).path("/").build()
}

fn language_cookie(locale: Locale, config: &CookieConfig) -> Cookie<'static> {
    Cookie::build((LANGUAGE_COOKIE_NAME, locale.as_str().to_owned())).http_only(config.http_only).secure(config.secure).same_site(same_site(config)).path("/").max_age(Duration::days(365)).build()
}

fn same_site(config: &CookieConfig) -> SameSite {
    match config.same_site {
        CookieSameSite::Strict => SameSite::Strict,
        CookieSameSite::Lax => SameSite::Lax,
        CookieSameSite::None => SameSite::None,
    }
}

pub(crate) fn with_session_cookie(response: Response, session_id: &str, config: &CookieConfig) -> Response {
    let cookie = session_cookie(session_id, config);
    let jar = CookieJar::new().add(cookie);

    (jar, response).into_response()
}

pub(crate) fn with_language_cookie(response: Response, locale: Locale, config: &CookieConfig) -> Response {
    let jar = CookieJar::new().add(language_cookie(locale, config));
    (jar, response).into_response()
}

pub(crate) fn expire_session_cookie(response: Response, config: &CookieConfig) -> Response {
    let mut cookie = session_cookie("", config);
    cookie.make_removal();

    (CookieJar::new().add(cookie), response).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::header;

    #[test]
    fn session_cookie_uses_configured_attributes() {
        let config = CookieConfig { secure: false, http_only: false, same_site: CookieSameSite::Strict };
        let response = redirect_with_session_cookie("/dashboard", "test-session", &config);
        let cookie = response.headers().get(header::SET_COOKIE).unwrap().to_str().unwrap();

        assert!(!cookie.split(';').any(|attribute| attribute.trim().eq_ignore_ascii_case("secure")));
        assert!(!cookie.split(';').any(|attribute| attribute.trim().eq_ignore_ascii_case("httponly")));
        assert!(cookie.contains("SameSite=Strict"));
    }

    #[test]
    fn secure_session_cookie_sets_secure() {
        let config = CookieConfig { secure: true, http_only: true, same_site: CookieSameSite::Lax };
        let response = redirect_with_session_cookie("/dashboard", "test-session", &config);
        let cookie = response.headers().get(header::SET_COOKIE).unwrap().to_str().unwrap();

        assert!(cookie.split(';').any(|attribute| attribute.trim().eq_ignore_ascii_case("secure")));
        assert!(cookie.split(';').any(|attribute| attribute.trim().eq_ignore_ascii_case("httponly")));
        assert!(cookie.contains("SameSite=Lax"));
    }

    #[test]
    fn language_cookie_is_persistent_and_uses_configured_security_attributes() {
        let config = CookieConfig { secure: true, http_only: true, same_site: CookieSameSite::Strict };
        let response = with_language_cookie(Response::new(axum::body::Body::empty()), Locale::Swedish, &config);
        let cookie = response.headers().get(header::SET_COOKIE).unwrap().to_str().unwrap();

        assert!(cookie.starts_with("ui_language=sv"));
        assert!(cookie.contains("Max-Age=31536000"));
        assert!(cookie.split(';').any(|attribute| attribute.trim().eq_ignore_ascii_case("secure")));
        assert!(cookie.split(';').any(|attribute| attribute.trim().eq_ignore_ascii_case("httponly")));
        assert!(cookie.contains("SameSite=Strict"));
        assert!(cookie.contains("Path=/"));
    }
}
