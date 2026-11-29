use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use crate::storage::{
    cache::{Cache, CacheError, CachedInvitation},
    database::{DatabaseError, DatabaseMember, MemberManagementOutcome, MemberRepository, OrganizationRole},
};

const INVITATION_LIFETIME_DAYS: i64 = 7;

pub struct ManagementService {
    members: Arc<dyn MemberRepository>,
    cache: Arc<dyn Cache>,
}

#[derive(Debug, thiserror::Error)]
pub enum ManagementError {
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

pub struct CreatedInvitation {
    pub code: String,
    pub expires_at: DateTime<Utc>,
}

impl ManagementService {
    pub fn new(members: Arc<dyn MemberRepository>, cache: Arc<dyn Cache>) -> Self {
        Self { members, cache }
    }

    pub async fn list_members(&self, organization_id: i64) -> Result<(Vec<DatabaseMember>, Vec<CachedInvitation>), ManagementError> {
        let members = self.members.find_members_by_organization_id(organization_id).await?;
        let invitations = self.cache.list_invitations(organization_id).await?;
        Ok((members, invitations))
    }

    pub async fn change_member_role(&self, organization_id: i64, actor_id: i64, actor_role: OrganizationRole, target_id: i64, role: OrganizationRole) -> Result<(), ManagementError> {
        if !actor_role.can_manage_organization() || actor_id == target_id || role == OrganizationRole::Owner {
            return Err(ManagementError::Forbidden);
        }

        match self.members.update_member_role(organization_id, actor_id, target_id, role).await? {
            MemberManagementOutcome::Updated => Ok(()),
            MemberManagementOutcome::NotFound => Err(ManagementError::NotFound),
            MemberManagementOutcome::Forbidden => Err(ManagementError::Forbidden),
            MemberManagementOutcome::LastOwner => Err(ManagementError::LastOwner),
        }
    }

    pub async fn remove_member(&self, organization_id: i64, actor_id: i64, actor_role: OrganizationRole, target_id: i64) -> Result<(), ManagementError> {
        if !actor_role.can_manage_organization() || actor_id == target_id {
            return Err(ManagementError::Forbidden);
        }

        match self.members.remove_member(organization_id, actor_id, target_id).await? {
            MemberManagementOutcome::Updated => Ok(()),
            MemberManagementOutcome::NotFound => Err(ManagementError::NotFound),
            MemberManagementOutcome::Forbidden => Err(ManagementError::Forbidden),
            MemberManagementOutcome::LastOwner => Err(ManagementError::LastOwner),
        }
    }

    pub async fn create_invitation(&self, organization_id: i64, actor_role: OrganizationRole, email: &str, role: OrganizationRole) -> Result<CreatedInvitation, ManagementError> {
        if !actor_role.can_manage_organization() || role == OrganizationRole::Owner {
            return Err(ManagementError::Forbidden);
        }

        let email = email.trim().to_ascii_lowercase();
        if !crate::api::validation::is_valid_email(&email) {
            return Err(ManagementError::InvalidInput);
        }
        if self.members.find_member_credentials_by_email(&email).await?.is_some() {
            return Err(ManagementError::Conflict);
        }

        let code = Uuid::new_v4().simple().to_string();
        let invitation = CachedInvitation { id: Uuid::new_v4().simple().to_string(), organization_id, email, role, code: code.clone(), expires_at: Utc::now() + Duration::days(INVITATION_LIFETIME_DAYS), created_at: Utc::now() };
        let expires_at = invitation.expires_at;
        if !self.cache.create_invitation(&invitation).await? {
            return Err(ManagementError::Conflict);
        }
        Ok(CreatedInvitation { code, expires_at })
    }

