use super::{ObjectStorageError, ProfileImageRepository};
use crate::config::{DEFAULT_BANNER_KEY, DEFAULT_LOGO_KEY};
use async_trait::async_trait;
use aws_sdk_s3::error::ProvideErrorMetadata;
use aws_sdk_s3::{
    Client,
    config::{Credentials, Region},
    primitives::ByteStream,
};

/// S3-compatible object storage implementation.
///
/// This works with MinIO locally and can also work with
/// Amazon S3, Cloudflare R2, or other S3-compatible providers.
pub struct S3ObjectStorage {
    /// AWS S3 SDK client used to communicate with the storage server.
    client: Client,

    /// Name of the bucket where our objects are stored.
    bucket: String,
}

impl S3ObjectStorage {
    /// Creates a new S3 object storage instance.
    ///
    /// The endpoint can point to MinIO locally or an external
    /// S3-compatible provider in production.
    pub async fn new(endpoint: &str, bucket: String, access_key: &str, secret_key: &str) -> Result<Self, ObjectStorageError> {
        //TODO SECURITY:
        // Use a dedicated least-privilege object-storage identity for the
        // application instead of MinIO root/admin credentials.
        // The application should only have the permissions it actually
        // needs for the application bucket.
        // Administrative operations such as creating buckets, users,
        // or changing policies should eventually be handled by a
        // dedicated infrastructure/deployment identity.

        // Create credentials for authenticating with the S3 server.
        //
        // For local development these will be the MinIO credentials.
        // In production these would be your actual storage credentials.
        let credentials = Credentials::new(access_key, secret_key, None, None, "app");

        // Configure the S3 client.
        let config = aws_sdk_s3::Config::builder()
            // Where the S3-compatible server is located.
            //
            // Locally:
            // http://minio:9000
            //
            // With Amazon S3 this would be an AWS S3 endpoint.
            .endpoint_url(endpoint)
            // Tell the SDK which credentials to use.
            .credentials_provider(credentials)
            // S3 requires a region.
            //
            // MinIO doesn't really care about the region, so this
            // is mainly here to satisfy the S3 client's configuration.
            .region(Region::new("eu-north-1"))
            // Use path-style URLs.
            //
            // This is important for MinIO because it allows requests
            // to look like:
            //
            // http://minio:9000/my-bucket/my-file.webp
            //
            // instead of:
            //
            // http://my-bucket.minio:9000/my-file.webp
            .force_path_style(true)
            .build();

        // Create the S3 client from our configuration.
        let client = Client::from_conf(config);

        // Create our storage object.
        let storage = Self { client, bucket };

        // Make sure the bucket exists.
        storage.ensure_bucket().await?;

        // Make sure the default profile images exist. These assets are embedded at compile time.
        storage.ensure_default_objects().await?;

        Ok(storage)
    }

    /// Makes sure the configured bucket exists.
    async fn ensure_bucket(&self) -> Result<(), ObjectStorageError> {
        match self.client.head_bucket().bucket(&self.bucket).send().await {
            Ok(_) => {
                // The bucket already exists.
                Ok(())
            }

            Err(_) => {
                // The bucket does not appear to exist, so create it.
                //
                // TODO:
                // Eventually distinguish "bucket does not exist" from
                // authentication/network/permission errors.
                self.client.create_bucket().bucket(&self.bucket).send().await.map_err(|error| ObjectStorageError::Storage(error.to_string()))?;

                Ok(())
            }
        }
    }

    /// Makes sure the application's default images exist.
    async fn ensure_default_objects(&self) -> Result<(), ObjectStorageError> {
        self.ensure_default_object(DEFAULT_LOGO_KEY, include_bytes!("../../../frontend/static/defaults/default_logo.webp"), "image/webp").await?;

        self.ensure_default_object(DEFAULT_BANNER_KEY, include_bytes!("../../../frontend/static/defaults/default_banner.webp"), "image/webp").await?;

        Ok(())
    }

    /// Makes sure a specific default object exists.
    async fn ensure_default_object(&self, key: &str, data: &[u8], content_type: &str) -> Result<(), ObjectStorageError> {
        match self.client.head_object().bucket(&self.bucket).key(key).send().await {
            Ok(_) => {
                // Already exists.
                Ok(())
            }

            Err(_) => {
                // Doesn't exist, so create it.
                self.client.put_object().bucket(&self.bucket).key(key).content_type(content_type).body(ByteStream::from(data.to_vec())).send().await.map_err(|error| ObjectStorageError::Storage(error.to_string()))?;

                Ok(())
            }
        }
    }
}

#[async_trait]
impl ProfileImageRepository for S3ObjectStorage {
    /// Upload an object to the configured bucket.
    async fn store_profile_image(&self, key: &str, data: Vec<u8>, content_type: &str) -> Result<(), ObjectStorageError> {
        self.client.put_object().bucket(&self.bucket).key(key).content_type(content_type).body(ByteStream::from(data)).send().await.map_err(|error| ObjectStorageError::Storage(error.to_string()))?;

        Ok(())
    }

    /// Download an object from the configured bucket.
    async fn get_profile_image(&self, key: &str) -> Result<Vec<u8>, ObjectStorageError> {
        let result = self.client.get_object().bucket(&self.bucket).key(key).send().await.map_err(|error| {
            // Distinguish a missing object from other storage failures.
            if error.as_service_error().and_then(|service_error| service_error.code()) == Some("NoSuchKey") { ObjectStorageError::NotFound } else { ObjectStorageError::Storage(error.to_string()) }
        })?;

        let data = result.body.collect().await.map_err(|error| ObjectStorageError::Storage(error.to_string()))?;

        Ok(data.into_bytes().to_vec())
    }

    /// Delete an object from the configured bucket.
    async fn delete_profile_image(&self, key: &str) -> Result<(), ObjectStorageError> {
        self.client.delete_object().bucket(&self.bucket).key(key).send().await.map_err(|error| ObjectStorageError::Storage(error.to_string()))?;

        Ok(())
    }

    /// Generate a same-origin URL served by the application image proxy.
    fn profile_image_url(&self, key: &str) -> String {
        format!("/images/{key}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_urls_use_the_application_origin() {
        let client_config = aws_sdk_s3::Config::builder().credentials_provider(Credentials::new("access", "secret", None, None, "test")).region(Region::new("eu-north-1")).build();
        let storage = S3ObjectStorage { client: Client::from_conf(client_config), bucket: "rusty-dev".to_owned() };

        assert_eq!(storage.profile_image_url("defaults/default_logo.webp"), "/images/defaults/default_logo.webp");
    }

    #[test]
    fn embedded_default_images_decode_as_webp() {
        for (name, data) in [("logo", include_bytes!("../../../frontend/static/defaults/default_logo.webp").as_slice()), ("banner", include_bytes!("../../../frontend/static/defaults/default_banner.webp").as_slice())] {
            let image = image::load_from_memory_with_format(data, image::ImageFormat::WebP).unwrap_or_else(|error| panic!("embedded default {name} is not valid WebP: {error}"));

            assert!(image.width() > 0, "embedded default {name} must have a non-zero width");
            assert!(image.height() > 0, "embedded default {name} must have a non-zero height");
        }
    }
}
