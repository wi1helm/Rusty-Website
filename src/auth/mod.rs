// auth/mod.rs

mod authenticator;
pub(crate) mod cookie;
mod extractor;
pub(crate) mod middleware;
pub(crate) mod password;
pub(crate) mod session;

pub use authenticator::{AuthenticationError, Authenticator, LoginCredentials};
pub use extractor::CurrentUser;

/// Represents the authenticated identity and organization context
/// associated with the current request.
///
/// `AuthenticatedUser` is only constructed after authentication middleware
/// has successfully resolved the session's member and their organization.
/// Therefore, downstream handlers may assume that:
/// - the member exists
/// - the organization exists
/// - the member belongs to the organization
///
/// This is intentionally a small request-level context rather than a full
/// member or organization record. Additional data such as profile information,
/// settings, or organization members should be loaded separately when needed.
/// The role is included for centralized organization-membership authorization.
#[derive(Debug, Clone)]
pub struct AuthenticatedUser {
    pub member_id: i64,
    pub organization: AssociatedOrganization,
    pub role: crate::storage::database::OrganizationRole,
}

/// Represents the organization associated with an authenticated member.
///
/// This contains only the organization information commonly required by
/// session-required handlers. More detailed organization data should be loaded
/// separately when needed.
#[derive(Debug, Clone)]
pub struct AssociatedOrganization {
    pub id: i64,
    pub name: String,
}
