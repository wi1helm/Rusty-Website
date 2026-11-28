use std::{sync::Arc, time::Duration};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::password::PasswordService;
use crate::auth::session::Session;
use crate::auth::{AuthenticatedUser, AuthenticationError, Authenticator};
use crate::services::rate_limiter::{RateLimitError, RateLimiter};
use crate::storage::cache::{Cache, CacheError};
use crate::storage::database::{CreateMemberError, CreateOrganizationError, DatabaseError, DatabaseMember, MemberRepository, NewMember, NewOrganization, OrganizationRepository, OrganizationRole};

const INVITATION_TTL: Duration = Duration::from_secs(60 * 60 * 24 * 7);
const INVITATION_CODE_ATTEMPTS: usize = 3;

#[derive(Debug, Clone)]
pub struct PendingInvitation {
    pub email: String,
    pub code: String,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
struct InvitationRecord {
    organization_id: i64,
    email: String,
    expires_at: DateTime<Utc>,
}

pub struct RegistrationService {
    members: Arc<dyn MemberRepository>,
    cache: Arc<dyn Cache>,
    rate_limiter: Arc<RateLimiter>,
    authenticator: Arc<Authenticator>,
    passwords: Arc<PasswordService>,
}

#[derive(Debug, thiserror::Error)]
pub enum RegistrationError {
    #[error("password hashing failed")]
    PasswordHash(String),
    #[error("organization creation failed")]
    Organization(CreateOrganizationError),
    #[error("account created but session establishment failed")]
    AccountCreatedWithoutSession,
    #[error("authentication failed")]
    Authentication(AuthenticationError),
    #[error("invitation management is not allowed for this role")]
    InvitationPermissionDenied,
    #[error("invalid or expired invitation")]
    InvalidInvitation,
    #[error("email address is already registered")]
    EmailAlreadyRegistered,
    #[error("database operation failed")]
    Database(DatabaseError),
    #[error("member creation failed")]
    MemberCreation(CreateMemberError),
    #[error("invitation storage failed")]
    Cache(CacheError),
    #[error("rate limit check failed")]
    RateLimit(RateLimitError),
    #[error("invitation could not be encoded")]
    InvitationSerialization(serde_json::Error),
    #[error("could not generate a unique invitation code")]
    InvitationCodeCollision,
}

impl RegistrationService {
    pub(crate) fn new(members: Arc<dyn MemberRepository>, cache: Arc<dyn Cache>, rate_limiter: Arc<RateLimiter>, authenticator: Arc<Authenticator>, passwords: Arc<PasswordService>) -> Self {
        Self { members, cache, rate_limiter, authenticator, passwords }
    }

    pub async fn list_members(&self, user: &AuthenticatedUser) -> Result<Vec<DatabaseMember>, RegistrationError> {
        self.members.find_members_by_organization_id(user.organization.id).await.map_err(RegistrationError::Database)
    }

    pub async fn list_pending_invitations(&self, user: &AuthenticatedUser) -> Result<Vec<PendingInvitation>, RegistrationError> {
        require_invitation_manager(user)?;

        let codes = self.cache.pending_invitation_codes(user.organization.id).await.map_err(RegistrationError::Cache)?;
        let now = Utc::now();
        let mut invitations = Vec::with_capacity(codes.len());

        for code in codes {
            let Some(value) = self.cache.get_pending_invitation(&code).await.map_err(RegistrationError::Cache)? else {
                continue;
            };
            let invitation: InvitationRecord = match serde_json::from_slice(&value) {
                Ok(invitation) => invitation,
                Err(error) => {
                    tracing::error!(organization_id = user.organization.id, ?error, "invalid pending invitation record");
                    self.cache.remove_pending_invitation(user.organization.id, &code).await.map_err(RegistrationError::Cache)?;
                    continue;
                }
            };

            if invitation.organization_id != user.organization.id {
                tracing::error!(organization_id = user.organization.id, "pending invitation index references a different organization");
                continue;
            }
            if invitation.expires_at <= now {
                self.cache.remove_pending_invitation(user.organization.id, &code).await.map_err(RegistrationError::Cache)?;
                continue;
            }

            invitations.push(PendingInvitation { email: invitation.email, code, expires_at: invitation.expires_at });
        }

        invitations.sort_by(|left, right| left.expires_at.cmp(&right.expires_at));
        Ok(invitations)
    }

