//! API endpoint for organization registration.
//!
use crate::Context;
use crate::api::error::{ApiErrorCode, api_error, rate_limit_error, validation_error};
use crate::api::response::{ApiRedirectResponse, api_success};
use crate::api::validation::{is_valid_email, is_valid_name, is_valid_password};
use crate::auth::cookie::with_session_cookie;
use crate::routes::is_reserved_organization_slug;
use crate::services::registration::{RegistrationError, organization_slug_from_name};
use crate::storage::database::{NewOrganization, OrganizationRegistrationError};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::{Json, extract::State};
use serde::Deserialize;

#[derive(Debug)]
pub enum RegistrationValidationError {
    InvalidName,
    InvalidEmail,
    InvalidPassword,
    PasswordMismatch,
}

// This represents that the application does not deem trustworthy.
// #derive means this struct is automaticly creates from form data.
#[derive(Deserialize)]
pub struct RegistrationRequest {
    pub name: String,
    pub email: String,
    pub password: String,
    pub confirm: String,
}
// The output, removed confirm as if valid password and confirm is the same.
// This represents data the application deems trustworthy
pub struct ValidatedRegistration {
    pub name: String,
    pub email: String,
    pub password: String,
}

impl RegistrationRequest {
    fn validate(&self) -> Result<ValidatedRegistration, RegistrationValidationError> {
        if !is_valid_name(&self.name) {
            return Err(RegistrationValidationError::InvalidName);
        }
        if !is_valid_email(&self.email) {
            return Err(RegistrationValidationError::InvalidEmail);
        }
        if !is_valid_password(&self.password) || !is_valid_password(&self.confirm) {
            return Err(RegistrationValidationError::InvalidPassword);
        }
        if self.password != self.confirm {
            return Err(RegistrationValidationError::PasswordMismatch);
        }

        let validated = ValidatedRegistration { name: self.name.clone(), email: self.email.clone(), password: self.password.clone() };
        Ok(validated)
    }
}
// TODO(PRE-PRODUCTION): Distinct IP addresses and email addresses can bypass the current
// per-IP and per-email budgets. Distributed registration automation is reduced, not prevented.
// Before production, decide whether email verification, abuse monitoring, registration restrictions,
// or another anti-automation mechanism is necessary.
/// Registers an organization after source-IP and exact-email onboarding budgets pass.
///
/// The service checks run before password hashing and database writes. Every request reaching
/// a check consumes its counter regardless of whether registration ultimately succeeds.
pub async fn register(State(context): State<Context>, Json(input): Json<RegistrationRequest>) -> impl IntoResponse {
    let validated = match input.validate() {
        Ok(v) => v,
        Err(RegistrationValidationError::InvalidEmail) => {
            return validation_error("Please enter a valid email address.", "validation.email", &[("email", "Please enter a valid email address.", "validation.email")]);
        }
        Err(RegistrationValidationError::InvalidPassword) => {
            return validation_error("Password must be at least 8 characters long.", "validation.registration.passwordLength", &[("password", "Password must be at least 8 characters long.", "validation.registration.passwordLength")]);
        }
        Err(RegistrationValidationError::InvalidName) => {
            return validation_error("Please enter a valid organization name.", "validation.organization.name", &[("name", "Please enter a valid organization name.", "validation.organization.name")]);
        }
        Err(RegistrationValidationError::PasswordMismatch) => {
            return validation_error("Passwords do not match.", "validation.password.mismatch", &[("confirm", "Passwords do not match.", "validation.password.mismatch")]);
        }
    };

    let slug = organization_slug_from_name(&validated.name).chars().take(63).collect::<String>();
    if slug.is_empty() {
        return validation_error(
            "Please choose an organization name that can be used in a URL.",
            "validation.registration.slugEmpty",
            &[("name", "Enter a name that contains letters or numbers.", "validation.registration.slugCharacters")],
        );
    }
    if is_reserved_organization_slug(&slug) {
        return validation_error(
            "That organization name uses a reserved URL. Please choose another name.",
            "validation.registration.reservedSlug",
            &[("name", "Choose a different organization name.", "validation.registration.differentName")],
        );
    }

    if let Err(error) = context.rate_limiter.check_account_onboarding_email_request(&validated.email).await {
        return rate_limit_error(error);
    }

    let organization = NewOrganization { name: validated.name, slug };

    let session = match context.registration_service.register_organization(organization, validated.email, validated.password).await {
        Ok(session) => session,
        Err(RegistrationError::Organization(error)) => {
            let (status, code, message, message_key) = registration_error(error);
            return api_error(status, code, message, message_key);
        }
        Err(RegistrationError::PasswordHash(error)) => {
            tracing::error!(?error, "failed to hash registration password");
            return api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::Server, "Something went wrong. Please try again.", "api.error.generic");
        }
        Err(RegistrationError::AccountCreatedWithoutSession) => {
            return api_error(StatusCode::SERVICE_UNAVAILABLE, ApiErrorCode::Server, "Your account is ready, but we couldn't sign you in. Please log in.", "api.registration.accountReady");
        }
        Err(RegistrationError::Authentication(error)) => {
            tracing::error!(?error, "failed to establish registration session");
            return api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::Server, "Something went wrong. Please try again.", "api.error.generic");
        }
        Err(error) => {
            tracing::error!(?error, "organization registration failed");
            return api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::Server, "Something went wrong. Please try again.", "api.error.generic");
        }
    };

    with_session_cookie(api_success(StatusCode::CREATED, ApiRedirectResponse::redirect_to("/dashboard")), &session.id, &context.cookies)
}

