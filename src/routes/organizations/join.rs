use askama::Template;
use askama_web::WebTemplate;
use axum::{
    Form,
    extract::{Path, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;

use crate::{
    Context,
    auth::cookie::redirect_with_session_cookie,
    config::{APP_NAME, APP_YEAR},
    services::registration::RegistrationError,
};

#[derive(Template, WebTemplate)]
#[template(path = "organizations/join.html")]
struct JoinTemplate {
    app_name: &'static str,
    year: u16,
    code: String,
    error: &'static str,
}

#[derive(Deserialize)]
pub struct JoinForm {
    password: String,
    confirm_password: String,
}

pub async fn get_page(Path(code): Path<String>) -> Response {
    render_page(code, "", StatusCode::OK)
}

pub async fn accept(Path(code): Path<String>, State(context): State<Context>, Form(input): Form<JoinForm>) -> Response {
    if code.len() != 32 || !code.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return render_page(code, "This invitation is invalid, expired, revoked, or already used.", StatusCode::BAD_REQUEST);
    }
    if input.password != input.confirm_password {
        return render_page(code, "The passwords do not match.", StatusCode::BAD_REQUEST);
    }
    if !crate::api::validation::is_valid_password(&input.password) {
        return render_page(code, "Choose a valid password and try again.", StatusCode::BAD_REQUEST);
    }

    let session = match context.registration_service.join_organization(&code, input.password).await {
        Ok(session) => session,
        Err(RegistrationError::EmailAlreadyExists) => return render_page(code, "An account already exists for this invitation email. Contact the organization administrator for help.", StatusCode::CONFLICT),
        Err(RegistrationError::InvalidInvitation) => return render_page(code, "This invitation is invalid, expired, revoked, or already used.", StatusCode::BAD_REQUEST),
        Err(error) => {
            tracing::error!(?error, "failed to join organization from invitation");
            return render_page(code, "Something went wrong. Please try again.", StatusCode::INTERNAL_SERVER_ERROR);
        }
    };

    redirect_with_session_cookie("/dashboard", &session.id, &context.cookies)
}

fn render_page(code: String, error: &'static str, status: StatusCode) -> Response {
    let mut response = JoinTemplate { app_name: APP_NAME, year: APP_YEAR, code, error }.into_response();
    *response.status_mut() = status;
    response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    response
}
