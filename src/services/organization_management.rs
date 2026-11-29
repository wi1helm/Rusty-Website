use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::storage::database::{DatabaseError, DatabaseInvitation, DatabaseMember, InvitationAcceptOutcome, InvitationActionOutcome, InvitationCreateOutcome, MemberManagementOutcome, MemberRepository, OrganizationRepository, OrganizationRole, OrganizationUpdateOutcome};

const INVITATION_LIFETIME_DAYS: i64 = 7;

pub struct OrganizationManagementService {
    organizations: Arc<dyn OrganizationRepository>,
    members: Arc<dyn MemberRepository>,
}

#[derive(Debug, thiserror::Error)]
pub enum OrganizationManagementError {
    #[error("you are not allowed to perform this action")]
    Forbidden,
    #[error("the requested organization member or invitation was not found")]
    NotFound,
    #[error("the organization's last owner cannot be removed or demoted")]
    LastOwner,
    #[error("the organization slug or role is invalid")]
    InvalidInput,
    #[error("that slug or invitation already exists")]
    Conflict,
    #[error("the invitation is invalid, expired, revoked, or already used")]
    InvalidInvitation,
    #[error("an account already exists for the invitation email")]
    EmailAlreadyExists,
    #[error("database operation failed")]
    Database(#[from] DatabaseError),
}

pub struct CreatedInvitation {
    pub code: String,
    pub expires_at: DateTime<Utc>,
}

impl OrganizationManagementService {
    pub fn new(organizations: Arc<dyn OrganizationRepository>, members: Arc<dyn MemberRepository>) -> Self {
        Self { organizations, members }
    }

    pub async fn list_members(&self, organization_id: i64) -> Result<(Vec<DatabaseMember>, Vec<DatabaseInvitation>), DatabaseError> {
        tokio::try_join!(self.members.find_members_by_organization_id(organization_id), self.organizations.find_pending_invitations(organization_id))
    }

    pub async fn change_member_role(&self, organization_id: i64, actor_id: i64, actor_role: OrganizationRole, target_id: i64, role: OrganizationRole) -> Result<(), OrganizationManagementError> {
        if !actor_role.can_manage_organization() || actor_id == target_id || role == OrganizationRole::Owner {
            return Err(OrganizationManagementError::Forbidden);
        }

        match self.members.update_member_role(organization_id, actor_id, target_id, role).await? {
            MemberManagementOutcome::Updated => Ok(()),
            MemberManagementOutcome::NotFound => Err(OrganizationManagementError::NotFound),
            MemberManagementOutcome::Forbidden => Err(OrganizationManagementError::Forbidden),
            MemberManagementOutcome::LastOwner => Err(OrganizationManagementError::LastOwner),
        }
    }

    pub async fn remove_member(&self, organization_id: i64, actor_id: i64, actor_role: OrganizationRole, target_id: i64) -> Result<(), OrganizationManagementError> {
        if !actor_role.can_manage_organization() || actor_id == target_id {
            return Err(OrganizationManagementError::Forbidden);
        }

        match self.members.remove_member(organization_id, actor_id, target_id).await? {
            MemberManagementOutcome::Updated => Ok(()),
            MemberManagementOutcome::NotFound => Err(OrganizationManagementError::NotFound),
            MemberManagementOutcome::Forbidden => Err(OrganizationManagementError::Forbidden),
            MemberManagementOutcome::LastOwner => Err(OrganizationManagementError::LastOwner),
        }
    }

