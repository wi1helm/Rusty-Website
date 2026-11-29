use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::time::Duration;
pub(crate) mod redis;

use crate::storage::database::OrganizationRole;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedInvitation {
    pub id: String,
    pub organization_id: i64,
    pub email: String,
    pub role: OrganizationRole,
    pub code: String,
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    #[error("redis error")]
    Redis(#[from] ::redis::RedisError),
    #[error("cache unavailable")]
    Unavailable,
    #[error("failed to serialize cached invitation")]
    Serialization(#[from] serde_json::Error),
}

#[async_trait]
pub trait Cache: Send + Sync {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, CacheError>;

    async fn set(&self, key: &str, value: &[u8], ttl: Duration) -> Result<(), CacheError>;

    async fn delete(&self, key: &str) -> Result<(), CacheError>;

    /// Atomically increments a counter and attaches a fixed expiry on first use.
    ///
    /// The counter expires after `ttl` measured from its first request; later increments do
    /// not extend that expiry. This is a fixed window, not a rolling or calendar window.
    /// A rolling window would count requests in the preceding duration, while a calendar
    /// window would reset at a defined boundary such as midnight. TODO: Reconsider rolling
    /// semantics only if observed abuse patterns justify their added complexity.
    async fn increment_with_expiry(&self, key: &str, ttl: Duration) -> Result<(u64, Duration), CacheError>;

    /// Stores an organization invitation and its lookup indexes atomically.
    async fn create_invitation(&self, _invitation: &CachedInvitation) -> Result<bool, CacheError> {
        Err(CacheError::Unavailable)
    }

    /// Finds an invitation by its secret code without consuming it.
    async fn find_invitation_by_code(&self, _code: &str) -> Result<Option<CachedInvitation>, CacheError> {
        Err(CacheError::Unavailable)
    }

    /// Lists unexpired invitations for one organization.
    async fn list_invitations(&self, _organization_id: i64) -> Result<Vec<CachedInvitation>, CacheError> {
        Err(CacheError::Unavailable)
    }

    /// Revokes an invitation by its organization-scoped cache identifier.
    async fn revoke_invitation(&self, _organization_id: i64, _id: &str) -> Result<bool, CacheError> {
        Err(CacheError::Unavailable)
    }

    /// Atomically removes an invitation and all lookup indexes after successful acceptance.
    async fn consume_invitation(&self, _code: &str) -> Result<Option<CachedInvitation>, CacheError> {
        Err(CacheError::Unavailable)
    }
}
