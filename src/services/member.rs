use std::{sync::Arc, time::Duration as StdDuration};

use chrono::{Duration, Utc};
use uuid::Uuid;

use crate::storage::{
    cache::{CacheError, CachedInvitation, InvitationRepository, invitation_code_hash},
    database::{DatabaseError, Member, MemberManagementOutcome, MemberRepository, Role},
};

pub struct MemberService {
    members: Arc<dyn MemberRepository>,
    invitations: Arc<dyn InvitationRepository>,
    invitation_ttl: StdDuration,
}

#[derive(Debug, thiserror::Error)]
pub enum MemberError {
    #[error("you are not allowed to perform this action")]
    Forbidden,
    #[error("the requested organization member or invitation was not found")]
    NotFound,
    #[error("the organization's last owner cannot be removed or demoted")]
    LastOwner,
    #[error("the invitation email or role is invalid")]
    InvalidInput,
    #[error("that invitation already exists or an account already uses this email")]
    Conflict,
    #[error("database operation failed")]
    Database(#[from] DatabaseError),
    #[error("cache operation failed")]
    Cache(#[from] CacheError),
}

impl MemberService {
    pub fn new(members: Arc<dyn MemberRepository>, invitations: Arc<dyn InvitationRepository>, invitation_ttl: StdDuration) -> Self {
        Self { members, invitations, invitation_ttl }
    }

    pub async fn list_members(&self, organization_id: i64) -> Result<(Vec<Member>, Vec<CachedInvitation>), MemberError> {
        let members = self.members.find_members_by_organization_id(organization_id).await?;
        let invitations = self.invitations.list_invitations(organization_id).await?;
        Ok((members, invitations))
    }

    pub async fn change_member_role(&self, organization_id: i64, actor_id: i64, actor_role: Role, target_id: i64, role: Role) -> Result<(), MemberError> {
        if !actor_role.can_manage_organization() || actor_id == target_id || role == Role::Owner {
            return Err(MemberError::Forbidden);
        }

        match self.members.update_member_role(organization_id, actor_id, target_id, role).await? {
            MemberManagementOutcome::Updated => Ok(()),
            MemberManagementOutcome::NotFound => Err(MemberError::NotFound),
            MemberManagementOutcome::Forbidden => Err(MemberError::Forbidden),
            MemberManagementOutcome::LastOwner => Err(MemberError::LastOwner),
        }
    }

    pub async fn remove_member(&self, organization_id: i64, actor_id: i64, actor_role: Role, target_id: i64) -> Result<(), MemberError> {
        if !actor_role.can_manage_organization() || actor_id == target_id {
            return Err(MemberError::Forbidden);
        }

        match self.members.remove_member(organization_id, actor_id, target_id).await? {
            MemberManagementOutcome::Updated => Ok(()),
            MemberManagementOutcome::NotFound => Err(MemberError::NotFound),
            MemberManagementOutcome::Forbidden => Err(MemberError::Forbidden),
            MemberManagementOutcome::LastOwner => Err(MemberError::LastOwner),
        }
    }

    pub async fn create_invitation(&self, organization_id: i64, actor_id: i64, actor_role: Role, email: &str, role: Role) -> Result<(), MemberError> {
        if !actor_role.can_manage_organization() || role == Role::Owner {
            return Err(MemberError::Forbidden);
        }

        let email = email.trim().to_ascii_lowercase();
        if !crate::api::validation::is_valid_email(&email) {
            return Err(MemberError::InvalidInput);
        }
        if self.members.find_member_credentials_by_email(&email).await?.is_some() {
            return Err(MemberError::Conflict);
        }

        let now = Utc::now();
        let expires_at = now + Duration::from_std(self.invitation_ttl).map_err(|_| MemberError::InvalidInput)?;
        let code = Uuid::new_v4().simple().to_string();
        let invitation = CachedInvitation { id: Uuid::new_v4().simple().to_string(), organization_id, email, role, inviter_id: actor_id, code_hash: invitation_code_hash(&code), code: code.clone(), expires_at, created_at: now };

        if !self.invitations.create_invitation(&invitation, &code).await? {
            return Err(MemberError::Conflict);
        }

        Ok(())
    }

    pub async fn revoke_invitation(&self, organization_id: i64, actor_role: Role, invitation_id: &str) -> Result<(), MemberError> {
        if !actor_role.can_manage_organization() {
            return Err(MemberError::Forbidden);
        }
        if self.invitations.revoke_invitation(organization_id, invitation_id).await? { Ok(()) } else { Err(MemberError::NotFound) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::database::{CreateMemberError, MemberCredentials, MemberWithOrganization, NewMember};
    use async_trait::async_trait;
    use std::{
        sync::{
            Mutex,
            atomic::{AtomicBool, AtomicI64, Ordering},
        },
        time::Duration as StdDuration,
    };

    struct FakeRepository {
        members: Mutex<Vec<Member>>,
        next_member_id: AtomicI64,
    }

    impl FakeRepository {
        fn new(members: Vec<Member>) -> Self {
            Self { members: Mutex::new(members), next_member_id: AtomicI64::new(100) }
        }

        fn service(repository: &Arc<Self>, invitations: Arc<dyn InvitationRepository>) -> MemberService {
            let members: Arc<dyn MemberRepository> = repository.clone();
            MemberService::new(members, invitations, StdDuration::from_secs(900))
        }
    }

    #[derive(Default)]
    struct FakeCache {
        invitations: Mutex<Vec<CachedInvitation>>,
        unavailable: AtomicBool,
    }

    impl FakeCache {
        fn check_available(&self) -> Result<(), CacheError> {
            if self.unavailable.load(Ordering::SeqCst) { Err(CacheError::Unavailable) } else { Ok(()) }
        }
    }

    #[async_trait]
    impl InvitationRepository for FakeCache {
        async fn create_invitation(&self, invitation: &CachedInvitation, code: &str) -> Result<bool, CacheError> {
            self.check_available()?;
            if invitation.code != code || invitation.code_hash != invitation_code_hash(code) {
                return Ok(false);
            }
            let mut invitations = self.invitations.lock().unwrap();
            if invitations.iter().any(|existing| existing.organization_id == invitation.organization_id && existing.email.eq_ignore_ascii_case(&invitation.email) && existing.expires_at > Utc::now()) {
                return Ok(false);
            }
            invitations.push(invitation.clone());
            Ok(true)
        }

        async fn find_invitation_by_code(&self, code: &str) -> Result<Option<CachedInvitation>, CacheError> {
            self.check_available()?;
            let code_hash = invitation_code_hash(code);
            Ok(self.invitations.lock().unwrap().iter().find(|invitation| invitation.code_hash == code_hash && invitation.expires_at > Utc::now()).cloned())
        }

        async fn list_invitations(&self, organization_id: i64) -> Result<Vec<CachedInvitation>, CacheError> {
            self.check_available()?;
            Ok(self.invitations.lock().unwrap().iter().filter(|invitation| invitation.organization_id == organization_id && invitation.expires_at > Utc::now()).cloned().collect())
        }

        async fn revoke_invitation(&self, organization_id: i64, id: &str) -> Result<bool, CacheError> {
            self.check_available()?;
            let mut invitations = self.invitations.lock().unwrap();
            let Some(index) = invitations.iter().position(|invitation| invitation.organization_id == organization_id && invitation.id == id && invitation.expires_at > Utc::now()) else {
                return Ok(false);
            };
            invitations.remove(index);
            Ok(true)
        }

        async fn consume_invitation(&self, code: &str, email: &str) -> Result<Option<CachedInvitation>, CacheError> {
            self.check_available()?;
            let code_hash = invitation_code_hash(code);
            let email = email.trim().to_ascii_lowercase();
            let mut invitations = self.invitations.lock().unwrap();
            let Some(index) = invitations.iter().position(|invitation| invitation.code_hash == code_hash && invitation.email == email && invitation.expires_at > Utc::now()) else {
                return Ok(None);
            };
            Ok(Some(invitations.remove(index)))
        }
    }

    fn member(id: i64, organization_id: i64, role: Role) -> Member {
        let now = Utc::now();
        Member { id, organization_id, email: format!("member{id}@example.com"), role, created_at: now, updated_at: now }
    }

    #[async_trait]
    impl MemberRepository for FakeRepository {
        async fn find_member_credentials_by_email(&self, email: &str) -> Result<Option<MemberCredentials>, DatabaseError> {
            Ok(self.members.lock().unwrap().iter().find(|member| member.email.eq_ignore_ascii_case(email)).map(|member| MemberCredentials { member_id: member.id, password_hash: "hash".to_owned() }))
        }

        async fn create_invited_member(&self, organization_id: i64, member: NewMember) -> Result<i64, CreateMemberError> {
            if member.role == Role::Owner {
                return Err(CreateMemberError::InvalidRole);
            }
            let mut members = self.members.lock().unwrap();
            if members.iter().any(|existing| existing.email.eq_ignore_ascii_case(&member.email)) {
                return Err(CreateMemberError::MemberAlreadyExists);
            }
            let id = self.next_member_id.fetch_add(1, Ordering::SeqCst);
            let now = Utc::now();
            members.push(Member { id, organization_id, email: member.email, role: member.role, created_at: now, updated_at: now });
            Ok(id)
        }

        async fn find_member_with_organization_by_member_id(&self, _member_id: i64) -> Result<Option<MemberWithOrganization>, DatabaseError> {
            Ok(None)
        }

        async fn find_members_by_organization_id(&self, organization_id: i64) -> Result<Vec<Member>, DatabaseError> {
            Ok(self.members.lock().unwrap().iter().filter(|member| member.organization_id == organization_id).cloned().collect())
        }

        async fn update_member_role(&self, organization_id: i64, actor_id: i64, target_member_id: i64, role: Role) -> Result<MemberManagementOutcome, DatabaseError> {
            if actor_id == target_member_id || role == Role::Owner {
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
            if !actor_role.can_manage_organization() || (actor_role == Role::Admin && target_role == Role::Owner) {
                return Ok(MemberManagementOutcome::Forbidden);
            }
            if target_role == Role::Owner && members.iter().filter(|member| member.organization_id == organization_id && member.role == Role::Owner && member.id != target_member_id).count() == 0 {
                return Ok(MemberManagementOutcome::LastOwner);
            }
            members[target_index].role = role;
            Ok(MemberManagementOutcome::Updated)
        }

        async fn remove_member(&self, organization_id: i64, actor_id: i64, target_member_id: i64) -> Result<MemberManagementOutcome, DatabaseError> {
            if actor_id == target_member_id {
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
            if !actor_role.can_manage_organization() || (actor_role == Role::Admin && target_role == Role::Owner) {
                return Ok(MemberManagementOutcome::Forbidden);
            }
            if target_role == Role::Owner && members.iter().filter(|member| member.organization_id == organization_id && member.role == Role::Owner && member.id != target_member_id).count() == 0 {
                return Ok(MemberManagementOutcome::LastOwner);
            }
            members.remove(target_index);
            Ok(MemberManagementOutcome::Updated)
        }
    }

    fn service(repository: &Arc<FakeRepository>) -> MemberService {
        let invitations: Arc<dyn InvitationRepository> = Arc::new(FakeCache::default());
        FakeRepository::service(repository, invitations)
    }

    #[tokio::test]
    async fn created_invitation_code_remains_available_from_the_cache_list() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, Role::Owner)]));
        let cache = Arc::new(FakeCache::default());
        let invitations: Arc<dyn InvitationRepository> = cache.clone();
        let service = FakeRepository::service(&repository, invitations);

        service.create_invitation(7, 1, Role::Owner, "new-member@example.com", Role::Member).await.unwrap();

        let invitations = cache.list_invitations(7).await.unwrap();
        assert_eq!(invitations.len(), 1);
        assert_eq!(invitations[0].code.len(), 32);
        assert_eq!(invitations[0].code_hash, invitation_code_hash(&invitations[0].code));
    }

    #[test]
    fn profile_edit_permissions_match_the_role_matrix() {
        assert!(!Role::Member.can_edit_profiles());
        assert!(Role::Recruiter.can_edit_profiles());
        assert!(Role::Admin.can_edit_profiles());
        assert!(Role::Owner.can_edit_profiles());
        assert!(!Role::Member.can_manage_organization());
        assert!(!Role::Recruiter.can_manage_organization());
        assert!(Role::Admin.can_manage_organization());
        assert!(Role::Owner.can_manage_organization());
    }

    #[tokio::test]
    async fn owner_can_change_another_members_role() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, Role::Owner), member(2, 7, Role::Member)]));
        service(&repository).change_member_role(7, 1, Role::Owner, 2, Role::Recruiter).await.unwrap();
        assert_eq!(repository.members.lock().unwrap().iter().find(|member| member.id == 2).unwrap().role, Role::Recruiter);
    }

    #[tokio::test]
    async fn admin_can_change_roles_but_cannot_assign_owner_or_change_owner() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, Role::Admin), member(2, 7, Role::Member), member(3, 7, Role::Owner)]));
        let service = service(&repository);
        service.change_member_role(7, 1, Role::Admin, 2, Role::Recruiter).await.unwrap();
        assert!(matches!(service.change_member_role(7, 1, Role::Admin, 2, Role::Owner).await, Err(MemberError::Forbidden)));
        assert!(matches!(service.change_member_role(7, 1, Role::Admin, 3, Role::Member).await, Err(MemberError::Forbidden)));
    }

    #[tokio::test]
    async fn members_cannot_change_roles_and_cross_organization_targets_are_rejected() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, Role::Owner), member(2, 20, Role::Recruiter), member(3, 7, Role::Member)]));
        let service = service(&repository);
        assert!(matches!(service.change_member_role(7, 3, Role::Member, 2, Role::Admin).await, Err(MemberError::Forbidden)));
        assert!(matches!(service.change_member_role(7, 1, Role::Owner, 2, Role::Admin).await, Err(MemberError::NotFound)));
    }

    #[tokio::test]
    async fn members_can_be_removed_only_by_admins_and_owners_within_their_organization() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, Role::Admin), member(2, 7, Role::Member), member(3, 7, Role::Owner), member(4, 20, Role::Member)]));
        let service = service(&repository);
        service.remove_member(7, 1, Role::Admin, 2).await.unwrap();
        assert!(matches!(service.remove_member(7, 1, Role::Admin, 3).await, Err(MemberError::Forbidden)));
        assert!(matches!(service.remove_member(7, 3, Role::Owner, 4).await, Err(MemberError::NotFound)));
        assert!(matches!(service.remove_member(7, 4, Role::Member, 3).await, Err(MemberError::Forbidden)));
    }

    #[tokio::test]
    async fn last_owner_cannot_be_removed_or_demoted() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, Role::Owner)]));
        let service = service(&repository);
        assert!(matches!(service.remove_member(7, 1, Role::Owner, 1).await, Err(MemberError::Forbidden)));
        assert!(matches!(service.change_member_role(7, 1, Role::Owner, 1, Role::Member).await, Err(MemberError::Forbidden)));
        assert_eq!(repository.members.lock().unwrap()[0].role, Role::Owner);
    }

    #[tokio::test]
    async fn invitations_are_cached_and_revocation_removes_the_join_code() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, Role::Admin)]));
        let cache = Arc::new(FakeCache::default());
        let service = FakeRepository::service(&repository, cache.clone());
        service.create_invitation(7, 1, Role::Admin, "New.Member@Example.com", Role::Recruiter).await.unwrap();
        let invitation = cache.list_invitations(7).await.unwrap().pop().unwrap();
        assert_eq!(invitation.email, "new.member@example.com");
        assert_eq!(invitation.code_hash, invitation_code_hash(&invitation.code));
        assert_eq!(service.list_members(7).await.unwrap().1.len(), 1);

        service.revoke_invitation(7, Role::Admin, &invitation.id).await.unwrap();
        assert!(cache.find_invitation_by_code(&invitation.code).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn unauthorized_users_cannot_revoke_invitations() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, Role::Member)]));
        let service = service(&repository);
        assert!(matches!(service.revoke_invitation(7, Role::Member, "missing").await, Err(MemberError::Forbidden)));
    }

    #[tokio::test]
    async fn invitation_creation_fails_when_cache_is_unavailable() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, Role::Admin)]));
        let cache = Arc::new(FakeCache::default());
        cache.unavailable.store(true, Ordering::SeqCst);
        let service = FakeRepository::service(&repository, cache);
        assert!(matches!(service.create_invitation(7, 1, Role::Admin, "new@example.com", Role::Member).await, Err(MemberError::Cache(CacheError::Unavailable))));
    }
}
