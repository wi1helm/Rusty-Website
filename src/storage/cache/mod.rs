use async_trait::async_trait;
use std::time::Duration;
pub(crate) mod redis;

#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    #[error("redis error")]
    Redis(#[from] ::redis::RedisError),
    #[error("cache unavailable")]
    Unavailable,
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

    /// Atomically stores an invitation and indexes its code for the organization.
    async fn create_pending_invitation(&self, organization_id: i64, code: &str, value: &[u8], ttl: Duration) -> Result<bool, CacheError> {
        let _ = (organization_id, code, value, ttl);
        Err(CacheError::Unavailable)
    }

    /// Lists unexpired invitation codes for an organization and removes stale index entries.
    async fn pending_invitation_codes(&self, organization_id: i64) -> Result<Vec<String>, CacheError> {
        let _ = organization_id;
        Err(CacheError::Unavailable)
    }

    /// Retrieves the payload associated with an invitation code.
    async fn get_pending_invitation(&self, code: &str) -> Result<Option<Vec<u8>>, CacheError> {
        self.get(&invitation_cache_key(code)).await
    }

    /// Removes an invitation and its organization index entry atomically.
    async fn remove_pending_invitation(&self, organization_id: i64, code: &str) -> Result<(), CacheError> {
        let _ = (organization_id, code);
        Err(CacheError::Unavailable)
    }
}

pub(crate) fn invitation_cache_key(code: &str) -> String {
    format!("organization-invitation:v1:{code}")
}