    pub async fn revoke_invitation(&self, organization_id: i64, actor_role: OrganizationRole, invitation_id: &str) -> Result<(), ManagementError> {
        if !actor_role.can_manage_organization() {
            return Err(ManagementError::Forbidden);
        }
        if self.cache.revoke_invitation(organization_id, invitation_id).await? { Ok(()) } else { Err(ManagementError::NotFound) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::database::{CreateMemberError, DatabaseMemberWithOrganization, MemberCredentials, NewMember};
    use async_trait::async_trait;
    use std::{
        collections::HashMap,
        sync::{
            Mutex,
            atomic::{AtomicBool, AtomicI64, Ordering},
        },
        time::Duration as StdDuration,
    };

    struct FakeRepository {
        members: Mutex<Vec<DatabaseMember>>,
        next_member_id: AtomicI64,
    }

    impl FakeRepository {
        fn new(members: Vec<DatabaseMember>) -> Self {
            Self { members: Mutex::new(members), next_member_id: AtomicI64::new(100) }
        }

        fn service(repository: &Arc<Self>, cache: Arc<dyn Cache>) -> ManagementService {
            let members: Arc<dyn MemberRepository> = repository.clone();
            ManagementService::new(members, cache)
        }
    }

    #[derive(Default)]
    struct FakeCache {
        values: Mutex<HashMap<String, (Vec<u8>, std::time::Instant)>>,
        invitations: Mutex<Vec<CachedInvitation>>,
        unavailable: AtomicBool,
    }

    impl FakeCache {
        fn check_available(&self) -> Result<(), CacheError> {
            if self.unavailable.load(Ordering::SeqCst) { Err(CacheError::Unavailable) } else { Ok(()) }
        }
    }

    #[async_trait]
    impl Cache for FakeCache {
        async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, CacheError> {
            self.check_available()?;
            let values = self.values.lock().unwrap();
            Ok(values.get(key).filter(|(_, expires)| *expires > std::time::Instant::now()).map(|(value, _)| value.clone()))
        }

        async fn set(&self, key: &str, value: &[u8], ttl: StdDuration) -> Result<(), CacheError> {
            self.check_available()?;
            self.values.lock().unwrap().insert(key.to_owned(), (value.to_vec(), std::time::Instant::now() + ttl));
            Ok(())
        }

        async fn delete(&self, key: &str) -> Result<(), CacheError> {
            self.check_available()?;
            self.values.lock().unwrap().remove(key);
            Ok(())
        }

        async fn increment_with_expiry(&self, key: &str, ttl: StdDuration) -> Result<(u64, StdDuration), CacheError> {
            self.check_available()?;
            let mut values = self.values.lock().unwrap();
            let now = std::time::Instant::now();
            let (mut count, expires) = values.get(key).filter(|(_, expires)| *expires > now).map(|(value, expires)| (std::str::from_utf8(value).ok().and_then(|value| value.parse::<u64>().ok()).unwrap_or_default(), *expires)).unwrap_or((0, now + ttl));
            count += 1;
            values.insert(key.to_owned(), (count.to_string().into_bytes(), expires));
            Ok((count, expires.saturating_duration_since(now)))
        }

        async fn create_invitation(&self, invitation: &CachedInvitation) -> Result<bool, CacheError> {
            self.check_available()?;
            let mut invitations = self.invitations.lock().unwrap();
            if invitations.iter().any(|existing| existing.organization_id == invitation.organization_id && existing.email.eq_ignore_ascii_case(&invitation.email) && existing.expires_at > Utc::now()) {
                return Ok(false);
            }
            invitations.push(invitation.clone());
            Ok(true)
        }

        async fn find_invitation_by_code(&self, code: &str) -> Result<Option<CachedInvitation>, CacheError> {
            self.check_available()?;
            Ok(self.invitations.lock().unwrap().iter().find(|invitation| invitation.code == code && invitation.expires_at > Utc::now()).cloned())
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

        async fn consume_invitation(&self, code: &str) -> Result<Option<CachedInvitation>, CacheError> {
            self.check_available()?;
            let mut invitations = self.invitations.lock().unwrap();
            let Some(index) = invitations.iter().position(|invitation| invitation.code == code && invitation.expires_at > Utc::now()) else {
                return Ok(None);
            };
            Ok(Some(invitations.remove(index)))
        }
    }

    fn member(id: i64, organization_id: i64, role: OrganizationRole) -> DatabaseMember {
        let now = Utc::now();
        DatabaseMember { id, organization_id, email: format!("member{id}@example.com"), role, created_at: now, updated_at: now }
    }

    #[async_trait]
    impl MemberRepository for FakeRepository {
        async fn find_member_credentials_by_email(&self, email: &str) -> Result<Option<MemberCredentials>, DatabaseError> {
            Ok(self.members.lock().unwrap().iter().find(|member| member.email.eq_ignore_ascii_case(email)).map(|member| MemberCredentials { member_id: member.id, password_hash: "hash".to_owned() }))
        }

        async fn create_invited_member(&self, organization_id: i64, member: NewMember) -> Result<i64, CreateMemberError> {
            if member.role == OrganizationRole::Owner {
                return Err(CreateMemberError::InvalidRole);
            }
            let mut members = self.members.lock().unwrap();
            if members.iter().any(|existing| existing.email.eq_ignore_ascii_case(&member.email)) {
                return Err(CreateMemberError::MemberAlreadyExists);
            }
            let id = self.next_member_id.fetch_add(1, Ordering::SeqCst);
            let now = Utc::now();
            members.push(DatabaseMember { id, organization_id, email: member.email, role: member.role, created_at: now, updated_at: now });
            Ok(id)
        }

        async fn find_member_with_organization_by_member_id(&self, _member_id: i64) -> Result<Option<DatabaseMemberWithOrganization>, DatabaseError> {
            Ok(None)
        }

        async fn find_members_by_organization_id(&self, organization_id: i64) -> Result<Vec<DatabaseMember>, DatabaseError> {
            Ok(self.members.lock().unwrap().iter().filter(|member| member.organization_id == organization_id).cloned().collect())
        }

        async fn update_member_role(&self, organization_id: i64, actor_id: i64, target_member_id: i64, role: OrganizationRole) -> Result<MemberManagementOutcome, DatabaseError> {
            if actor_id == target_member_id || role == OrganizationRole::Owner {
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

    fn service(repository: &Arc<FakeRepository>) -> ManagementService {
        FakeRepository::service(repository, Arc::new(FakeCache::default()))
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
        service(&repository).change_member_role(7, 1, OrganizationRole::Owner, 2, OrganizationRole::Recruiter).await.unwrap();
        assert_eq!(repository.members.lock().unwrap().iter().find(|member| member.id == 2).unwrap().role, OrganizationRole::Recruiter);
    }

    #[tokio::test]
    async fn admin_can_change_roles_but_cannot_assign_owner_or_change_owner() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, OrganizationRole::Admin), member(2, 7, OrganizationRole::Member), member(3, 7, OrganizationRole::Owner)]));
        let service = service(&repository);
        service.change_member_role(7, 1, OrganizationRole::Admin, 2, OrganizationRole::Recruiter).await.unwrap();
        assert!(matches!(service.change_member_role(7, 1, OrganizationRole::Admin, 2, OrganizationRole::Owner).await, Err(ManagementError::Forbidden)));
        assert!(matches!(service.change_member_role(7, 1, OrganizationRole::Admin, 3, OrganizationRole::Member).await, Err(ManagementError::Forbidden)));
    }

    #[tokio::test]
    async fn members_cannot_change_roles_and_cross_organization_targets_are_rejected() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, OrganizationRole::Owner), member(2, 20, OrganizationRole::Recruiter), member(3, 7, OrganizationRole::Member)]));
        let service = service(&repository);
        assert!(matches!(service.change_member_role(7, 3, OrganizationRole::Member, 2, OrganizationRole::Admin).await, Err(ManagementError::Forbidden)));
        assert!(matches!(service.change_member_role(7, 1, OrganizationRole::Owner, 2, OrganizationRole::Admin).await, Err(ManagementError::NotFound)));
    }

    #[tokio::test]
    async fn members_can_be_removed_only_by_admins_and_owners_within_their_organization() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, OrganizationRole::Admin), member(2, 7, OrganizationRole::Member), member(3, 7, OrganizationRole::Owner), member(4, 20, OrganizationRole::Member)]));
        let service = service(&repository);
        service.remove_member(7, 1, OrganizationRole::Admin, 2).await.unwrap();
        assert!(matches!(service.remove_member(7, 1, OrganizationRole::Admin, 3).await, Err(ManagementError::Forbidden)));
        assert!(matches!(service.remove_member(7, 3, OrganizationRole::Owner, 4).await, Err(ManagementError::NotFound)));
        assert!(matches!(service.remove_member(7, 4, OrganizationRole::Member, 3).await, Err(ManagementError::Forbidden)));
    }

    #[tokio::test]
    async fn last_owner_cannot_be_removed_or_demoted() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, OrganizationRole::Owner)]));
        let service = service(&repository);
        assert!(matches!(service.remove_member(7, 1, OrganizationRole::Owner, 1).await, Err(ManagementError::Forbidden)));
        assert!(matches!(service.change_member_role(7, 1, OrganizationRole::Owner, 1, OrganizationRole::Member).await, Err(ManagementError::Forbidden)));
        assert_eq!(repository.members.lock().unwrap()[0].role, OrganizationRole::Owner);
    }

    #[tokio::test]
    async fn invitations_are_cached_and_revocation_removes_the_join_code() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, OrganizationRole::Admin)]));
        let cache = Arc::new(FakeCache::default());
        let service = FakeRepository::service(&repository, cache.clone());
        let created = service.create_invitation(7, OrganizationRole::Admin, "New.Member@Example.com", OrganizationRole::Recruiter).await.unwrap();
        let invitation = cache.find_invitation_by_code(&created.code).await.unwrap().unwrap();
        assert_eq!(invitation.email, "new.member@example.com");
        assert_eq!(service.list_members(7).await.unwrap().1.len(), 1);

        service.revoke_invitation(7, OrganizationRole::Admin, &invitation.id).await.unwrap();
        assert!(cache.find_invitation_by_code(&created.code).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn unauthorized_users_cannot_revoke_invitations() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, OrganizationRole::Member)]));
        let service = service(&repository);
        assert!(matches!(service.revoke_invitation(7, OrganizationRole::Member, "missing").await, Err(ManagementError::Forbidden)));
    }

    #[tokio::test]
    async fn invitation_creation_fails_when_cache_is_unavailable() {
        let repository = Arc::new(FakeRepository::new(vec![member(1, 7, OrganizationRole::Admin)]));
        let cache = Arc::new(FakeCache::default());
        cache.unavailable.store(true, Ordering::SeqCst);
        let service = FakeRepository::service(&repository, cache);
        assert!(matches!(service.create_invitation(7, OrganizationRole::Admin, "new@example.com", OrganizationRole::Member).await, Err(ManagementError::Cache(CacheError::Unavailable))));
    }
}