    pub async fn create_invitation(&self, user: &AuthenticatedUser, email: String) -> Result<PendingInvitation, RegistrationError> {
        require_invitation_manager(user)?;
        self.rate_limiter.check_invitation_issue_request(user.organization.id, user.member_id).await.map_err(RegistrationError::RateLimit)?;

        if self.members.find_member_credentials_by_email(&email).await.map_err(RegistrationError::Database)?.is_some() {
            return Err(RegistrationError::EmailAlreadyRegistered);
        }

        for _ in 0..INVITATION_CODE_ATTEMPTS {
            let code = Uuid::new_v4().simple().to_string();
            let expires_at = Utc::now() + chrono::Duration::seconds(INVITATION_TTL.as_secs() as i64);
            let record = InvitationRecord { organization_id: user.organization.id, email: email.clone(), expires_at };
            let value = serde_json::to_vec(&record).map_err(RegistrationError::InvitationSerialization)?;
            if self.cache.create_pending_invitation(user.organization.id, &code, &value, INVITATION_TTL).await.map_err(RegistrationError::Cache)? {
                return Ok(PendingInvitation { email, code, expires_at });
            }
        }

        Err(RegistrationError::InvitationCodeCollision)
    }

    pub async fn join(&self, email: String, password: String, code: String) -> Result<Session, RegistrationError> {
        if code.len() != 32 || !code.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(RegistrationError::InvalidInvitation);
        }
        self.rate_limiter.check_join_email_request(&email).await.map_err(RegistrationError::RateLimit)?;

        let code = code.to_ascii_lowercase();
        let Some(value) = self.cache.get_pending_invitation(&code).await.map_err(RegistrationError::Cache)? else {
            return Err(RegistrationError::InvalidInvitation);
        };
        let invitation: InvitationRecord = serde_json::from_slice(&value).map_err(RegistrationError::InvitationSerialization)?;
        if invitation.email != email {
            return Err(RegistrationError::InvalidInvitation);
        }
        if invitation.expires_at <= Utc::now() {
            self.cache.remove_pending_invitation(invitation.organization_id, &code).await.map_err(RegistrationError::Cache)?;
            return Err(RegistrationError::InvalidInvitation);
        }
        if self.members.find_member_credentials_by_email(&email).await.map_err(RegistrationError::Database)?.is_some() {
            return Err(RegistrationError::EmailAlreadyRegistered);
        }

        let password_hash = self.passwords.hash_password(password).await.map_err(|error| RegistrationError::PasswordHash(error.to_string()))?;
        let member_id = match self.members.create_member_for_organization(invitation.organization_id, NewMember { email, password_hash, role: OrganizationRole::Member }).await {
            Ok(member_id) => member_id,
            Err(CreateMemberError::MemberAlreadyExists) => return Err(RegistrationError::EmailAlreadyRegistered),
            Err(error) => return Err(RegistrationError::MemberCreation(error)),
        };

        if let Err(error) = self.cache.remove_pending_invitation(invitation.organization_id, &code).await {
            tracing::error!(?error, organization_id = invitation.organization_id, member_id, "failed to remove invitation after member creation");
        }

        match self.authenticator.login_member(member_id).await {
            Ok(session) => Ok(session),
            Err(AuthenticationError::Session(_)) => Err(RegistrationError::AccountCreatedWithoutSession),
            Err(error) => Err(RegistrationError::Authentication(error)),
        }
    }
}

