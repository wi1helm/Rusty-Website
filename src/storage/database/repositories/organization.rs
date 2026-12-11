use crate::storage::database::repositories::DatabaseError;
use async_trait::async_trait;
use chrono::{DateTime, Utc};

#[async_trait]
pub trait OrganizationRepository: Send + Sync {
    /// Finds an organization by its database ID.
    async fn find_organization_by_organization_id(&self, organization_id: i64) -> Result<Option<Organization>, DatabaseError>;

    /// Finds an organization by its unique slug.
    async fn find_organization_by_slug(&self, slug: &str) -> Result<Option<Organization>, DatabaseError>;
}

#[derive(Debug, thiserror::Error)]
pub enum OrganizationRegistrationError {
    #[error("organization slug already exists")]
    OrganizationSlugAlreadyExists,

    #[error("member already exists")]
    MemberAlreadyExists,

    #[error("database error")]
    Database(#[from] DatabaseError),
}

impl From<sqlx::Error> for OrganizationRegistrationError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(DatabaseError::Sqlx(error))
    }
}

/// Represents the information required to create a new organization.
#[derive(Debug, Clone)]
pub struct NewOrganization {
    /// The display name of the organization.
    pub name: String,
    /// The unique URL-friendly identifier used to identify the organization.
    pub slug: String,
}

/// Represents an organization retrieved from the database.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Organization {
    /// The unique identifier of the organization.
    pub id: i64,
    /// The display name of the organization.
    pub name: String,
    /// The unique URL-friendly identifier of the organization.
    pub slug: String,
    /// The timestamp when the organization was created.
    pub created_at: DateTime<Utc>,
}
