use crate::{
    Context,
    api::{
        error::{ApiErrorCode, api_error, rate_limit_error, validation_error},
        rate_limited_api_route,
        response::{ApiRedirectResponse, api_success},
    },
    auth::cookie::with_session_cookie,
    services::{rate_limiter::EndpointIpPolicy, registration::RegistrationError},
};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::StatusCode,
    response::Response,
    routing::post,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct JoinRequest {
    email: String,
    code: String,
    password: String,
    confirm_password: String,
}

pub(super) fn router(context: Context) -> Router<Context> {
    rate_limited_api_route("/join", post(join).layer(DefaultBodyLimit::max(16 * 1024)), context.rate_limiter.clone(), EndpointIpPolicy::AccountOnboarding)
}

async fn join(State(context): State<Context>, Json(input): Json<JoinRequest>) -> Response {
    let email = input.email.trim().to_ascii_lowercase();
    let code = input.code.trim().to_ascii_lowercase();
    if code.len() != 32 || !code.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return validation_error("This invitation is invalid, expired, revoked, or already used.", "validation.invitation.invalid", &[("code", "Check the invitation code.", "validation.invitation.code")]);
    }

    if let Err(error) = context.rate_limiter.check_account_onboarding_email_request(&email).await {
        return rate_limit_error(error);
    }
    if input.password != input.confirm_password {
        return validation_error("The passwords do not match.", "validation.password.mismatch", &[("confirm_password", "The passwords do not match.", "validation.password.mismatch")]);
    }
    if !crate::api::validation::is_valid_password(&input.password) {
        return validation_error("Choose a valid password and try again.", "validation.password.choose", &[("password", "Choose a valid password.", "validation.password.choose")]);
    }

    let session = match context.registration_service.join_organization(&email, &code, input.password).await {
        Ok(session) => session,
        Err(RegistrationError::EmailAlreadyExists) => {
            return api_error(StatusCode::CONFLICT, ApiErrorCode::Conflict, "An account already exists for this invitation email. Contact the organization administrator for help.", "api.invitation.emailExists");
        }
        Err(RegistrationError::InvalidInvitation) => {
            return validation_error("This invitation is invalid, expired, revoked, or already used.", "validation.invitation.invalid", &[("code", "Check the invitation code.", "validation.invitation.code")]);
        }
        Err(RegistrationError::Cache(error)) => {
            tracing::error!(?error, "invitation store failed while joining organization");
            return api_error(StatusCode::SERVICE_UNAVAILABLE, ApiErrorCode::Server, "Invitations are temporarily unavailable. Please try again shortly.", "api.invitation.unavailable");
        }
        Err(error) => {
            tracing::error!(?error, "failed to join organization from invitation");
            return api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::Server, "Something went wrong. Please try again.", "api.error.generic");
        }
    };

    with_session_cookie(api_success(StatusCode::OK, ApiRedirectResponse::redirect_to("/dashboard")), &session.id, &context.cookies)
}
