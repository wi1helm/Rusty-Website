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
}
