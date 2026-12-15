use std::sync::Arc;

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
use uuid::Uuid;

use crate::{
    auth::{AuthenticationError, Authenticator, password::PasswordService, session::Session},
    storage::{
        cache::{CacheError, CachedInvitation, InvitationRepository, invitation_code_hash},
        database::{CreateMemberError, DatabaseError, MemberRepository, NewMember, NewOrganization, OrganizationRegistrationError, OrganizationRegistrationRepository, OrganizationRepository, Role},
    },
};

/// Converts an organization name into a stable, URL-safe slug.
pub(crate) fn organization_slug_from_name(name: &str) -> String {
    let mut slug = String::new();
    for character in name.nfkd().flat_map(char::to_lowercase) {
        if is_combining_mark(character) {
            continue;
        }

        let transliteration = match character {
            'æ' => Some("ae"),
            'ø' => Some("o"),
            'ß' => Some("ss"),
            'ł' => Some("l"),
            'đ' | 'ð' => Some("d"),
            'þ' => Some("th"),
            _ => None,
        };
        if let Some(transliteration) = transliteration {
            slug.push_str(transliteration);
        } else if character.is_ascii_alphanumeric() {
            slug.push(character);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }

    slug.trim_matches('-').to_owned()
}

/// Creates one alternate slug after a generated slug conflicts.
pub(crate) fn organization_slug_fallback(slug: &str) -> String {
    let readable_part = slug.chars().take(50).collect::<String>().trim_end_matches('-').to_owned();
    let unique_part = Uuid::new_v4().simple().to_string().chars().take(12).collect::<String>();
    format!("{readable_part}-{unique_part}")
}

pub struct RegistrationService {
    organization_registration: Arc<dyn OrganizationRegistrationRepository>,
    organizations: Arc<dyn OrganizationRepository>,
    members: Arc<dyn MemberRepository>,
    invitations: Arc<dyn InvitationRepository>,
    authenticator: Arc<Authenticator>,
    passwords: Arc<PasswordService>,
}

#[derive(Debug, thiserror::Error)]
pub enum RegistrationError {
    #[error("password hashing failed: {0}")]
    PasswordHash(String),
    #[error("organization registration failed")]
    Organization(#[from] OrganizationRegistrationError),
    #[error("database operation failed")]
    Database(#[from] DatabaseError),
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
    pub(crate) fn new(organization_registration: Arc<dyn OrganizationRegistrationRepository>, organizations: Arc<dyn OrganizationRepository>, members: Arc<dyn MemberRepository>, invitations: Arc<dyn InvitationRepository>, authenticator: Arc<Authenticator>, passwords: Arc<PasswordService>) -> Self {
        Self { organization_registration, organizations, members, invitations, authenticator, passwords }
    }

    pub async fn register_organization(&self, organization: NewOrganization, email: String, password: String) -> Result<Session, RegistrationError> {
        let password_hash = self.passwords.hash_password(password).await.map_err(|error| RegistrationError::PasswordHash(error.to_string()))?;
        let owner = NewMember { email, password_hash, role: Role::Owner };
        let (_, owner_id) = match self.organization_registration.register_organization_with_owner_and_profile(organization.clone(), owner.clone()).await {
            Ok(ids) => ids,
            Err(OrganizationRegistrationError::OrganizationSlugAlreadyExists) => {
                let mut fallback = organization;
                fallback.slug = organization_slug_fallback(&fallback.slug);
                self.organization_registration.register_organization_with_owner_and_profile(fallback, owner).await?
            }
            Err(error) => return Err(error.into()),
        };
        self.login_created_member(owner_id).await
    }

    pub async fn join_organization(&self, email: &str, code: &str, password: String) -> Result<Session, RegistrationError> {
        if code.len() != 32 || !code.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(RegistrationError::InvalidInvitation);
        }
        let email = normalize_email(email);
        if !crate::api::validation::is_valid_email(&email) {
            return Err(RegistrationError::InvalidInvitation);
        }
        let Some(invitation) = self.invitations.find_invitation_by_code(code).await? else {
            return Err(RegistrationError::InvalidInvitation);
        };
        if invitation.organization_id <= 0 || invitation.inviter_id <= 0 || invitation.role == Role::Owner || invitation.code_hash != invitation_code_hash(code) || normalize_email(&invitation.email) != email {
            return Err(RegistrationError::InvalidInvitation);
        }
        if self.organizations.find_organization_by_organization_id(invitation.organization_id).await?.is_none() {
            return Err(RegistrationError::InvalidInvitation);
        }

        let password_hash = self.passwords.hash_password(password).await.map_err(|error| RegistrationError::PasswordHash(error.to_string()))?;
        let invitation = self.invitations.consume_invitation(code, &email).await?.ok_or(RegistrationError::InvalidInvitation)?;
        if invitation.organization_id <= 0 || invitation.inviter_id <= 0 || invitation.role == Role::Owner || invitation.code_hash != invitation_code_hash(code) || normalize_email(&invitation.email) != email {
            return Err(RegistrationError::InvalidInvitation);
        }

        let member = NewMember { email: email.clone(), password_hash, role: invitation.role };
        let member_id = match self.members.create_invited_member(invitation.organization_id, member).await {
            Ok(member_id) => member_id,
            Err(CreateMemberError::MemberAlreadyExists) => {
                self.restore_invitation(&invitation, code).await;
                return Err(RegistrationError::EmailAlreadyExists);
            }
            Err(CreateMemberError::InvalidRole) => {
                self.restore_invitation(&invitation, code).await;
                return Err(RegistrationError::InvalidInvitation);
            }
            Err(error @ CreateMemberError::Database(_)) => {
                self.restore_invitation(&invitation, code).await;
                return Err(RegistrationError::Member(error));
            }
        };
        self.login_created_member(member_id).await
    }

    async fn restore_invitation(&self, invitation: &CachedInvitation, code: &str) {
        if invitation.expires_at <= chrono::Utc::now() {
            return;
        }
        match self.invitations.create_invitation(invitation, code).await {
            Ok(true) => {}
            Ok(false) => tracing::warn!(invitation_id = %invitation.id, "invitation could not be restored after member joining failed"),
            Err(error) => tracing::error!(?error, invitation_id = %invitation.id, "failed to restore invitation after member joining failed"),
        }
    }

    async fn login_created_member(&self, member_id: i64) -> Result<Session, RegistrationError> {
        match self.authenticator.login_member(member_id).await {
            Ok(session) => Ok(session),
            Err(AuthenticationError::Session(_)) => Err(RegistrationError::AccountCreatedWithoutSession),
            Err(error) => Err(RegistrationError::Authentication(error)),
        }
    }
}

fn normalize_email(email: &str) -> String {
    email.trim().to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        auth::session::SessionManager,
        storage::{
            cache::{CachedInvitation, InvitationRepository, SessionRepository},
            database::{CreateMemberError, DatabaseError, Member, MemberCredentials, MemberManagementOutcome, MemberWithOrganization, Organization},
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
    impl SessionRepository for FakeCache {
        async fn get_session(&self, key: &str) -> Result<Option<Vec<u8>>, CacheError> {
            self.check_available()?;
            Ok(self.values.lock().unwrap().get(key).cloned())
        }

        async fn store_session(&self, key: &str, value: &[u8], _ttl: StdDuration) -> Result<(), CacheError> {
            self.check_available()?;
            self.values.lock().unwrap().insert(key.to_owned(), value.to_vec());
            Ok(())
        }

        async fn delete_session(&self, key: &str) -> Result<(), CacheError> {
            self.check_available()?;
            self.values.lock().unwrap().remove(key);
            Ok(())
        }
    }

    #[async_trait]
    impl InvitationRepository for FakeCache {
        async fn create_invitation(&self, invitation: &CachedInvitation, code: &str) -> Result<bool, CacheError> {
            self.check_available()?;
            if invitation.code_hash != invitation_code_hash(code) {
                return Ok(false);
            }
            self.invitations.lock().unwrap().push(invitation.clone());
            Ok(true)
        }

        async fn find_invitation_by_code(&self, code: &str) -> Result<Option<CachedInvitation>, CacheError> {
            self.check_available()?;
            let code_hash = invitation_code_hash(code);
            Ok(self.invitations.lock().unwrap().iter().find(|invitation| invitation.code_hash == code_hash && invitation.expires_at > Utc::now()).cloned())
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

        async fn consume_invitation(&self, code: &str, email: &str) -> Result<Option<CachedInvitation>, CacheError> {
            self.check_available()?;
            let code_hash = invitation_code_hash(code);
            let email = normalize_email(email);
            let mut invitations = self.invitations.lock().unwrap();
            let Some(index) = invitations.iter().position(|invitation| invitation.code_hash == code_hash && normalize_email(&invitation.email) == email && invitation.expires_at > Utc::now()) else {
                return Ok(None);
            };
            Ok(Some(invitations.remove(index)))
        }
    }

    #[derive(Default)]
    struct FakeRepository {
        members: Mutex<Vec<Member>>,
        next_member_id: AtomicI64,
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
            let id = self.next_member_id.fetch_add(1, Ordering::SeqCst) + 1;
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

        async fn update_member_role(&self, _organization_id: i64, _actor_id: i64, _target_member_id: i64, _role: Role) -> Result<MemberManagementOutcome, DatabaseError> {
            Ok(MemberManagementOutcome::NotFound)
        }

        async fn remove_member(&self, _organization_id: i64, _actor_id: i64, _target_member_id: i64) -> Result<MemberManagementOutcome, DatabaseError> {
            Ok(MemberManagementOutcome::NotFound)
        }
    }

    #[derive(Default)]
    struct FakeOrganizations {
        slug_conflicts_remaining: AtomicI64,
        attempted_slugs: Mutex<Vec<String>>,
    }

    #[async_trait]
    impl OrganizationRepository for FakeOrganizations {
        async fn find_organization_by_organization_id(&self, organization_id: i64) -> Result<Option<Organization>, DatabaseError> {
            Ok(Some(Organization { id: organization_id, name: "Example Organization".to_owned(), slug: "example-organization".to_owned(), created_at: Utc::now() }))
        }

        async fn find_organization_by_slug(&self, _slug: &str) -> Result<Option<Organization>, DatabaseError> {
            Ok(None)
        }
    }

    #[async_trait]
    impl OrganizationRegistrationRepository for FakeOrganizations {
        async fn register_organization_with_owner_and_profile(&self, organization: NewOrganization, _owner: NewMember) -> Result<(i64, i64), OrganizationRegistrationError> {
            self.attempted_slugs.lock().unwrap().push(organization.slug);
            if self.slug_conflicts_remaining.try_update(Ordering::SeqCst, Ordering::SeqCst, |remaining| (remaining > 0).then_some(remaining - 1)).is_ok() {
                return Err(OrganizationRegistrationError::OrganizationSlugAlreadyExists);
            }
            Ok((1, 1))
        }
    }

    fn setup() -> (RegistrationService, Arc<FakeCache>, Arc<FakeRepository>, Arc<FakeOrganizations>) {
        let cache = Arc::new(FakeCache::default());
        let members = Arc::new(FakeRepository::default());
        let session_repository: Arc<dyn SessionRepository> = cache.clone();
        let invitation_repository: Arc<dyn InvitationRepository> = cache.clone();
        let members_trait: Arc<dyn MemberRepository> = members.clone();
        let passwords = Arc::new(PasswordService::new(1));
        let sessions = Arc::new(SessionManager::new(session_repository));
        let authenticator = Arc::new(Authenticator::new(members_trait.clone(), sessions, passwords.clone()));
        let organizations = Arc::new(FakeOrganizations::default());
        let registration_repository: Arc<dyn OrganizationRegistrationRepository> = organizations.clone();
        let organization_repository: Arc<dyn OrganizationRepository> = organizations.clone();
        (RegistrationService::new(registration_repository, organization_repository, members_trait, invitation_repository, authenticator, passwords), cache, members, organizations)
    }

    fn invitation(code: &str) -> CachedInvitation {
        let created_at = Utc::now();
        CachedInvitation { id: "invite-id".to_owned(), organization_id: 7, email: "joiner@example.com".to_owned(), role: Role::Recruiter, inviter_id: 12, code_hash: invitation_code_hash(code), code: code.to_owned(), expires_at: created_at + Duration::minutes(15), created_at }
    }

    #[test]
    fn slug_fallback_stays_within_the_url_length_limit() {
        let fallback = organization_slug_fallback(&"a".repeat(63));

        assert_eq!(fallback.len(), 63);
        assert_eq!(fallback.rsplit('-').next().unwrap().len(), 12);
    }

    #[tokio::test]
    async fn revoked_invitation_cannot_be_joined_and_successful_join_is_single_use() {
        let (service, cache, members, _) = setup();
        let revoked_code = "a".repeat(32);
        cache.create_invitation(&invitation(&revoked_code), &revoked_code).await.unwrap();
        cache.revoke_invitation(7, "invite-id").await.unwrap();
        assert!(matches!(service.join_organization("joiner@example.com", &revoked_code, "long-enough-password".to_owned()).await, Err(RegistrationError::InvalidInvitation)));

        let code = "b".repeat(32);
        cache.create_invitation(&invitation(&code), &code).await.unwrap();
        assert!(matches!(service.join_organization("someone-else@example.com", &code, "long-enough-password".to_owned()).await, Err(RegistrationError::InvalidInvitation)));
        assert!(cache.find_invitation_by_code(&code).await.unwrap().is_some());
        service.join_organization(" JOINER@example.com ", &code, "long-enough-password".to_owned()).await.unwrap();
        assert_eq!(members.members.lock().unwrap().len(), 1);
        assert!(matches!(service.join_organization("joiner@example.com", &code, "another-long-password".to_owned()).await, Err(RegistrationError::InvalidInvitation)));
    }

    #[tokio::test]
    async fn invitation_is_restored_when_member_creation_fails_while_it_is_still_valid() {
        let (service, cache, members, _) = setup();
        let now = Utc::now();
        members.members.lock().unwrap().push(Member { id: 2, organization_id: 7, email: "joiner@example.com".to_owned(), role: Role::Member, created_at: now, updated_at: now });
        let code = "e".repeat(32);
        let original = invitation(&code);
        cache.create_invitation(&original, &code).await.unwrap();

        assert!(matches!(service.join_organization("joiner@example.com", &code, "long-enough-password".to_owned()).await, Err(RegistrationError::EmailAlreadyExists)));

        let restored = cache.find_invitation_by_code(&code).await.unwrap().unwrap();
        assert_eq!(restored.expires_at, original.expires_at);
        assert!(restored.expires_at > Utc::now());
    }

    #[tokio::test]
    async fn concurrent_joins_cannot_consume_the_same_invitation_twice() {
        let (service, cache, members, _) = setup();
        let code = "d".repeat(32);
        cache.create_invitation(&invitation(&code), &code).await.unwrap();
        let service = Arc::new(service);
        let (first, second) = tokio::join!(service.join_organization("joiner@example.com", &code, "first-long-password".to_owned()), service.join_organization("joiner@example.com", &code, "second-long-password".to_owned()),);

        assert_eq!(usize::from(first.is_ok()) + usize::from(second.is_ok()), 1);
        assert_eq!(members.members.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn joining_fails_closed_when_the_cache_is_unavailable() {
        let (service, cache, members, _) = setup();
        cache.unavailable.store(true, Ordering::SeqCst);
        assert!(matches!(service.join_organization("joiner@example.com", &"c".repeat(32), "long-enough-password".to_owned()).await, Err(RegistrationError::Cache(CacheError::Unavailable))));
        assert!(members.members.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn generated_organization_slug_uses_fallback_after_conflict() {
        let (service, _, _, organizations) = setup();
        organizations.slug_conflicts_remaining.store(1, Ordering::SeqCst);

        service.register_organization(NewOrganization { name: "Example Organization".to_owned(), slug: "example-organization".to_owned() }, "owner@example.com".to_owned(), "long-enough-password".to_owned()).await.unwrap();

        let attempted_slugs = organizations.attempted_slugs.lock().unwrap();
        assert_eq!(attempted_slugs.len(), 2);
        assert_eq!(attempted_slugs[0], "example-organization");
        assert!(attempted_slugs[1].starts_with("example-organization-"));
        let unique_part = attempted_slugs[1].rsplit('-').next().unwrap();
        assert_eq!(unique_part.len(), 12);
        assert!(unique_part.bytes().all(|byte| byte.is_ascii_hexdigit()));
    }

    #[tokio::test]
    async fn a_second_slug_conflict_stops_after_one_fallback() {
        let (service, _, _, organizations) = setup();
        organizations.slug_conflicts_remaining.store(2, Ordering::SeqCst);

        let result = service.register_organization(NewOrganization { name: "Example Organization".to_owned(), slug: "example-organization".to_owned() }, "owner@example.com".to_owned(), "long-enough-password".to_owned()).await;

        assert!(matches!(result, Err(RegistrationError::Organization(OrganizationRegistrationError::OrganizationSlugAlreadyExists))));
        assert_eq!(organizations.attempted_slugs.lock().unwrap().len(), 2);
    }
}
