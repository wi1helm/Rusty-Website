use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::storage::cache::CacheError;
use crate::storage::database::Role;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedInvitation {
    pub id: String,
    pub organization_id: i64,
    pub email: String,
    pub role: Role,
    pub inviter_id: i64,
    pub code_hash: String,
    // TODO(AUDIT-014): This plaintext join code and email are retained so managers can view
    // pending invitations; reduce their exposure or use one-time display/secure delivery.
    #[serde(default)]
    pub code: String,
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

pub fn invitation_code_hash(code: &str) -> String {
    hex::encode(Sha256::digest(code.as_bytes()))
}

#[async_trait]
pub trait InvitationRepository: Send + Sync {
    /// Stores an invitation and its lookup indexes atomically.
    async fn create_invitation(&self, invitation: &CachedInvitation, code: &str) -> Result<bool, CacheError>;

    /// Finds an invitation by its secret code without consuming it.
    async fn find_invitation_by_code(&self, code: &str) -> Result<Option<CachedInvitation>, CacheError>;

    /// Lists unexpired invitations for one organization.
    async fn list_invitations(&self, organization_id: i64) -> Result<Vec<CachedInvitation>, CacheError>;

    /// Revokes an invitation by its organization-scoped cache identifier.
    async fn revoke_invitation(&self, organization_id: i64, id: &str) -> Result<bool, CacheError>;

    /// Atomically removes an invitation and its lookup indexes after successful acceptance.
    async fn consume_invitation(&self, code: &str, email: &str) -> Result<Option<CachedInvitation>, CacheError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_invitation_record_contains_the_code_and_its_hash() {
        let code = "a".repeat(32);
        let now = Utc::now();
        let invitation = CachedInvitation { id: "invitation-id".to_owned(), organization_id: 7, email: "member@example.com".to_owned(), role: Role::Member, inviter_id: 1, code_hash: invitation_code_hash(&code), code: code.clone(), expires_at: now + chrono::Duration::minutes(15), created_at: now };

        let serialized = serde_json::to_string(&invitation).unwrap();

        assert!(serialized.contains(&code));
        assert!(serialized.contains(&invitation.code_hash));
    }
}
