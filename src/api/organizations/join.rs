use crate::Context;
use crate::api::error::{ApiErrorCode, api_error, rate_limit_error};
use crate::api::response::ApiRedirectResponse;
use crate::api::validation::{is_valid_email, is_valid_password};
use crate::auth::cookie::with_session_cookie;
use crate::services::registration::RegistrationError;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::{Json, extract::State};
use serde::Deserialize;

#[derive(Debug)]
enum JoinValidationError {
    InvalidEmail,
    InvalidPassword,
    InvalidInvitationCode,
}

#[derive(Debug, Deserialize)]
pub struct JoinRequest {
    pub email: String,
    pub password: String,
    pub code: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ValidatedJoinRequest {
    pub email: String,
    pub password: String,
    pub code: String,
}

impl JoinRequest {
    fn validate(self) -> Result<ValidatedJoinRequest, JoinValidationError> {
        if !is_valid_email(&self.email) {
            return Err(JoinValidationError::InvalidEmail);
        }
        if !is_valid_password(&self.password) {
            return Err(JoinValidationError::InvalidPassword);
        }
        if self.code.len() != 32 || !self.code.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(JoinValidationError::InvalidInvitationCode);
        }

        Ok(ValidatedJoinRequest { email: self.email, password: self.password, code: self.code })
    }
}

/// Redeems an email-bound invitation after the shared source-IP request budget passes.
pub async fn join(State(context): State<Context>, Json(input): Json<JoinRequest>) -> impl IntoResponse {
    let validated = match input.validate() {
        Ok(validated) => validated,
        Err(JoinValidationError::InvalidEmail) => return api_error(StatusCode::BAD_REQUEST, ApiErrorCode::InvalidEmail, "Please enter a valid email address."),
        Err(JoinValidationError::InvalidPassword) => return api_error(StatusCode::BAD_REQUEST, ApiErrorCode::InvalidPassword, "Password must be at least 8 characters long."),
        Err(JoinValidationError::InvalidInvitationCode) => return api_error(StatusCode::BAD_REQUEST, ApiErrorCode::InvalidInvitation, "The invitation code is invalid or has expired."),
    };

    let session = match context.registration_service.join(validated.email, validated.password, validated.code).await {
        Ok(session) => session,
        Err(RegistrationError::InvalidInvitation) => return api_error(StatusCode::BAD_REQUEST, ApiErrorCode::InvalidInvitation, "The invitation code is invalid or has expired."),
        Err(RegistrationError::EmailAlreadyRegistered) => return api_error(StatusCode::CONFLICT, ApiErrorCode::EmailAlreadyRegistered, "This email address already has an account."),
        Err(RegistrationError::RateLimit(error)) => return rate_limit_error(error),
        Err(RegistrationError::Cache(error)) => {
            tracing::error!(?error, "invitation cache unavailable during join");
            return api_error(StatusCode::SERVICE_UNAVAILABLE, ApiErrorCode::ServiceUnavailable, "The service is temporarily unavailable. Please try again.");
        }
        Err(RegistrationError::AccountCreatedWithoutSession) => {
            return api_error(StatusCode::SERVICE_UNAVAILABLE, ApiErrorCode::AccountCreated, "Your account is ready, but we couldn't sign you in. Please log in.");
        }
        Err(RegistrationError::PasswordHash(error)) => {
            tracing::error!(?error, "failed to hash invited member password");
            return api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::ServerError, "Something went wrong. Please try again.");
        }
        Err(RegistrationError::Authentication(error)) => {
            tracing::error!(?error, "failed to establish invited member session");
            return api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::ServerError, "Something went wrong. Please try again.");
        }
        Err(RegistrationError::Database(error)) => {
            tracing::error!(?error, "database error during invitation redemption");
            return api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::ServerError, "Something went wrong. Please try again.");
        }
        Err(RegistrationError::MemberCreation(error)) => {
            tracing::error!(?error, "failed to create invited member");
            return api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::ServerError, "Something went wrong. Please try again.");
        }
        Err(RegistrationError::InvitationSerialization(error)) => {
            tracing::error!(?error, "invalid invitation record during redemption");
            return api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::ServerError, "Something went wrong. Please try again.");
        }
        Err(error) => {
            tracing::error!(?error, "unexpected invitation redemption failure");
            return api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::ServerError, "Something went wrong. Please try again.");
        }
    };

    with_session_cookie((StatusCode::CREATED, Json(ApiRedirectResponse::redirect_to("/dashboard"))).into_response(), &session.id, &context.cookies)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_join_details() {
        let request = JoinRequest { email: "member@example.com".to_owned(), password: "long-enough-password".to_owned(), code: "0123456789abcdef0123456789abcdef".to_owned() };

        let validated = request.validate().expect("valid join details should pass validation");

        assert_eq!(validated.email, "member@example.com");
        assert_eq!(validated.password, "long-enough-password");
        assert_eq!(validated.code, "0123456789abcdef0123456789abcdef");
    }

    #[test]
    fn rejects_invalid_email_and_password() {
        let invalid_email = JoinRequest { email: "not-an-email".to_owned(), password: "long-enough-password".to_owned(), code: "0123456789abcdef0123456789abcdef".to_owned() };
        let invalid_password = JoinRequest { email: "member@example.com".to_owned(), password: "short".to_owned(), code: "0123456789abcdef0123456789abcdef".to_owned() };

        assert!(matches!(invalid_email.validate(), Err(JoinValidationError::InvalidEmail)));
        assert!(matches!(invalid_password.validate(), Err(JoinValidationError::InvalidPassword)));
    }

    #[test]
    fn rejects_invalid_invitation_codes() {
        let invalid_code = JoinRequest { email: "member@example.com".to_owned(), password: "long-enough-password".to_owned(), code: "not-a-code".to_owned() };

        assert!(matches!(invalid_code.validate(), Err(JoinValidationError::InvalidInvitationCode)));
    }
}
