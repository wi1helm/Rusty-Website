// routes/pages/login.rs
use crate::Context;
use crate::api::error::{ApiErrorCode, api_error, rate_limit_error, validation_error};
use crate::api::response::{ApiRedirectResponse, api_success};
use crate::api::validation::{is_valid_email, is_valid_password};
use crate::auth::cookie::with_session_cookie;
use crate::auth::session::SessionError;
use crate::auth::{AuthenticationError, LoginCredentials};
use axum::extract::ConnectInfo;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::{Json, extract::State};
use serde::Deserialize;
use std::net::SocketAddr;

#[derive(Debug)]
pub enum LoginValidationError {
    InvalidEmail,
    InvalidPassword,
}

// The input data from input form. Raw data cant be trusted at all
#[derive(Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}
// The validated login still cannot be trusted 100% but is at least valid input to our standards
pub struct ValidatedLogin {
    pub email: String,
    pub password: String,
}

// The validator for login requests.
impl LoginRequest {
    fn validate(&self) -> Result<ValidatedLogin, LoginValidationError> {
        if !is_valid_email(&self.email) {
            return Err(LoginValidationError::InvalidEmail);
        }
        if !is_valid_password(&self.password) {
            return Err(LoginValidationError::InvalidPassword);
        }

        Ok(ValidatedLogin { email: self.email.clone(), password: self.password.clone() })
    }
}

/// Authenticates a member after the shared IP and IP+email request budgets pass.
///
/// Both successful and unsuccessful authentication requests consume their counters. An email
/// is never blocked globally; the account-specific budget is scoped to the resolved source IP.
pub async fn login(State(context): State<Context>, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, Json(input): Json<LoginRequest>) -> impl IntoResponse {
    let validated = match input.validate() {
        Ok(v) => v,
        Err(LoginValidationError::InvalidEmail) => {
            return validation_error("Enter a valid email address and password.", "validation.login.credentials", &[("email", "Enter a valid email address.", "validation.email")]);
        }
        Err(LoginValidationError::InvalidPassword) => {
            return validation_error("Enter a valid email address and password.", "validation.login.credentials", &[("password", "Enter a valid password.", "validation.password")]);
        }
    };

    let client_ip = context.rate_limiter.client_ip(peer, headers.get("x-forwarded-for"));
    if let Err(error) = context.rate_limiter.check_login_ip_account_request(client_ip, &validated.email).await {
        return rate_limit_error(error);
    }

    let credentials = LoginCredentials { email: validated.email, password: validated.password };

    match context.authenticator.login(credentials).await {
        Ok(session) => with_session_cookie(api_success(StatusCode::OK, ApiRedirectResponse::redirect_to("/dashboard")), &session.id, &context.cookies),
        Err(AuthenticationError::InvalidCredentials) => api_error(StatusCode::UNAUTHORIZED, ApiErrorCode::Unauthorized, "Incorrect email or password.", "api.login.invalidCredentials"),
        Err(AuthenticationError::Database(error)) => {
            tracing::error!(?error, "database error during login");
            api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::Server, "Something went wrong. Please try again.", "api.error.generic")
        }

        Err(AuthenticationError::Session(session_err)) => {
            match &session_err {
                SessionError::Cache(_) => {
                    tracing::warn!("session cache error during login: {session_err}")
                }
                SessionError::Serialization(_) => {
                    tracing::error!("session serialization bug during login: {session_err}")
                }
            }
            api_error(StatusCode::SERVICE_UNAVAILABLE, ApiErrorCode::Server, "The service is temporarily unavailable. Please try again.", "api.error.unavailable")
        }
        Err(AuthenticationError::PasswordHash(error)) => {
            tracing::error!(?error, "password verification failed");
            api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::Server, "Something went wrong. Please try again.", "api.error.generic")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_login_with_valid_credentials_format() {
        let request = LoginRequest { email: "member@example.com".to_owned(), password: "long-enough-password".to_owned() };

        let validated = request.validate().expect("valid credentials should pass validation");

        assert_eq!(validated.email, "member@example.com");
        assert_eq!(validated.password, "long-enough-password");
    }

    #[test]
    fn rejects_invalid_email() {
        let request = LoginRequest { email: "not-an-email".to_owned(), password: "long-enough-password".to_owned() };

        assert!(matches!(request.validate(), Err(LoginValidationError::InvalidEmail)));
    }

    #[test]
    fn rejects_invalid_password() {
        let request = LoginRequest { email: "member@example.com".to_owned(), password: "short".to_owned() };

        assert!(matches!(request.validate(), Err(LoginValidationError::InvalidPassword)));
    }
}