fn registration_error(error: OrganizationRegistrationError) -> (StatusCode, ApiErrorCode, &'static str, &'static str) {
    match error {
        OrganizationRegistrationError::OrganizationSlugAlreadyExists => (StatusCode::CONFLICT, ApiErrorCode::Conflict, "An organization with that URL already exists.", "api.registration.slugExists"),
        OrganizationRegistrationError::MemberAlreadyExists => (StatusCode::CONFLICT, ApiErrorCode::Conflict, "We couldn't complete registration. Please try again, or log in if you already have access.", "api.registration.accountExists"),
        OrganizationRegistrationError::Database(error) => {
            tracing::error!(?error, "database error during registration");
            (StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::Server, "Something went wrong. Please try again.", "api.error.generic")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_slug_from_simple_name() {
        assert_eq!(organization_slug_from_name("Acme"), "acme");
    }

    #[test]
    fn converts_spaces_to_hyphens() {
        assert_eq!(organization_slug_from_name("Acme Corporation"), "acme-corporation");
    }

    #[test]
    fn converts_special_characters_to_hyphens() {
        assert_eq!(organization_slug_from_name("Acme & Sons!"), "acme-sons");
    }

    #[test]
    fn converts_uppercase_to_lowercase() {
        assert_eq!(organization_slug_from_name("ACME CORPORATION"), "acme-corporation");
    }

    #[test]
    fn non_ascii_characters_are_replaced() {
        assert_eq!(organization_slug_from_name("W Jerrestål AB"), "w-jerrestal-ab");
        assert_eq!(organization_slug_from_name("Ærø & Søns"), "aero-sons");
    }

    #[test]
    fn rejects_slugs_that_match_application_routes() {
        for name in ["Login", "Registration", "Organization", "Dashboard", "Profile", "API", "Images", "Assets"] {
            assert!(crate::routes::is_reserved_organization_slug(&organization_slug_from_name(name)), "{name} should not produce a usable organization slug");
        }
    }

    #[test]
    fn allows_slugs_that_do_not_match_application_routes() {
        assert!(!crate::routes::is_reserved_organization_slug(&organization_slug_from_name("Acme")));
    }

    #[test]
    fn duplicate_email_uses_a_neutral_structured_registration_error() {
        let (status, code, message, message_key) = registration_error(OrganizationRegistrationError::MemberAlreadyExists);

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(code, ApiErrorCode::Conflict);
        assert_eq!(message_key, "api.registration.accountExists");
        assert!(!message.contains("email"));
    }

    #[test]
    fn empty_name_produces_empty_slug() {
        assert_eq!(organization_slug_from_name(""), "");
    }

    fn valid_registration_request() -> RegistrationRequest {
        RegistrationRequest { name: "Example Organization".to_owned(), email: "owner@example.com".to_owned(), password: "long-enough-password".to_owned(), confirm: "long-enough-password".to_owned() }
    }

    #[test]
    fn validates_a_well_formed_registration_request() {
        let validated = valid_registration_request().validate().expect("valid registration fields should pass validation");

        assert_eq!(validated.name, "Example Organization");
        assert_eq!(validated.email, "owner@example.com");
        assert_eq!(validated.password, "long-enough-password");
    }

    #[test]
    fn rejects_invalid_organization_name() {
        let mut request = valid_registration_request();
        request.name = "A".to_owned();

        assert!(matches!(request.validate(), Err(RegistrationValidationError::InvalidName)));
    }

    #[test]
    fn rejects_invalid_email() {
        let mut request = valid_registration_request();
        request.email = "not-an-email".to_owned();

        assert!(matches!(request.validate(), Err(RegistrationValidationError::InvalidEmail)));
    }

    #[test]
    fn rejects_invalid_password() {
        let mut request = valid_registration_request();
        request.password = "short".to_owned();

        assert!(matches!(request.validate(), Err(RegistrationValidationError::InvalidPassword)));
    }

    #[test]
    fn rejects_password_confirmation_mismatch() {
        let mut request = valid_registration_request();
        request.confirm = "a-different-valid-password".to_owned();

        assert!(matches!(request.validate(), Err(RegistrationValidationError::PasswordMismatch)));
    }
}