    pub async fn create_invitation(&self, organization_id: i64, actor_id: i64, actor_role: OrganizationRole, email: &str, role: OrganizationRole) -> Result<CreatedInvitation, OrganizationManagementError> {
        if !actor_role.can_manage_organization() || role == OrganizationRole::Owner {
            return Err(OrganizationManagementError::Forbidden);
        }
        let email = email.trim().to_owned();
        if !crate::api::validation::is_valid_email(&email) {
            return Err(OrganizationManagementError::InvalidInput);
        }
        if self.members.find_member_credentials_by_email(&email).await?.is_some() {
            return Err(OrganizationManagementError::Conflict);
        }

        let code = Uuid::new_v4().simple().to_string();
        let expires_at = Utc::now() + Duration::days(INVITATION_LIFETIME_DAYS);
        let token_hash = invitation_token_hash(&code);
        match self.organizations.create_invitation(organization_id, actor_id, email.as_str(), role, &token_hash, expires_at).await? {
            InvitationCreateOutcome::Created => Ok(CreatedInvitation { code, expires_at }),
            InvitationCreateOutcome::Forbidden => Err(OrganizationManagementError::Forbidden),
            InvitationCreateOutcome::Conflict => Err(OrganizationManagementError::Conflict),
        }
    }

    pub async fn revoke_invitation(&self, organization_id: i64, actor_id: i64, actor_role: OrganizationRole, invitation_id: i64) -> Result<(), OrganizationManagementError> {
        if !actor_role.can_manage_organization() {
            return Err(OrganizationManagementError::Forbidden);
        }

        match self.organizations.revoke_invitation(organization_id, actor_id, invitation_id).await? {
            InvitationActionOutcome::Updated => Ok(()),
            InvitationActionOutcome::NotFound => Err(OrganizationManagementError::NotFound),
            InvitationActionOutcome::Forbidden => Err(OrganizationManagementError::Forbidden),
        }
    }

    pub async fn update_slug(&self, organization_id: i64, actor_id: i64, actor_role: OrganizationRole, slug: &str) -> Result<String, OrganizationManagementError> {
        if !actor_role.can_manage_organization() {
            return Err(OrganizationManagementError::Forbidden);
        }
        let slug = normalize_organization_slug(slug)?;
        if crate::routes::is_reserved_organization_slug(&slug) {
            return Err(OrganizationManagementError::InvalidInput);
        }

        match self.organizations.update_organization_slug(organization_id, actor_id, &slug).await? {
            OrganizationUpdateOutcome::Updated => Ok(slug),
            OrganizationUpdateOutcome::NotFound => Err(OrganizationManagementError::NotFound),
            OrganizationUpdateOutcome::Forbidden => Err(OrganizationManagementError::Forbidden),
            OrganizationUpdateOutcome::Conflict => Err(OrganizationManagementError::Conflict),
        }
    }

    pub async fn accept_invitation(&self, code: &str, password_hash: &str) -> Result<i64, OrganizationManagementError> {
        if code.len() != 32 || !code.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(OrganizationManagementError::InvalidInvitation);
        }
        match self.organizations.accept_invitation(&invitation_token_hash(code), password_hash).await? {
            InvitationAcceptOutcome::Accepted(member_id) => Ok(member_id),
            InvitationAcceptOutcome::Invalid => Err(OrganizationManagementError::InvalidInvitation),
            InvitationAcceptOutcome::EmailAlreadyExists => Err(OrganizationManagementError::EmailAlreadyExists),
        }
    }
}

fn invitation_token_hash(code: &str) -> String {
    hex::encode(Sha256::digest(code.as_bytes()))
}

