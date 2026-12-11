use async_trait::async_trait;
use std::time::Duration;

use crate::storage::cache::CacheError;

#[async_trait]
pub trait RateLimitRepository: Send + Sync {
    /// Atomically increments a counter and attaches a fixed expiry on first use.
    ///
    /// The counter expires after `ttl` measured from its first request; later increments do
    /// not extend that expiry. This is a fixed window, not a rolling or calendar window.
    async fn increment_with_expiry(&self, key: &str, ttl: Duration) -> Result<(u64, Duration), CacheError>;
}
