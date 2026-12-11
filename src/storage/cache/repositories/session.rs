use async_trait::async_trait;
use std::time::Duration;

use crate::storage::cache::CacheError;

#[async_trait]
pub trait SessionRepository: Send + Sync {
    async fn get_session(&self, key: &str) -> Result<Option<Vec<u8>>, CacheError>;

    async fn store_session(&self, key: &str, value: &[u8], ttl: Duration) -> Result<(), CacheError>;

    async fn delete_session(&self, key: &str) -> Result<(), CacheError>;
}
