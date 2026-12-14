use async_trait::async_trait;
use chrono::{DateTime, Utc};

use super::graph::{NewPosition, NewPositionConnection};
use crate::storage::database::repositories::DatabaseError;

#[async_trait]
pub trait ProfileRepository: Send + Sync {
    /// Finds the profile associated with the specified organization.
    async fn find_profile_by_organization_id(&self, organization_id: i64) -> Result<Option<Profile>, DatabaseError>;

    /// Atomically updates an organization's profile fields and links.
    ///
    /// Returns `false` when the profile does not exist.
    async fn update_profile_with_links(&self, organization_id: i64, member_id: i64, profile: UpdateProfile, links: Vec<NewLink>) -> Result<bool, DatabaseError>;

    /// Atomically updates profile fields, links, positions, statuses, and connections.
    ///
    /// Returns `false` when the organization profile does not exist.
    async fn update_profile_and_graph_atomically(&self, organization_id: i64, member_id: i64, profile: UpdateProfile, links: Vec<NewLink>, positions: Vec<NewPosition>, connections: Vec<NewPositionConnection>) -> Result<bool, DatabaseError>;

    /// Updates the profile image and returns `None` when the organization profile does not exist.
    async fn update_profile_image(&self, image: NewImage) -> Result<Option<Image>, DatabaseError>;
}

/// Represents the information used to create an organization profile.
#[derive(Debug, Clone)]
pub struct NewProfile {
    /// The display name of the profile, if provided.
    pub display_name: String,
}

#[derive(Debug, Clone)]
pub struct UpdateProfile {
    pub display_name: String,
    pub about: String,
}

/// Defines the supported image types used by an organization profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageType {
    /// Represents the organization's logo image.
    Logo,
    /// Represents the organization's banner image.
    Banner,
}
/// Defines validation and output constraints for a profile image type.
pub struct ImageRules {
    /// The minimum permitted image width in pixels.
    pub min_width: u32,
    /// The minimum permitted image height in pixels.
    pub min_height: u32,
    /// The maximum permitted image width in pixels.
    pub max_width: u32,
    /// The maximum permitted image height in pixels.
    pub max_height: u32,
    /// The maximum permitted total number of pixels in the image.
    pub max_pixels: u64,
    /// The minimum permitted aspect ratio, calculated as width divided by height.
    pub min_aspect_ratio: f64,
    /// The maximum permitted aspect ratio, calculated as width divided by height.
    pub max_aspect_ratio: f64,
    /// The maximum width of the processed output image in pixels.
    pub output_max_width: u32,
    /// The maximum height of the processed output image in pixels.
    pub output_max_height: u32,
}

impl ImageType {
    /// Returns the lowercase string representation of the image type.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Logo => "logo",
            Self::Banner => "banner",
        }
    }

    /// Converts a string into a profile image type.
    ///
    /// Returns `Some(image_type)` if the string matches a supported image type,
    /// or `None` if the value is invalid.
    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "logo" => Some(Self::Logo),
            "banner" => Some(Self::Banner),
            _ => None,
        }
    }
    pub fn rules(&self) -> ImageRules {
        match self {
            Self::Logo => ImageRules { min_width: 200, min_height: 200, max_width: 5000, max_height: 5000, max_pixels: 25_000_000, min_aspect_ratio: 0.75, max_aspect_ratio: 1.33, output_max_width: 1024, output_max_height: 1024 },
            Self::Banner => ImageRules { min_width: 800, min_height: 200, max_width: 5000, max_height: 2500, max_pixels: 25_000_000, min_aspect_ratio: 2.0, max_aspect_ratio: 5.0, output_max_width: 2048, output_max_height: 1024 },
        }
    }
}

/// Represents the information required to create or update a profile image.
#[derive(Debug, Clone)]
pub struct NewImage {
    /// The identifier of the organization the image belongs to.
    pub organization_id: i64,
    /// The type of profile image being stored.
    pub image_type: ImageType,
    /// The storage key used to locate the image in object storage.
    pub storage_key: String,
    /// The MIME content type of the image, such as `image/png`.
    pub content_type: String,
    /// The width of the image in pixels.
    pub width: i32,
    /// The height of the image in pixels.
    pub height: i32,
    /// The size of the image file in bytes.
    pub file_size: i64,
}

/// Represents a profile image retrieved from the database.
#[derive(Debug, Clone)]
pub struct Image {
    /// The unique identifier of the image.
    pub id: i64,
    /// The identifier of the organization the image belongs to.
    pub organization_id: i64,
    /// The type of profile image.
    pub image_type: ImageType,
    /// The storage key used to locate the image in object storage.
    pub storage_key: String,
    /// The MIME content type of the image, such as `image/png`.
    pub content_type: String,
    /// The width of the image in pixels.
    pub width: i32,
    /// The height of the image in pixels.
    pub height: i32,
    /// The size of the image file in bytes.
    pub file_size: i64,
    /// The timestamp when the image record was created.
    pub created_at: DateTime<Utc>,
    /// The timestamp when the image record was last updated.
    pub updated_at: DateTime<Utc>,
}

/// Represents the information required to create or update a profile link.
#[derive(Debug, Clone)]
pub struct NewLink {
    /// The display label for the link.
    pub label: String,
    /// The destination URL of the link.
    pub url: String,
    /// The position used to determine the link's display order.
    pub position: i32,
}

/// Represents a profile link retrieved from the database.
#[derive(Debug, Clone)]
pub struct Link {
    /// The unique identifier of the link.
    pub id: i64,
    /// The identifier of the organization the link belongs to.
    pub organization_id: i64,
    /// The display label for the link.
    pub label: String,
    /// The destination URL of the link.
    pub url: String,
    /// The position used to determine the link's display order.
    pub position: i32,
    /// The timestamp when the link was created.
    pub created_at: DateTime<Utc>,
    /// The timestamp when the link was last updated.
    pub updated_at: DateTime<Utc>,
}

/// Represents an organization profile retrieved from the database.
#[derive(Debug, Clone)]
pub struct Profile {
    /// The unique identifier of the profile.
    pub id: i64,
    /// The identifier of the organization associated with the profile.
    pub organization_id: i64,
    /// The display name shown on the profile.
    pub display_name: String,
    /// The descriptive text displayed on the profile.
    pub about: String,
    /// The logo image associated with the profile.
    pub logo: Image,
    /// The banner image associated with the profile.
    pub banner: Image,
    /// The links associated with the profile.
    pub links: Vec<Link>,
    /// The identifier of the member who last updated the profile, if that member still exists.
    pub updated_by_member_id: Option<i64>,
    /// The timestamp when the profile was created.
    pub created_at: DateTime<Utc>,
    /// The timestamp when the profile was last updated.
    pub updated_at: DateTime<Utc>,
}
