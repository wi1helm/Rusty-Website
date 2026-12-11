use crate::storage::database::repositories::DatabaseError;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum CreateMemberError {
    #[error("member already exists")]
    MemberAlreadyExists,

    #[error("the requested member role is invalid for this operation")]
    InvalidRole,

    #[error("database error")]
    Database(#[from] DatabaseError),
}

#[async_trait]
pub trait MemberRepository: Send + Sync {
    /// Creates a member account from invitation details held by the cache.
    async fn create_invited_member(&self, organization_id: i64, member: NewMember) -> Result<i64, CreateMemberError>;

    /// Finds authentication credentials for a member by email address.
    async fn find_member_credentials_by_email(&self, email: &str) -> Result<Option<MemberCredentials>, DatabaseError>;

    /// Finds a member by their ID and includes information about their organization.
    async fn find_member_with_organization_by_member_id(&self, member_id: i64) -> Result<Option<MemberWithOrganization>, DatabaseError>;

    /// Lists all members of one organization.
    async fn find_members_by_organization_id(&self, organization_id: i64) -> Result<Vec<Member>, DatabaseError>;

    /// Changes a member role after rechecking actor, target, and owner invariants transactionally.
    async fn update_member_role(&self, organization_id: i64, actor_id: i64, target_member_id: i64, role: Role) -> Result<MemberManagementOutcome, DatabaseError>;

    /// Deletes a member after rechecking actor, target, and last-owner invariants transactionally.
    async fn remove_member(&self, organization_id: i64, actor_id: i64, target_member_id: i64) -> Result<MemberManagementOutcome, DatabaseError>;
}

/// Defines the roles a member can have within an organization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Has full control over the organization.
    Owner,
    /// Can manage the organization with administrative permissions.
    Admin,
    /// Can edit organization profiles without managing organization access.
    Recruiter,
    /// Has standard member permissions within the organization.
    Member,
}
impl Role {
    /// Returns the lowercase string representation of the role.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Admin => "admin",
            Self::Recruiter => "recruiter",
            Self::Member => "member",
        }
    }

    /// Converts a string into an organization role.
    ///
    /// Returns `Some(role)` if the string matches a supported role,
    /// or `None` if the value is invalid.
    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "owner" => Some(Self::Owner),
            "admin" => Some(Self::Admin),
            "recruiter" => Some(Self::Recruiter),
            "member" => Some(Self::Member),
            _ => None,
        }
    }

    pub fn can_edit_profiles(self) -> bool {
        matches!(self, Self::Recruiter | Self::Admin | Self::Owner)
    }

    pub fn can_manage_organization(self) -> bool {
        matches!(self, Self::Admin | Self::Owner)
    }
}

/// Represents the information required to create a new organization member.
#[derive(Debug, Clone)]
pub struct NewMember {
    /// The email address used to identify the member.
    pub email: String,
    /// The hashed password used to authenticate the member.
    pub password_hash: String,
    /// The role assigned to the member within the organization.
    pub role: Role,
}

/// Represents a member retrieved for regular application use.
#[derive(Debug, Clone)]
pub struct Member {
    /// The unique identifier of the member.
    pub id: i64,
    /// The identifier of the organization the member belongs to.
    pub organization_id: i64,
    /// The member's email address.
    pub email: String,
    /// The member's role within the organization.
    pub role: Role,
    /// The timestamp when the member was created.
    pub created_at: DateTime<Utc>,
    /// The timestamp when the member was last updated.
    pub updated_at: DateTime<Utc>,
}
/// Represents the credentials required to authenticate a member.
#[derive(Debug, Clone)]
pub struct MemberCredentials {
    /// The unique identifier of the member.
    pub member_id: i64,
    /// The hashed password used to authenticate the member.
    pub password_hash: String,
}

#[derive(Debug, Clone)]
pub struct MemberWithOrganization {
    pub member: Member,
    pub organization: super::organization::Organization,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberManagementOutcome {
    Updated,
    NotFound,
    Forbidden,
    LastOwner,
}
