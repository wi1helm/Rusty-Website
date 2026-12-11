use async_trait::async_trait;

use crate::storage::object::ObjectStorageError;

#[async_trait]
pub trait ProfileImageRepository: Send + Sync {
    async fn store_profile_image(&self, key: &str, data: Vec<u8>, content_type: &str) -> Result<(), ObjectStorageError>;

    async fn get_profile_image(&self, key: &str) -> Result<Vec<u8>, ObjectStorageError>;

    async fn delete_profile_image(&self, key: &str) -> Result<(), ObjectStorageError>;

    fn profile_image_url(&self, key: &str) -> String;
}
