use crate::auth::password::PasswordService;
use crate::auth::session::Session;
use crate::auth::{AuthenticationError, Authenticator};
use crate::storage::database::{CreateOrganizationError, NewMember, NewOrganization, OrganizationRepository, OrganizationRole};

// TODO(FUTURE REGISTRATION): This module currently has one real signup use case, exposed as a
// function because its dependencies are only needed for that call. Before adding join flows or
// verification, design a RegistrationService that owns those workflows and explicit pending,
// verified, and approved states. See docs/registration-and-verification.md; do not treat email
// ownership as proof that someone is authorized to represent a particular organization.
pub enum RegistrationError {
    PasswordHash(String),
    Organization(CreateOrganizationError),
    AccountCreatedWithoutSession,
    Authentication(AuthenticationError),
}

pub async fn create_organization(organizations: &dyn OrganizationRepository, authenticator: &Authenticator, passwords: &PasswordService, organization: NewOrganization, email: String, password: String) -> Result<Session, RegistrationError> {
    let password_hash = passwords.hash_password(password).await.map_err(|error| RegistrationError::PasswordHash(error.to_string()))?;

    let owner = NewMember { email, password_hash, role: OrganizationRole::Owner };
    let (_, owner_id) = organizations.create_organization_with_owner_and_profile(organization, owner).await.map_err(RegistrationError::Organization)?;

    match authenticator.login_member(owner_id).await {
        Ok(session) => Ok(session),
        Err(AuthenticationError::Session(_)) => Err(RegistrationError::AccountCreatedWithoutSession),
        Err(error) => Err(RegistrationError::Authentication(error)),
    }
}
