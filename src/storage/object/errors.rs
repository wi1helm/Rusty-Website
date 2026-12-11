#[derive(Debug, thiserror::Error)]
pub enum ObjectStorageError {
    #[error("Object not found")]
    NotFound,
    #[error("Storage error: {0}")]
    Storage(String),
}
