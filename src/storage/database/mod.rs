//! Database abstraction layer.

mod data;
mod errors;
mod mapping;
pub mod postgres;

pub use errors::{CreateOrganizationError, DatabaseError};

pub use data::{
    DatabaseImage, DatabaseInvitation, DatabaseLink, DatabaseMember, DatabaseMemberWithOrganization, DatabaseOrganization, DatabasePosition, DatabasePositionConnection, DatabaseProfile, InvitationAcceptOutcome, InvitationActionOutcome, InvitationCreateOutcome, MemberCredentials, MemberManagementOutcome, NewMember, NewOrganization, NewPosition, NewPositionConnection, NewPositionStatus, NewProfile,
    NewProfileImage, NewProfileLink, OrganizationRole, OrganizationUpdateOutcome, PositionStatus, ProfileImageType, UpdateProfile,
};

use async_trait::async_trait;
use chrono::{DateTime, Utc};

#[async_trait]
pub trait OrganizationRepository: Send + Sync {
    /// Creates a new organization, assigns the provided member the owner role,
    /// and creates a profile with default information.
    ///
    /// Returns the IDs of the created organization and owner member, respectively.
    /// Returns an error if the organization, owner, or profile cannot be created.
    async fn create_organization_with_owner_and_profile(&self, organization: NewOrganization, owner: NewMember) -> Result<(i64, i64), CreateOrganizationError>;
    ///
    /// Finds an organization by its unique ID.
    ///
    /// Returns `Some(organization)` if the organization exists, or `None` if it does not.
    /// Returns an error if the database operation fails.
    async fn find_organization_by_organization_id(&self, organization_id: i64) -> Result<Option<DatabaseOrganization>, DatabaseError>;
    ///
    /// Finds an organization by its unique slug.
    ///
    /// Returns `Some(organization)` if the organization exists, or `None` if it does not.
    /// Returns an error if the database operation fails.
    async fn find_organization_by_slug(&self, slug: &str) -> Result<Option<DatabaseOrganization>, DatabaseError>;

    /// Updates an organization's slug and retains its previous public slug as a redirect.
    async fn update_organization_slug(&self, organization_id: i64, actor_id: i64, slug: &str) -> Result<OrganizationUpdateOutcome, DatabaseError>;

    /// Lists unaccepted, unrevoked invitations that have not expired.
    async fn find_pending_invitations(&self, organization_id: i64) -> Result<Vec<DatabaseInvitation>, DatabaseError>;

    /// Creates an invitation using a one-way token hash and a fixed expiration.
    async fn create_invitation(&self, organization_id: i64, actor_id: i64, email: &str, role: OrganizationRole, token_hash: &str, expires_at: DateTime<Utc>) -> Result<InvitationCreateOutcome, DatabaseError>;

    /// Revokes a pending invitation, scoped to the current organization and actor.
    async fn revoke_invitation(&self, organization_id: i64, actor_id: i64, invitation_id: i64) -> Result<InvitationActionOutcome, DatabaseError>;

    /// Atomically accepts a valid invitation and creates its member account.
    async fn accept_invitation(&self, token_hash: &str, password_hash: &str) -> Result<InvitationAcceptOutcome, DatabaseError>;
}

#[async_trait]
pub trait MemberRepository: Send + Sync {
    ///
    /// Finds authentication credentials for a member by their email address.
    ///
    /// Returns `Some(credentials)` if a matching member exists, or `None` if no member is found.
    /// Returns an error if the database operation fails.
    async fn find_member_credentials_by_email(&self, email: &str) -> Result<Option<MemberCredentials>, DatabaseError>;
    ///
    /// Finds a member by their ID and includes information about their organization.
    ///
    /// Returns `Some(member)` with the associated organization if the member exists,
    /// or `None` if no matching member is found.
    /// Returns an error if the database operation fails.
    async fn find_member_with_organization_by_member_id(&self, member_id: i64) -> Result<Option<DatabaseMemberWithOrganization>, DatabaseError>;

    /// Lists all members of one organization.
    async fn find_members_by_organization_id(&self, organization_id: i64) -> Result<Vec<DatabaseMember>, DatabaseError>;

    /// Changes a member role after rechecking actor, target, and owner invariants transactionally.
    async fn update_member_role(&self, organization_id: i64, actor_id: i64, target_member_id: i64, role: OrganizationRole) -> Result<MemberManagementOutcome, DatabaseError>;

    /// Removes a member after rechecking actor, target, and last-owner invariants transactionally.
    async fn remove_member(&self, organization_id: i64, actor_id: i64, target_member_id: i64) -> Result<MemberManagementOutcome, DatabaseError>;
}

#[async_trait]
pub trait ProfileRepository: Send + Sync {
    ///
    /// Finds the profile associated with the specified organization.
    ///
    /// Returns `Some(profile)` if the organization has a profile, or `None` if no profile is found.
    /// Returns an error if the database operation fails.
    async fn find_profile_by_organization_id(&self, organization_id: i64) -> Result<Option<DatabaseProfile>, DatabaseError>;
    ///
    /// Updates the profile associated with the specified organization.
    ///
    /// The member ID identifies the member performing the update.
    /// Returns `Some(profile)` if the profile is updated, or `None` if no matching profile is found.
    /// Returns an error if the database operation fails or the update cannot be completed.
    async fn update_profile(&self, organization_id: i64, member_id: i64, profile: UpdateProfile) -> Result<Option<DatabaseProfile>, DatabaseError>;
    ///
    /// Updates the profile image using the provided image information.
    ///
    /// Returns `Some(image)` if the image is updated, or `None` if the target profile or image cannot be found.
    /// Returns an error if the database operation fails.
    async fn update_profile_image(&self, image: NewProfileImage) -> Result<Option<DatabaseImage>, DatabaseError>;
    ///
    /// Updates the profile links for the specified organization.
    ///
    /// Replaces or updates the links according to the database implementation.
    /// Returns the resulting collection of profile links.
    /// Returns an error if the database operation fails.
    async fn update_profile_links(&self, organization_id: i64, links: Vec<NewProfileLink>) -> Result<Vec<DatabaseLink>, DatabaseError>;
}

#[async_trait]
pub trait PositionRepository: Send + Sync {
    /// Finds positions associated with the specified organization.
    ///
    /// Returns an empty collection when the organization has no positions.
    /// Returns an error if the database operation fails.
    async fn find_positions_by_organization_id(&self, organization_id: i64) -> Result<Vec<DatabasePosition>, DatabaseError>;

    async fn find_position_connections_by_organization_id(&self, organization_id: i64) -> Result<Vec<DatabasePositionConnection>, DatabaseError>;

    async fn replace_graph_by_organization_id(&self, organization_id: i64, positions: Vec<NewPosition>, connections: Vec<NewPositionConnection>) -> Result<(), DatabaseError>;
}
