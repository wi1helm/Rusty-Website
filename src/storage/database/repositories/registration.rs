use async_trait::async_trait;

use crate::storage::database::repositories::member::NewMember;
use crate::storage::database::repositories::organization::{NewOrganization, OrganizationRegistrationError};

/// Owns the transaction that registers an organization with its initial owner and profile.
#[async_trait]
pub trait OrganizationRegistrationRepository: Send + Sync {
    async fn register_organization_with_owner_and_profile(&self, organization: NewOrganization, owner: NewMember) -> Result<(i64, i64), OrganizationRegistrationError>;
}
