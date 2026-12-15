use askama::Template;
use askama_web::WebTemplate;
use axum::{
    Form,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;

use crate::{
    Context,
    auth::cookie::redirect_with_session_cookie,
    config::{APP_NAME, APP_YEAR},
    localization::Locale,
    services::{rate_limiter::RateLimitError, registration::RegistrationError},
};

#[derive(Template, WebTemplate)]
#[template(path = "organizations/join.html")]
struct JoinTemplate {
    app_name: &'static str,
    year: u16,
    locale: Locale,
    email: String,
    code: String,
    error: String,
}

#[derive(Deserialize)]
pub struct JoinForm {
    email: String,
    code: String,
    password: String,
    confirm_password: String,
}

pub async fn get_page(locale: Locale) -> Response {
    render_page(String::new(), String::new(), "", StatusCode::OK, locale)
}

pub async fn accept(State(context): State<Context>, locale: Locale, Form(input): Form<JoinForm>) -> Response {
    let email = input.email.trim().to_ascii_lowercase();
    let code = input.code.trim().to_ascii_lowercase();
    if code.len() != 32 || !code.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return render_page(email, code, "join.error.invalidInvitation", StatusCode::BAD_REQUEST, locale);
    }
    if let Err(error) = context.rate_limiter.check_account_onboarding_email_request(&email).await {
        return match error {
            RateLimitError::Exceeded { .. } => render_page(email, code, "join.error.rateLimited", StatusCode::TOO_MANY_REQUESTS, locale),
            RateLimitError::Unavailable => render_page(email, code, "join.error.unavailable", StatusCode::SERVICE_UNAVAILABLE, locale),
        };
    }
    if input.password != input.confirm_password {
        return render_page(email, code, "join.error.passwordMismatch", StatusCode::BAD_REQUEST, locale);
    }
    if !crate::api::validation::is_valid_password(&input.password) {
        return render_page(email, code, "join.error.invalidPassword", StatusCode::BAD_REQUEST, locale);
    }

    let session = match context.registration_service.join_organization(&email, &code, input.password).await {
        Ok(session) => session,
        Err(RegistrationError::EmailAlreadyExists) => return render_page(email, code, "join.error.emailExists", StatusCode::CONFLICT, locale),
        Err(RegistrationError::InvalidInvitation) => return render_page(email, code, "join.error.invalidInvitation", StatusCode::BAD_REQUEST, locale),
        Err(RegistrationError::Cache(_)) => return render_page(email, code, "join.error.invitationsUnavailable", StatusCode::SERVICE_UNAVAILABLE, locale),
        Err(error) => {
            tracing::error!(?error, "failed to join organization from invitation");
            return render_page(email, code, "join.error.generic", StatusCode::INTERNAL_SERVER_ERROR, locale);
        }
    };

    redirect_with_session_cookie("/dashboard", &session.id, &context.cookies)
}

fn render_page(email: String, code: String, error_key: &'static str, status: StatusCode, locale: Locale) -> Response {
    let error = if error_key.is_empty() { String::new() } else { locale.text(error_key) };
    let mut response = JoinTemplate { app_name: APP_NAME, year: APP_YEAR, locale, email, code, error }.into_response();
    *response.status_mut() = status;
    response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    response
}
