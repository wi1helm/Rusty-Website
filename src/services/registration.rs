use std::sync::Arc;

use crate::{
    auth::{AuthenticationError, Authenticator, password::PasswordService, session::Session},
    storage::{
        cache::{Cache, CacheError},
        database::{CreateMemberError, CreateOrganizationError, MemberRepository, NewMember, NewOrganization, OrganizationRepository, OrganizationRole},
    },
};

pub struct RegistrationService {
    organizations: Arc<dyn OrganizationRepository>,
    members: Arc<dyn MemberRepository>,
    cache: Arc<dyn Cache>,
    authenticator: Arc<Authenticator>,
    passwords: Arc<PasswordService>,
}

#[derive(Debug, thiserror::Error)]
pub enum RegistrationError {
    #[error("password hashing failed: {0}")]
    PasswordHash(String),
    #[error("organization creation failed")]
    Organization(#[from] CreateOrganizationError),
    #[error("member creation failed")]
    Member(#[from] CreateMemberError),
    #[error("invitation is invalid, expired, revoked, or already used")]
    InvalidInvitation,
    #[error("an account already exists for the invitation email")]
    EmailAlreadyExists,
    #[error("cache operation failed")]
    Cache(#[from] CacheError),
    #[error("account was created but a session could not be established")]
    AccountCreatedWithoutSession,
    #[error("authentication operation failed")]
    Authentication(#[from] AuthenticationError),
}

impl RegistrationService {
    pub(crate) fn new(organizations: Arc<dyn OrganizationRepository>, members: Arc<dyn MemberRepository>, cache: Arc<dyn Cache>, authenticator: Arc<Authenticator>, passwords: Arc<PasswordService>) -> Self {
        Self { organizations, members, cache, authenticator, passwords }
    }

    pub async fn create_organization(&self, organization: NewOrganization, email: String, password: String) -> Result<Session, RegistrationError> {
        let password_hash = self.passwords.hash_password(password).await.map_err(|error| RegistrationError::PasswordHash(error.to_string()))?;
        let owner = NewMember { email, password_hash, role: OrganizationRole::Owner };
        let (_, owner_id) = self.organizations.create_organization_with_owner_and_profile(organization, owner).await?;
        self.login_created_member(owner_id).await
    }

    pub async fn join_organization(&self, code: &str, password: String) -> Result<Session, RegistrationError> {
        if code.len() != 32 || !code.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(RegistrationError::InvalidInvitation);
        }
        if self.cache.find_invitation_by_code(code).await?.is_none() {
            return Err(RegistrationError::InvalidInvitation);
        }
        let password_hash = self.passwords.hash_password(password).await.map_err(|error| RegistrationError::PasswordHash(error.to_string()))?;
        let invitation = self.cache.consume_invitation(code).await?.ok_or(RegistrationError::InvalidInvitation)?;
        if invitation.role == OrganizationRole::Owner {
            return Err(RegistrationError::InvalidInvitation);
        }

        let member = NewMember { email: invitation.email.clone(), password_hash, role: invitation.role };
        let member_id = match self.members.create_invited_member(invitation.organization_id, member).await {
            Ok(member_id) => member_id,
            Err(CreateMemberError::MemberAlreadyExists) => {
                if let Err(cache_error) = self.cache.create_invitation(&invitation).await {
                    tracing::error!(?cache_error, "failed to restore invitation after the email was already registered");
                }
                return Err(RegistrationError::EmailAlreadyExists);
            }
            Err(CreateMemberError::InvalidRole) => return Err(RegistrationError::InvalidInvitation),
            Err(error @ CreateMemberError::Database(_)) => {
                if let Err(cache_error) = self.cache.create_invitation(&invitation).await {
                    tracing::error!(?cache_error, "failed to restore invitation after member creation failed");
                }
                return Err(RegistrationError::Member(error));
            }
        };
        self.login_created_member(member_id).await
    }

    async fn login_created_member(&self, member_id: i64) -> Result<Session, RegistrationError> {
        match self.authenticator.login_member(member_id).await {
            Ok(session) => Ok(session),
            Err(AuthenticationError::Session(_)) => Err(RegistrationError::AccountCreatedWithoutSession),
            Err(error) => Err(RegistrationError::Authentication(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        auth::session::SessionManager,
        storage::{
            cache::CachedInvitation,
            database::{CreateMemberError, DatabaseError, DatabaseMember, DatabaseMemberWithOrganization, DatabaseOrganization, MemberCredentials, MemberManagementOutcome, OrganizationUpdateOutcome},
        },
    };
    use async_trait::async_trait;
    use chrono::{Duration, Utc};
    use std::{
        collections::HashMap,
        sync::{
            Mutex,
            atomic::{AtomicI64, Ordering},
        },
        time::Duration as StdDuration,
    };

    #[derive(Default)]
    struct FakeCache {
        values: Mutex<HashMap<String, Vec<u8>>>,
        invitations: Mutex<Vec<CachedInvitation>>,
        unavailable: std::sync::atomic::AtomicBool,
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
            Ok(self.values.lock().unwrap().get(key).cloned())
        }

        async fn set(&self, key: &str, value: &[u8], _ttl: StdDuration) -> Result<(), CacheError> {
            self.check_available()?;
            self.values.lock().unwrap().insert(key.to_owned(), value.to_vec());
            Ok(())
        }

        async fn delete(&self, key: &str) -> Result<(), CacheError> {
            self.check_available()?;
            self.values.lock().unwrap().remove(key);
            Ok(())
        }

        async fn increment_with_expiry(&self, _key: &str, ttl: StdDuration) -> Result<(u64, StdDuration), CacheError> {
            self.check_available()?;
            Ok((1, ttl))
        }

        async fn create_invitation(&self, invitation: &CachedInvitation) -> Result<bool, CacheError> {
            self.check_available()?;
            self.invitations.lock().unwrap().push(invitation.clone());
            Ok(true)
        }

        async fn find_invitation_by_code(&self, code: &str) -> Result<Option<CachedInvitation>, CacheError> {
            self.check_available()?;
            Ok(self.invitations.lock().unwrap().iter().find(|invitation| invitation.code == code && invitation.expires_at > Utc::now()).cloned())
        }

        async fn list_invitations(&self, organization_id: i64) -> Result<Vec<CachedInvitation>, CacheError> {
            self.check_available()?;
            Ok(self.invitations.lock().unwrap().iter().filter(|invitation| invitation.organization_id == organization_id).cloned().collect())
        }

        async fn revoke_invitation(&self, organization_id: i64, id: &str) -> Result<bool, CacheError> {
            self.check_available()?;
            let mut invitations = self.invitations.lock().unwrap();
            let Some(index) = invitations.iter().position(|invitation| invitation.organization_id == organization_id && invitation.id == id) else {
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

    #[derive(Default)]
    struct FakeRepository {
        members: Mutex<Vec<DatabaseMember>>,
        next_member_id: AtomicI64,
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
            let id = self.next_member_id.fetch_add(1, Ordering::SeqCst) + 1;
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

        async fn update_member_role(&self, _organization_id: i64, _actor_id: i64, _target_member_id: i64, _role: OrganizationRole) -> Result<MemberManagementOutcome, DatabaseError> {
            Ok(MemberManagementOutcome::NotFound)
        }

        async fn remove_member(&self, _organization_id: i64, _actor_id: i64, _target_member_id: i64) -> Result<MemberManagementOutcome, DatabaseError> {
            Ok(MemberManagementOutcome::NotFound)
        }
    }

    struct FakeOrganizations;

    #[async_trait]
    impl OrganizationRepository for FakeOrganizations {
        async fn create_organization_with_owner_and_profile(&self, _organization: NewOrganization, _owner: NewMember) -> Result<(i64, i64), CreateOrganizationError> {
            Ok((1, 1))
        }

        async fn find_organization_by_organization_id(&self, _organization_id: i64) -> Result<Option<DatabaseOrganization>, DatabaseError> {
            Ok(None)
        }

        async fn find_organization_by_slug(&self, _slug: &str) -> Result<Option<DatabaseOrganization>, DatabaseError> {
            Ok(None)
        }

        async fn update_organization_slug(&self, _organization_id: i64, _actor_id: i64, _slug: &str) -> Result<OrganizationUpdateOutcome, DatabaseError> {
            Ok(OrganizationUpdateOutcome::NotFound)
        }
    }

    fn setup() -> (RegistrationService, Arc<FakeCache>, Arc<FakeRepository>) {
        let cache = Arc::new(FakeCache::default());
        let members = Arc::new(FakeRepository::default());
        let cache_trait: Arc<dyn Cache> = cache.clone();
        let members_trait: Arc<dyn MemberRepository> = members.clone();
        let passwords = Arc::new(PasswordService::new(1));
        let sessions = Arc::new(SessionManager::new(cache_trait.clone()));
        let authenticator = Arc::new(Authenticator::new(members_trait.clone(), sessions, passwords.clone()));
        (RegistrationService::new(Arc::new(FakeOrganizations), members_trait, cache_trait, authenticator, passwords), cache, members)
    }

    fn invitation(code: &str) -> CachedInvitation {
        CachedInvitation { id: "invite-id".to_owned(), organization_id: 7, email: "joiner@example.com".to_owned(), role: OrganizationRole::Recruiter, code: code.to_owned(), expires_at: Utc::now() + Duration::days(1), created_at: Utc::now() }
    }

    #[tokio::test]
    async fn revoked_invitation_cannot_be_joined_and_successful_join_is_single_use() {
        let (service, cache, members) = setup();
        cache.create_invitation(&invitation(&"a".repeat(32))).await.unwrap();
        cache.revoke_invitation(7, "invite-id").await.unwrap();
        assert!(matches!(service.join_organization(&"a".repeat(32), "long-enough-password".to_owned()).await, Err(RegistrationError::InvalidInvitation)));

        cache.create_invitation(&invitation(&"b".repeat(32))).await.unwrap();
        service.join_organization(&"b".repeat(32), "long-enough-password".to_owned()).await.unwrap();
        assert_eq!(members.members.lock().unwrap().len(), 1);
        assert!(matches!(service.join_organization(&"b".repeat(32), "another-long-password".to_owned()).await, Err(RegistrationError::InvalidInvitation)));
    }

    #[tokio::test]
    async fn joining_fails_closed_when_the_cache_is_unavailable() {
        let (service, cache, members) = setup();
        cache.unavailable.store(true, Ordering::SeqCst);
        assert!(matches!(service.join_organization(&"c".repeat(32), "long-enough-password".to_owned()).await, Err(RegistrationError::Cache(CacheError::Unavailable))));
        assert!(members.members.lock().unwrap().is_empty());
    }
}
