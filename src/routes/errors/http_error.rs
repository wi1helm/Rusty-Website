use askama::Template;
use askama_web::WebTemplate;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use crate::config::{APP_NAME, APP_YEAR};
use crate::localization::Locale;

#[derive(Template, WebTemplate)]
#[template(path = "errors/http_error.html")]
struct HttpErrorTemplate {
    app_name: &'static str,
    year: u16,
    locale: Locale,
    status_code: u16,
    title: String,
    message: String,
}

pub fn get_page(status: StatusCode, locale: Locale) -> Response {
    let (title_key, message_key) = match status {
        StatusCode::BAD_REQUEST => ("error.page.badRequestTitle", "error.page.badRequestMessage"),
        StatusCode::UNAUTHORIZED => ("error.page.unauthorizedTitle", "error.page.unauthorizedMessage"),
        StatusCode::FORBIDDEN => ("error.page.forbiddenTitle", "error.page.forbiddenMessage"),
        StatusCode::NOT_FOUND => ("error.page.notFoundTitle", "error.page.notFoundDescription"),
        StatusCode::METHOD_NOT_ALLOWED => ("error.page.methodNotAllowedTitle", "error.page.methodNotAllowedMessage"),
        StatusCode::CONFLICT => ("error.page.conflictTitle", "error.page.conflictMessage"),
        StatusCode::PAYLOAD_TOO_LARGE => ("error.page.tooLargeTitle", "error.page.tooLargeMessage"),
        StatusCode::UNSUPPORTED_MEDIA_TYPE => ("error.page.unsupportedMediaTitle", "error.page.unsupportedMediaMessage"),
        StatusCode::UNPROCESSABLE_ENTITY => ("error.page.unprocessableTitle", "error.page.unprocessableMessage"),
        StatusCode::TOO_MANY_REQUESTS => ("error.page.rateLimitTitle", "error.page.rateLimitMessage"),
        StatusCode::SERVICE_UNAVAILABLE => ("error.page.unavailableTitle", "error.page.unavailableMessage"),
        _ => ("error.page.genericTitle", "error.page.genericMessage"),
    };
    let title = locale.text(title_key);
    let message = locale.text(message_key);

    (status, HttpErrorTemplate { app_name: APP_NAME, year: APP_YEAR, locale, status_code: status.as_u16(), title, message }).into_response()
}
