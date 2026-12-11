use chrono::{DateTime, Utc};

use crate::storage::database::{DatabaseError, Member, MemberWithOrganization, Organization, Role};

pub struct MemberWithOrganizationRow {
    pub member_id: i64,
    pub member_organization_id: i64,
    pub member_email: String,
    pub member_role: String,
    pub member_created_at: DateTime<Utc>,
    pub member_updated_at: DateTime<Utc>,

    pub organization_id: i64,
    pub organization_name: String,
    pub organization_slug: String,
    pub organization_created_at: DateTime<Utc>,
}

pub fn map_member_with_organization(row: MemberWithOrganizationRow) -> Result<MemberWithOrganization, DatabaseError> {
    let role = Role::from_str(&row.member_role).ok_or_else(|| DatabaseError::InvalidOrganizationRole(row.member_role))?;

    Ok(MemberWithOrganization { member: Member { id: row.member_id, organization_id: row.member_organization_id, email: row.member_email, role, created_at: row.member_created_at, updated_at: row.member_updated_at }, organization: Organization { id: row.organization_id, name: row.organization_name, slug: row.organization_slug, created_at: row.organization_created_at } })
}