fn require_invitation_manager(user: &AuthenticatedUser) -> Result<(), RegistrationError> {
    if matches!(user.role, OrganizationRole::Owner | OrganizationRole::Admin) { Ok(()) } else { Err(RegistrationError::InvitationPermissionDenied) }
}

// Organization creation remains a separate signup workflow; invitation acceptance is handled by
// RegistrationService and deliberately does not treat an email/code pair as inbox verification.
pub async fn create_organization(organizations: &dyn OrganizationRepository, authenticator: &Authenticator, passwords: &PasswordService, organization: NewOrganization, email: String, password: String) -> Result<Session, RegistrationError> {
    let password_hash = passwords.hash_password(password).await.map_err(|error| RegistrationError::PasswordHash(error.to_string()))?;

    let owner = NewMember { email, password_hash, role: OrganizationRole::Owner };
    let (_, owner_id) = organizations.create_organization_with_owner_and_profile(organization, owner).await.map_err(RegistrationError::Organization)?;

    match authenticator.login_member(owner_id).await {
        Ok(session) => Ok(session),
        Err(AuthenticationError::Session(_)) => Err(RegistrationError::AccountCreatedWithoutSession),
        Err(error) => Err(RegistrationError::Authentication(error)),
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::{HashMap, HashSet},
        sync::{
            Arc, Mutex,
            atomic::{AtomicBool, AtomicI64, Ordering},
        },
        time::{Duration, Instant},
    };

    use async_trait::async_trait;

    use super::*;
    use crate::{
        auth::{AssociatedOrganization, session::SessionManager},
        config::RateLimitConfig,
        services::rate_limiter::RateLimiter,
        storage::{
            cache::invitation_cache_key,
            database::{CreateMemberError, DatabaseMemberWithOrganization, MemberCredentials},
        },
    };

    #[derive(Default)]
    struct TestCache {
        values: Mutex<HashMap<String, (Vec<u8>, Instant)>>,
        invitation_indexes: Mutex<HashMap<i64, HashSet<String>>>,
        counters: Mutex<HashMap<String, (u64, Instant)>>,
        fail_invitations: AtomicBool,
        fail_invitation_removal: AtomicBool,
    }

    impl TestCache {
        fn insert_invitation(&self, organization_id: i64, code: &str, value: Vec<u8>, ttl: Duration) {
            self.values.lock().unwrap().insert(invitation_cache_key(code), (value, Instant::now() + ttl));
            self.invitation_indexes.lock().unwrap().entry(organization_id).or_default().insert(code.to_owned());
        }
    }

    #[async_trait]
    impl Cache for TestCache {
        async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, CacheError> {
            let mut values = self.values.lock().unwrap();
            match values.get(key) {
                Some((_, expires_at)) if *expires_at <= Instant::now() => {
                    values.remove(key);
                    Ok(None)
                }
                Some((value, _)) => Ok(Some(value.clone())),
                None => Ok(None),
            }
        }

        async fn set(&self, key: &str, value: &[u8], ttl: Duration) -> Result<(), CacheError> {
            self.values.lock().unwrap().insert(key.to_owned(), (value.to_vec(), Instant::now() + ttl));
            Ok(())
        }

        async fn delete(&self, key: &str) -> Result<(), CacheError> {
            self.values.lock().unwrap().remove(key);
            Ok(())
        }

        async fn increment_with_expiry(&self, key: &str, ttl: Duration) -> Result<(u64, Duration), CacheError> {
            let now = Instant::now();
            let mut counters = self.counters.lock().unwrap();
            let (mut count, expires_at) = counters.get(key).filter(|(_, expires_at)| *expires_at > now).copied().unwrap_or((0, now + ttl));
            count += 1;
            counters.insert(key.to_owned(), (count, expires_at));
            Ok((count, expires_at.saturating_duration_since(now)))
        }

        async fn create_pending_invitation(&self, organization_id: i64, code: &str, value: &[u8], ttl: Duration) -> Result<bool, CacheError> {
            if self.fail_invitations.load(Ordering::SeqCst) {
                return Err(CacheError::Unavailable);
            }
            let key = invitation_cache_key(code);
            let mut values = self.values.lock().unwrap();
            if values.contains_key(&key) {
                return Ok(false);
            }
            values.insert(key, (value.to_vec(), Instant::now() + ttl));
            self.invitation_indexes.lock().unwrap().entry(organization_id).or_default().insert(code.to_owned());
            Ok(true)
        }

        async fn pending_invitation_codes(&self, organization_id: i64) -> Result<Vec<String>, CacheError> {
            if self.fail_invitations.load(Ordering::SeqCst) {
                return Err(CacheError::Unavailable);
            }
            let values = self.values.lock().unwrap();
            let mut indexes = self.invitation_indexes.lock().unwrap();
            let Some(codes) = indexes.get_mut(&organization_id) else {
                return Ok(Vec::new());
            };
            codes.retain(|code| values.get(&invitation_cache_key(code)).is_some_and(|(_, expires_at)| *expires_at > Instant::now()));
            Ok(codes.iter().cloned().collect())
        }

        async fn remove_pending_invitation(&self, organization_id: i64, code: &str) -> Result<(), CacheError> {
            if self.fail_invitations.load(Ordering::SeqCst) || self.fail_invitation_removal.load(Ordering::SeqCst) {
                return Err(CacheError::Unavailable);
            }
            self.values.lock().unwrap().remove(&invitation_cache_key(code));
            if let Some(codes) = self.invitation_indexes.lock().unwrap().get_mut(&organization_id) {
                codes.remove(code);
            }
            Ok(())
        }

        async fn get_pending_invitation(&self, code: &str) -> Result<Option<Vec<u8>>, CacheError> {
            if self.fail_invitations.load(Ordering::SeqCst) {
                return Err(CacheError::Unavailable);
            }
            self.get(&invitation_cache_key(code)).await
        }
    }

    #[derive(Default)]
    struct TestMembers {
        members: Mutex<HashMap<String, (DatabaseMember, String)>>,
        next_id: AtomicI64,
        fail_member_creation: AtomicBool,
    }

    impl TestMembers {
        fn insert_member(&self, member: DatabaseMember, password_hash: &str) {
            self.members.lock().unwrap().insert(member.email.clone(), (member, password_hash.to_owned()));
        }

        fn count(&self) -> usize {
            self.members.lock().unwrap().len()
        }
    }

    #[async_trait]
    impl MemberRepository for TestMembers {
        async fn find_member_credentials_by_email(&self, email: &str) -> Result<Option<MemberCredentials>, DatabaseError> {
            Ok(self.members.lock().unwrap().get(email).map(|(member, password_hash)| MemberCredentials { member_id: member.id, password_hash: password_hash.clone() }))
        }

        async fn find_members_by_organization_id(&self, organization_id: i64) -> Result<Vec<DatabaseMember>, DatabaseError> {
            Ok(self.members.lock().unwrap().values().filter(|(member, _)| member.organization_id == organization_id).map(|(member, _)| member.clone()).collect())
        }

        async fn create_member_for_organization(&self, organization_id: i64, member: NewMember) -> Result<i64, CreateMemberError> {
            if self.fail_member_creation.load(Ordering::SeqCst) {
                return Err(CreateMemberError::Database(DatabaseError::Other("test member insert failure".to_owned())));
            }
            let mut members = self.members.lock().unwrap();
            if members.contains_key(&member.email) {
                return Err(CreateMemberError::MemberAlreadyExists);
            }
            let id = self.next_id.fetch_add(1, Ordering::SeqCst) + 1;
            let now = Utc::now();
            let database_member = DatabaseMember { id, organization_id, email: member.email.clone(), role: member.role, created_at: now, updated_at: now };
            members.insert(member.email, (database_member, member.password_hash));
            Ok(id)
        }

        async fn find_member_with_organization_by_member_id(&self, _member_id: i64) -> Result<Option<DatabaseMemberWithOrganization>, DatabaseError> {
            Ok(None)
        }
    }

    fn setup() -> (RegistrationService, Arc<TestMembers>, Arc<TestCache>) {
        let members = Arc::new(TestMembers::default());
        let cache = Arc::new(TestCache::default());
        let cache_for_services: Arc<dyn Cache> = cache.clone();
        let rate_limiter = Arc::new(RateLimiter::new(cache_for_services.clone(), RateLimitConfig::default(), "tests use a non-production hmac secret".to_owned(), Vec::new()));
        let passwords = Arc::new(PasswordService::new(1));
        let session_manager = Arc::new(SessionManager::new(cache_for_services.clone()));
        let authenticator = Arc::new(Authenticator::new(members.clone(), session_manager, passwords.clone()));
        let service = RegistrationService::new(members.clone(), cache_for_services, rate_limiter, authenticator, passwords);
        (service, members, cache)
    }

    fn user(role: OrganizationRole) -> AuthenticatedUser {
        AuthenticatedUser { member_id: 1, organization: AssociatedOrganization { id: 7, name: "Example".to_owned() }, role }
    }

    #[tokio::test]
    async fn manager_can_issue_code_and_email_bound_join_is_single_use() {
        let (service, members, _) = setup();
        let admin = user(OrganizationRole::Admin);
        let invitation = service.create_invitation(&admin, "new@example.com".to_owned()).await.unwrap();

        assert_eq!(invitation.code.len(), 32);
        assert!(invitation.expires_at > Utc::now());
        assert_eq!(service.list_pending_invitations(&admin).await.unwrap()[0].code, invitation.code);
        assert!(matches!(service.join("other@example.com".to_owned(), "password".to_owned(), invitation.code.clone()).await, Err(RegistrationError::InvalidInvitation)));

        let session = service.join("new@example.com".to_owned(), "password".to_owned(), invitation.code.clone()).await.unwrap();
        assert_eq!(session.member_id, 1);
        let member = service.list_members(&admin).await.unwrap().pop().unwrap();
        assert_eq!(member.role, OrganizationRole::Member);
        assert_eq!(member.email, "new@example.com");
        assert!(service.list_pending_invitations(&admin).await.unwrap().is_empty());
        assert!(matches!(service.join("new@example.com".to_owned(), "password".to_owned(), invitation.code).await, Err(RegistrationError::InvalidInvitation)));
        assert_eq!(members.count(), 1);
    }

    #[tokio::test]
    async fn ordinary_member_cannot_create_or_retrieve_invitation_codes() {
        let (service, _, _) = setup();
        let member = user(OrganizationRole::Member);

        assert!(matches!(service.create_invitation(&member, "new@example.com".to_owned()).await, Err(RegistrationError::InvitationPermissionDenied)));
        assert!(matches!(service.list_pending_invitations(&member).await, Err(RegistrationError::InvitationPermissionDenied)));
    }

    #[tokio::test]
    async fn invitation_storage_failures_are_reported_without_creating_an_invitation() {
        let (service, _, cache) = setup();
        cache.fail_invitations.store(true, Ordering::SeqCst);

        assert!(matches!(service.create_invitation(&user(OrganizationRole::Owner), "new@example.com".to_owned()).await, Err(RegistrationError::Cache(CacheError::Unavailable))));
    }

    #[tokio::test]
    async fn invitation_lookup_failure_does_not_create_a_member() {
        let (service, members, cache) = setup();
        let invitation = service.create_invitation(&user(OrganizationRole::Owner), "lookup@example.com".to_owned()).await.unwrap();
        cache.fail_invitations.store(true, Ordering::SeqCst);

        assert!(matches!(service.join("lookup@example.com".to_owned(), "password".to_owned(), invitation.code).await, Err(RegistrationError::Cache(CacheError::Unavailable))));
        assert_eq!(members.count(), 0);
    }

    #[tokio::test]
    async fn member_insert_failure_preserves_the_pending_invitation() {
        let (service, members, _) = setup();
        let owner = user(OrganizationRole::Owner);
        let invitation = service.create_invitation(&owner, "database@example.com".to_owned()).await.unwrap();
        members.fail_member_creation.store(true, Ordering::SeqCst);

        assert!(matches!(service.join("database@example.com".to_owned(), "password".to_owned(), invitation.code).await, Err(RegistrationError::MemberCreation(CreateMemberError::Database(_)))));
        assert_eq!(members.count(), 0);
        assert_eq!(service.list_pending_invitations(&owner).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn cache_cleanup_failure_does_not_allow_a_second_account() {
        let (service, members, cache) = setup();
        let owner = user(OrganizationRole::Owner);
        let invitation = service.create_invitation(&owner, "cleanup@example.com".to_owned()).await.unwrap();
        cache.fail_invitation_removal.store(true, Ordering::SeqCst);

        assert!(service.join("cleanup@example.com".to_owned(), "password".to_owned(), invitation.code.clone()).await.is_ok());
        assert_eq!(service.list_pending_invitations(&owner).await.unwrap().len(), 1);
        assert!(matches!(service.join("cleanup@example.com".to_owned(), "password".to_owned(), invitation.code).await, Err(RegistrationError::EmailAlreadyRegistered)));
        assert_eq!(members.count(), 1);
    }

    #[tokio::test]
    async fn existing_email_and_expired_code_are_rejected_without_creating_a_member() {
        let (service, members, cache) = setup();
        let now = Utc::now();
        members.insert_member(DatabaseMember { id: 50, organization_id: 9, email: "used@example.com".to_owned(), role: OrganizationRole::Member, created_at: now, updated_at: now }, "existing-hash");
        let owner = user(OrganizationRole::Owner);
        assert!(matches!(service.create_invitation(&owner, "used@example.com".to_owned()).await, Err(RegistrationError::EmailAlreadyRegistered)));

        let used_code = "abcdef0123456789abcdef0123456789";
        let used_record = InvitationRecord { organization_id: 7, email: "used@example.com".to_owned(), expires_at: Utc::now() + chrono::Duration::hours(1) };
        cache.insert_invitation(7, used_code, serde_json::to_vec(&used_record).unwrap(), Duration::from_secs(3600));
        assert!(matches!(service.join("used@example.com".to_owned(), "password".to_owned(), used_code.to_owned()).await, Err(RegistrationError::EmailAlreadyRegistered)));

        let code = "0123456789abcdef0123456789abcdef";
        let record = InvitationRecord { organization_id: 7, email: "expired@example.com".to_owned(), expires_at: Utc::now() - chrono::Duration::seconds(1) };
        cache.insert_invitation(7, code, serde_json::to_vec(&record).unwrap(), Duration::from_secs(60));
        assert!(matches!(service.join("expired@example.com".to_owned(), "password".to_owned(), code.to_owned()).await, Err(RegistrationError::InvalidInvitation)));
        assert_eq!(members.count(), 1);
    }

    #[tokio::test]
    async fn concurrent_redemption_creates_only_one_account() {
        let (service, members, _) = setup();
        let invitation = service.create_invitation(&user(OrganizationRole::Owner), "race@example.com".to_owned()).await.unwrap();

        let (first, second) = tokio::join!(service.join("race@example.com".to_owned(), "first password".to_owned(), invitation.code.clone()), service.join("race@example.com".to_owned(), "second password".to_owned(), invitation.code),);

        assert_ne!(first.is_ok(), second.is_ok());
        assert_eq!(members.count(), 1);
    }
}
