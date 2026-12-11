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
    services::{rate_limiter::RateLimitError, registration::RegistrationError},
};

#[derive(Template, WebTemplate)]
#[template(path = "organizations/join.html")]
struct JoinTemplate {
    app_name: &'static str,
    year: u16,
    email: String,
    code: String,
    error: &'static str,
}

#[derive(Deserialize)]
pub struct JoinForm {
    email: String,
    code: String,
    password: String,
    confirm_password: String,
}

pub async fn get_page() -> Response {
    render_page(String::new(), String::new(), "", StatusCode::OK)
}

pub async fn accept(State(context): State<Context>, Form(input): Form<JoinForm>) -> Response {
    let email = input.email.trim().to_ascii_lowercase();
    let code = input.code.trim().to_ascii_lowercase();
    if code.len() != 32 || !code.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return render_page(email, code, "This invitation is invalid, expired, revoked, or already used.", StatusCode::BAD_REQUEST);
    }
    if let Err(error) = context.rate_limiter.check_account_onboarding_email_request(&email).await {
        return match error {
            RateLimitError::Exceeded { .. } => render_page(email, code, "Too many join attempts. Please wait before trying again.", StatusCode::TOO_MANY_REQUESTS),
            RateLimitError::Unavailable => render_page(email, code, "Joining is temporarily unavailable. Please try again shortly.", StatusCode::SERVICE_UNAVAILABLE),
        };
    }
    if input.password != input.confirm_password {
        return render_page(email, code, "The passwords do not match.", StatusCode::BAD_REQUEST);
    }
    if !crate::api::validation::is_valid_password(&input.password) {
        return render_page(email, code, "Choose a valid password and try again.", StatusCode::BAD_REQUEST);
    }

    let session = match context.registration_service.join_organization(&email, &code, input.password).await {
        Ok(session) => session,
        Err(RegistrationError::EmailAlreadyExists) => return render_page(email, code, "An account already exists for this invitation email. Contact the organization administrator for help.", StatusCode::CONFLICT),
        Err(RegistrationError::InvalidInvitation) => return render_page(email, code, "This invitation is invalid, expired, revoked, or already used.", StatusCode::BAD_REQUEST),
        Err(RegistrationError::Cache(_)) => return render_page(email, code, "Invitations are temporarily unavailable. Please try again shortly.", StatusCode::SERVICE_UNAVAILABLE),
        Err(error) => {
            tracing::error!(?error, "failed to join organization from invitation");
            return render_page(email, code, "Something went wrong. Please try again.", StatusCode::INTERNAL_SERVER_ERROR);
        }
    };

    redirect_with_session_cookie("/dashboard", &session.id, &context.cookies)
}

fn render_page(email: String, code: String, error: &'static str, status: StatusCode) -> Response {
    let mut response = JoinTemplate { app_name: APP_NAME, year: APP_YEAR, email, code, error }.into_response();
    *response.status_mut() = status;
    response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    response
}
