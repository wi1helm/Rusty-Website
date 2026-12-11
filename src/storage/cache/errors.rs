#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    #[error("redis error")]
    Redis(#[from] ::redis::RedisError),
    #[error("cache unavailable")]
    Unavailable,
    #[error("failed to serialize cached invitation")]
    Serialization(#[from] serde_json::Error),
}