fn normalize_organization_slug(value: &str) -> Result<String, OrganizationManagementError> {
    let value = value.trim().to_ascii_lowercase();
    let mut slug = String::with_capacity(value.len());
    let mut previous_separator = true;

    for character in value.chars() {
        if character.is_ascii_alphanumeric() {
            slug.push(character);
            previous_separator = false;
        } else if character == '-' || character.is_ascii_whitespace() {
            if !previous_separator && !slug.is_empty() {
                slug.push('-');
                previous_separator = true;
            }
        } else {
            return Err(OrganizationManagementError::InvalidInput);
        }
        if slug.len() > 63 {
            return Err(OrganizationManagementError::InvalidInput);
        }
    }

    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.len() < 2 {
        return Err(OrganizationManagementError::InvalidInput);
    }
    Ok(slug)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        collections::HashSet,
        sync::Mutex,
        sync::atomic::{AtomicI64, Ordering},
    };

    use crate::storage::database::{CreateOrganizationError, DatabaseMemberWithOrganization, DatabaseOrganization, InvitationAcceptOutcome, InvitationActionOutcome, InvitationCreateOutcome, MemberCredentials, MemberManagementOutcome, NewMember, NewOrganization, OrganizationUpdateOutcome};
    use async_trait::async_trait;

    struct FakeInvitation {
        invitation: DatabaseInvitation,
        token_hash: String,
        accepted: bool,
        revoked: bool,
    }

    struct FakeRepository {
        organization_id: i64,
        slug: Mutex<String>,
        aliases: Mutex<Vec<String>>,
        occupied_slugs: Mutex<HashSet<String>>,
        members: Mutex<Vec<DatabaseMember>>,
        invitations: Mutex<Vec<FakeInvitation>>,
        next_member_id: AtomicI64,
        next_invitation_id: AtomicI64,
    }

    impl FakeRepository {
        fn new(members: Vec<DatabaseMember>) -> Self {
            Self { organization_id: 7, slug: Mutex::new("acme".to_owned()), aliases: Mutex::new(Vec::new()), occupied_slugs: Mutex::new(HashSet::from(["acme".to_owned(), "taken".to_owned()])), members: Mutex::new(members), invitations: Mutex::new(Vec::new()), next_member_id: AtomicI64::new(100), next_invitation_id: AtomicI64::new(200) }
        }

        fn organization(&self) -> DatabaseOrganization {
            DatabaseOrganization { id: self.organization_id, name: "Acme Recruitment".to_owned(), slug: self.slug.lock().unwrap().clone(), created_at: Utc::now() }
        }

        fn service(repository: &Arc<Self>) -> OrganizationManagementService {
            let organizations: Arc<dyn OrganizationRepository> = repository.clone();
            let members: Arc<dyn MemberRepository> = repository.clone();
            OrganizationManagementService::new(organizations, members)
        }
    }

    fn member(id: i64, organization_id: i64, role: OrganizationRole) -> DatabaseMember {
        let now = Utc::now();
        DatabaseMember { id, organization_id, email: format!("member{id}@example.com"), role, created_at: now, updated_at: now }
    }

    #[async_trait]
    impl OrganizationRepository for FakeRepository {
        async fn create_organization_with_owner_and_profile(&self, _organization: NewOrganization, _owner: NewMember) -> Result<(i64, i64), CreateOrganizationError> {
            Ok((self.organization_id, 1))
        }

        async fn find_organization_by_organization_id(&self, organization_id: i64) -> Result<Option<DatabaseOrganization>, DatabaseError> {
            Ok((organization_id == self.organization_id).then(|| self.organization()))
        }

        async fn find_organization_by_slug(&self, slug: &str) -> Result<Option<DatabaseOrganization>, DatabaseError> {
            let current = self.slug.lock().unwrap().clone();
            let is_alias = self.aliases.lock().unwrap().iter().any(|alias| alias == slug);
            Ok((current == slug || is_alias).then(|| self.organization()))
        }

        async fn update_organization_slug(&self, organization_id: i64, actor_id: i64, slug: &str) -> Result<OrganizationUpdateOutcome, DatabaseError> {
            if organization_id != self.organization_id {
                return Ok(OrganizationUpdateOutcome::NotFound);
            }
            let members = self.members.lock().unwrap();
            let Some(actor) = members.iter().find(|member| member.id == actor_id && member.organization_id == organization_id) else {
                return Ok(OrganizationUpdateOutcome::Forbidden);
            };
            if !actor.role.can_manage_organization() {
                return Ok(OrganizationUpdateOutcome::Forbidden);
            }
            let mut occupied = self.occupied_slugs.lock().unwrap();
            let current = self.slug.lock().unwrap().clone();
            if current == slug {
                return Ok(OrganizationUpdateOutcome::Updated);
            }
            if occupied.contains(slug) {
                return Ok(OrganizationUpdateOutcome::Conflict);
            }
            occupied.insert(slug.to_owned());
            self.aliases.lock().unwrap().push(current.clone());
            *self.slug.lock().unwrap() = slug.to_owned();
            Ok(OrganizationUpdateOutcome::Updated)
        }

        async fn find_pending_invitations(&self, organization_id: i64) -> Result<Vec<DatabaseInvitation>, DatabaseError> {
            let invitations = self.invitations.lock().unwrap();
            Ok(invitations.iter().filter(|item| item.invitation.organization_id == organization_id && !item.accepted && !item.revoked && item.invitation.expires_at > Utc::now()).map(|item| item.invitation.clone()).collect())
        }

        async fn create_invitation(&self, organization_id: i64, actor_id: i64, email: &str, role: OrganizationRole, token_hash: &str, expires_at: DateTime<Utc>) -> Result<InvitationCreateOutcome, DatabaseError> {
            if organization_id != self.organization_id || role == OrganizationRole::Owner {
                return Ok(InvitationCreateOutcome::Forbidden);
            }
            let members = self.members.lock().unwrap();
            if !members.iter().any(|member| member.id == actor_id && member.organization_id == organization_id && member.role.can_manage_organization()) {
                return Ok(InvitationCreateOutcome::Forbidden);
            }
            drop(members);
            let mut invitations = self.invitations.lock().unwrap();
            if invitations.iter().any(|item| item.invitation.organization_id == organization_id && item.invitation.email == email && !item.accepted && !item.revoked && item.invitation.expires_at > Utc::now()) {
                return Ok(InvitationCreateOutcome::Conflict);
            }
            let id = self.next_invitation_id.fetch_add(1, Ordering::SeqCst);
            invitations.push(FakeInvitation { invitation: DatabaseInvitation { id, organization_id, email: email.to_owned(), role, expires_at, created_at: Utc::now() }, token_hash: token_hash.to_owned(), accepted: false, revoked: false });
            Ok(InvitationCreateOutcome::Created)
        }

        async fn revoke_invitation(&self, organization_id: i64, actor_id: i64, invitation_id: i64) -> Result<InvitationActionOutcome, DatabaseError> {
            let members = self.members.lock().unwrap();
            if !members.iter().any(|member| member.id == actor_id && member.organization_id == organization_id && member.role.can_manage_organization()) {
                return Ok(InvitationActionOutcome::Forbidden);
            }
            drop(members);
            let mut invitations = self.invitations.lock().unwrap();
            let Some(invitation) = invitations.iter_mut().find(|item| item.invitation.id == invitation_id && item.invitation.organization_id == organization_id && !item.accepted && !item.revoked && item.invitation.expires_at > Utc::now()) else {
                return Ok(InvitationActionOutcome::NotFound);
            };
            invitation.revoked = true;
            Ok(InvitationActionOutcome::Updated)
        }

        async fn accept_invitation(&self, token_hash: &str, password_hash: &str) -> Result<InvitationAcceptOutcome, DatabaseError> {
            let mut invitations = self.invitations.lock().unwrap();
            let Some(invitation) = invitations.iter_mut().find(|item| item.token_hash == token_hash && !item.accepted && !item.revoked && item.invitation.expires_at > Utc::now()) else {
                return Ok(InvitationAcceptOutcome::Invalid);
            };
            let mut members = self.members.lock().unwrap();
            if members.iter().any(|member| member.email.eq_ignore_ascii_case(&invitation.invitation.email)) {
                return Ok(InvitationAcceptOutcome::EmailAlreadyExists);
            }
            let member_id = self.next_member_id.fetch_add(1, Ordering::SeqCst);
            members.push(DatabaseMember { id: member_id, organization_id: invitation.invitation.organization_id, email: invitation.invitation.email.clone(), role: invitation.invitation.role, created_at: Utc::now(), updated_at: Utc::now() });
            invitation.accepted = true;
            let _ = password_hash;
            Ok(InvitationAcceptOutcome::Accepted(member_id))
        }
    }

    #[async_trait]
    impl MemberRepository for FakeRepository {
        async fn find_member_credentials_by_email(&self, _email: &str) -> Result<Option<MemberCredentials>, DatabaseError> {
            Ok(None)
        }

        async fn find_member_with_organization_by_member_id(&self, _member_id: i64) -> Result<Option<DatabaseMemberWithOrganization>, DatabaseError> {
            Ok(None)
        }

        async fn find_members_by_organization_id(&self, organization_id: i64) -> Result<Vec<DatabaseMember>, DatabaseError> {
            Ok(self.members.lock().unwrap().iter().filter(|member| member.organization_id == organization_id).cloned().collect())
        }

        async fn update_member_role(&self, organization_id: i64, actor_id: i64, target_member_id: i64, role: OrganizationRole) -> Result<MemberManagementOutcome, DatabaseError> {
            if organization_id != self.organization_id || actor_id == target_member_id || role == OrganizationRole::Owner {
                return Ok(MemberManagementOutcome::Forbidden);
            }
            let mut members = self.members.lock().unwrap();
            let Some(actor_role) = members.iter().find(|member| member.id == actor_id && member.organization_id == organization_id).map(|member| member.role) else {
                return Ok(MemberManagementOutcome::Forbidden);
            };
            let Some(target_index) = members.iter().position(|member| member.id == target_member_id && member.organization_id == organization_id) else {
                return Ok(MemberManagementOutcome::NotFound);
            };
            let target_role = members[target_index].role;
            if !actor_role.can_manage_organization() || (actor_role == OrganizationRole::Admin && target_role == OrganizationRole::Owner) {
                return Ok(MemberManagementOutcome::Forbidden);
            }
            if target_role == OrganizationRole::Owner && members.iter().filter(|member| member.organization_id == organization_id && member.role == OrganizationRole::Owner && member.id != target_member_id).count() == 0 {
                return Ok(MemberManagementOutcome::LastOwner);
            }
            members[target_index].role = role;
            Ok(MemberManagementOutcome::Updated)
        }

        async fn remove_member(&self, organization_id: i64, actor_id: i64, target_member_id: i64) -> Result<MemberManagementOutcome, DatabaseError> {
            if organization_id != self.organization_id || actor_id == target_member_id {
                return Ok(MemberManagementOutcome::Forbidden);
            }
            let mut members = self.members.lock().unwrap();
            let Some(actor_role) = members.iter().find(|member| member.id == actor_id && member.organization_id == organization_id).map(|member| member.role) else {
                return Ok(MemberManagementOutcome::Forbidden);
            };
            let Some(target_index) = members.iter().position(|member| member.id == target_member_id && member.organization_id == organization_id) else {
                return Ok(MemberManagementOutcome::NotFound);
            };
            let target_role = members[target_index].role;
            if !actor_role.can_manage_organization() || (actor_role == OrganizationRole::Admin && target_role == OrganizationRole::Owner) {
                return Ok(MemberManagementOutcome::Forbidden);
            }
            if target_role == OrganizationRole::Owner && members.iter().filter(|member| member.organization_id == organization_id && member.role == OrganizationRole::Owner && member.id != target_member_id).count() == 0 {
                return Ok(MemberManagementOutcome::LastOwner);
            }
            members.remove(target_index);
            Ok(MemberManagementOutcome::Updated)
        }
    }

    #[test]
    fn normalizes_case_whitespace_and_repeated_separators() {
        assert_eq!(normalize_organization_slug(" Acme   Recruitment ").unwrap(), "acme-recruitment");
        assert_eq!(normalize_organization_slug("ACME--TEAM").unwrap(), "acme-team");
    }

    #[test]
    fn rejects_invalid_slug_characters_and_lengths() {
        assert!(matches!(normalize_organization_slug("acme_team"), Err(OrganizationManagementError::InvalidInput)));
        assert!(matches!(normalize_organization_slug("équipe"), Err(OrganizationManagementError::InvalidInput)));
        assert!(matches!(normalize_organization_slug("a"), Err(OrganizationManagementError::InvalidInput)));
        assert!(matches!(normalize_organization_slug(&"a".repeat(64)), Err(OrganizationManagementError::InvalidInput)));
    }

    #[test]
    fn reserved_slug_names_are_checked_after_normalization() {
        let slug = normalize_organization_slug(" Members ").unwrap();
        assert!(crate::routes::is_reserved_organization_slug(&slug));
        assert!(crate::routes::is_reserved_organization_slug("settings"));
        assert!(crate::routes::is_reserved_organization_slug("join"));
    }

    #[test]
    fn profile_edit_permissions_match_the_role_matrix() {
        assert!(!OrganizationRole::Member.can_edit_profiles());
        assert!(OrganizationRole::Recruiter.can_edit_profiles());
        assert!(OrganizationRole::Admin.can_edit_profiles());
        assert!(OrganizationRole::Owner.can_edit_profiles());
        assert!(!OrganizationRole::Member.can_manage_organization());
        assert!(!OrganizationRole::Recruiter.can_manage_organization());
        assert!(OrganizationRole::Admin.can_manage_organization());
        assert!(OrganizationRole::Owner.can_manage_organization());
    }

    #[tokio::test]
    async fn owner_can_change_another_members_role() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, OrganizationRole::Owner), member(2, 7, OrganizationRole::Member)]));
        let service = FakeRepository::service(&repository);

        service.change_member_role(7, 1, OrganizationRole::Owner, 2, OrganizationRole::Recruiter).await.unwrap();

        assert_eq!(repository.members.lock().unwrap().iter().find(|member| member.id == 2).unwrap().role, OrganizationRole::Recruiter);
    }

    #[tokio::test]
    async fn admin_can_change_roles_but_cannot_assign_owner() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, OrganizationRole::Admin), member(2, 7, OrganizationRole::Member), member(3, 7, OrganizationRole::Owner)]));
        let service = FakeRepository::service(&repository);

        service.change_member_role(7, 1, OrganizationRole::Admin, 2, OrganizationRole::Recruiter).await.unwrap();
        assert!(matches!(service.change_member_role(7, 1, OrganizationRole::Admin, 2, OrganizationRole::Owner).await, Err(OrganizationManagementError::Forbidden)));
        assert!(matches!(service.change_member_role(7, 1, OrganizationRole::Admin, 3, OrganizationRole::Member).await, Err(OrganizationManagementError::Forbidden)));
        assert_eq!(repository.members.lock().unwrap().iter().find(|member| member.id == 2).unwrap().role, OrganizationRole::Recruiter);
        assert_eq!(repository.members.lock().unwrap().iter().find(|member| member.id == 3).unwrap().role, OrganizationRole::Owner);
    }

    #[tokio::test]
    async fn member_cannot_change_roles_and_cross_organization_targets_are_not_found() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, OrganizationRole::Owner), member(2, 20, OrganizationRole::Recruiter), member(3, 7, OrganizationRole::Member)]));
        let service = FakeRepository::service(&repository);

        assert!(matches!(service.change_member_role(7, 3, OrganizationRole::Member, 2, OrganizationRole::Admin).await, Err(OrganizationManagementError::Forbidden)));
        assert!(matches!(service.change_member_role(7, 1, OrganizationRole::Owner, 2, OrganizationRole::Admin).await, Err(OrganizationManagementError::NotFound)));
        assert_eq!(repository.members.lock().unwrap().iter().find(|member| member.id == 2).unwrap().role, OrganizationRole::Recruiter);
    }

    #[tokio::test]
    async fn admins_and_owners_can_remove_permitted_members_but_members_cannot() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, OrganizationRole::Admin), member(2, 7, OrganizationRole::Member), member(3, 7, OrganizationRole::Owner)]));
        let service = FakeRepository::service(&repository);

        service.remove_member(7, 1, OrganizationRole::Admin, 2).await.unwrap();
        assert!(matches!(service.remove_member(7, 3, OrganizationRole::Owner, 3).await, Err(OrganizationManagementError::Forbidden)));
        assert!(repository.members.lock().unwrap().iter().any(|member| member.id == 3 && member.role == OrganizationRole::Owner));
        assert!(matches!(service.remove_member(7, 2, OrganizationRole::Member, 3).await, Err(OrganizationManagementError::Forbidden)));
        assert!(matches!(service.remove_member(7, 1, OrganizationRole::Admin, 3).await, Err(OrganizationManagementError::Forbidden)));
    }

    #[tokio::test]
    async fn last_owner_cannot_be_removed_or_demoted() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, OrganizationRole::Owner)]));
        let service = FakeRepository::service(&repository);

        assert!(matches!(service.remove_member(7, 1, OrganizationRole::Owner, 1).await, Err(OrganizationManagementError::Forbidden)));
        assert!(matches!(service.change_member_role(7, 1, OrganizationRole::Owner, 1, OrganizationRole::Member).await, Err(OrganizationManagementError::Forbidden)));
        assert_eq!(repository.members.lock().unwrap()[0].role, OrganizationRole::Owner);
    }

    #[tokio::test]
    async fn owner_can_remove_permitted_member_and_cross_organization_member_is_rejected() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, OrganizationRole::Owner), member(2, 7, OrganizationRole::Recruiter), member(3, 20, OrganizationRole::Member)]));
        let service = FakeRepository::service(&repository);

        service.remove_member(7, 1, OrganizationRole::Owner, 2).await.unwrap();
        assert!(matches!(service.remove_member(7, 1, OrganizationRole::Owner, 3).await, Err(OrganizationManagementError::NotFound)));
        assert!(repository.members.lock().unwrap().iter().any(|member| member.id == 3));
    }

    #[tokio::test]
    async fn authorized_invitation_can_be_revoked_and_revoked_code_cannot_be_accepted() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, OrganizationRole::Admin)]));
        let service = FakeRepository::service(&repository);
        let invitation = service.create_invitation(7, 1, OrganizationRole::Admin, "New.Member@Example.com", OrganizationRole::Recruiter).await.unwrap();
        let invitation_id = repository.invitations.lock().unwrap()[0].invitation.id;

        service.revoke_invitation(7, 1, OrganizationRole::Admin, invitation_id).await.unwrap();
        assert!(matches!(service.accept_invitation(&invitation.code, "password-hash").await, Err(OrganizationManagementError::InvalidInvitation)));
    }

    #[tokio::test]
    async fn unauthorized_users_cannot_revoke_invitations() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, OrganizationRole::Member)]));
        let service = FakeRepository::service(&repository);

        assert!(matches!(service.revoke_invitation(7, 1, OrganizationRole::Member, 200).await, Err(OrganizationManagementError::Forbidden)));
    }

    #[tokio::test]
    async fn invitation_acceptance_is_single_use() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, OrganizationRole::Owner)]));
        let service = FakeRepository::service(&repository);
        let invitation = service.create_invitation(7, 1, OrganizationRole::Owner, "new@example.com", OrganizationRole::Member).await.unwrap();

        service.accept_invitation(&invitation.code, "password-hash").await.unwrap();
        assert!(matches!(service.accept_invitation(&invitation.code, "another-hash").await, Err(OrganizationManagementError::InvalidInvitation)));
    }

    #[tokio::test]
    async fn admins_can_update_valid_slugs_but_duplicate_reserved_and_invalid_slugs_fail() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, OrganizationRole::Admin)]));
        let service = FakeRepository::service(&repository);

        assert_eq!(service.update_slug(7, 1, OrganizationRole::Admin, "Acme Recruitment").await.unwrap(), "acme-recruitment");
        assert!(repository.find_organization_by_slug("acme").await.unwrap().is_some());
        assert!(matches!(service.update_slug(7, 1, OrganizationRole::Admin, "taken").await, Err(OrganizationManagementError::Conflict)));
        assert!(matches!(service.update_slug(7, 1, OrganizationRole::Admin, "members").await, Err(OrganizationManagementError::InvalidInput)));
        assert!(matches!(service.update_slug(7, 1, OrganizationRole::Admin, "bad_slug").await, Err(OrganizationManagementError::InvalidInput)));
    }

    #[tokio::test]
    async fn members_cannot_change_slugs() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, OrganizationRole::Member)]));
        let service = FakeRepository::service(&repository);

        assert!(matches!(service.update_slug(7, 1, OrganizationRole::Member, "new-slug").await, Err(OrganizationManagementError::Forbidden)));
        assert_eq!(*repository.slug.lock().unwrap(), "acme");
    }
}
