use std::sync::Arc;

use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

use crate::storage::database::{DatabaseError, GraphRepository, Organization, OrganizationRepository, ProfileRepository};
use crate::storage::object::ProfileImageRepository;

pub struct ProfileService {
    organizations: Arc<dyn OrganizationRepository>,
    profiles: Arc<dyn ProfileRepository>,
    graph: Arc<dyn GraphRepository>,
    profile_images: Arc<dyn ProfileImageRepository>,
}

impl ProfileService {
    pub fn new(organizations: Arc<dyn OrganizationRepository>, profiles: Arc<dyn ProfileRepository>, graph: Arc<dyn GraphRepository>, profile_images: Arc<dyn ProfileImageRepository>) -> Self {
        Self { organizations, profiles, graph, profile_images }
    }

    pub async fn load_by_slug(&self, slug: &str) -> Result<Option<ProfileView>, DatabaseError> {
        let Some(organization) = self.organizations.find_organization_by_slug(slug).await? else {
            return Ok(None);
        };

        self.load_profile(organization).await
    }

    pub async fn load_by_organization_id(&self, organization_id: i64) -> Result<Option<ProfileView>, DatabaseError> {
        let Some(organization) = self.organizations.find_organization_by_organization_id(organization_id).await? else {
            return Ok(None);
        };

        self.load_profile(organization).await
    }

    async fn load_profile(&self, organization: Organization) -> Result<Option<ProfileView>, DatabaseError> {
        let Some(profile) = self.profiles.find_profile_by_organization_id(organization.id).await? else {
            tracing::error!(organization_id = organization.id, "organization exists without a profile");
            return Ok(None);
        };

        let positions = self.graph.find_positions_by_organization_id(profile.organization_id).await?;
        let connections = self.graph.find_position_connections_by_organization_id(profile.organization_id).await?;

        let links = profile.links.into_iter().map(|link| LinkView { label: link.label, url: link.url }).collect();
        let logo = ImageView { url: self.profile_images.profile_image_url(&profile.logo.storage_key), alt: format!("{} logo", profile.display_name) };
        let banner = ImageView { url: self.profile_images.profile_image_url(&profile.banner.storage_key), alt: format!("{} banner", profile.display_name) };
        let positions = positions.into_iter().map(|position| PositionView { id: position.id, title: position.title, description: position.description, current_status_id: position.current_status_id, statuses: position.statuses.into_iter().map(|status| StatusView { id: status.id, status: status.status.as_str().to_string(), information: status.information }).collect() }).collect();

        Ok(Some(ProfileView {
            organization: OrganizationView { name: organization.name, slug: organization.slug },
            display_name: profile.display_name,
            about: profile.about,
            links,
            logo,
            banner,
            graph: GraphView { positions, connections: connections.into_iter().map(|connection| ConnectionView { from: connection.from, to: connection.to }).collect() },
        }))
    }
}

pub struct OrganizationView {
    pub name: String,
    pub slug: String,
}

pub struct ProfileView {
    pub organization: OrganizationView,
    pub display_name: String,
    pub about: String,
    pub links: Vec<LinkView>,
    pub logo: ImageView,
    pub banner: ImageView,
    pub graph: GraphView,
}

pub struct LinkView {
    pub label: String,
    pub url: String,
}

pub struct ImageView {
    pub url: String,
    pub alt: String,
}

#[derive(Debug, Serialize)]
pub struct GraphView {
    pub positions: Vec<PositionView>,
    pub connections: Vec<ConnectionView>,
}

#[derive(Debug, Serialize)]
pub struct ConnectionView {
    pub from: Uuid,
    pub to: Uuid,
}

#[derive(Debug, Serialize)]
pub struct PositionView {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    pub current_status_id: Uuid,
    pub statuses: Vec<StatusView>,
}

#[derive(Debug, Serialize)]
pub struct StatusView {
    pub id: Uuid,
    pub status: String,
    pub information: Value,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{
        database::{
            DatabaseError, GraphRepository, Image, NewImage, NewLink, NewPosition, NewPositionConnection, Profile, UpdateProfile,
            repositories::graph::{Position, PositionConnection},
        },
        object::{ObjectStorageError, ProfileImageRepository},
    };
    use async_trait::async_trait;

    struct FailingOrganizations;

    #[async_trait]
    impl OrganizationRepository for FailingOrganizations {
        async fn find_organization_by_organization_id(&self, _organization_id: i64) -> Result<Option<Organization>, DatabaseError> {
            Err(DatabaseError::Other("database unavailable".to_owned()))
        }

        async fn find_organization_by_slug(&self, _slug: &str) -> Result<Option<Organization>, DatabaseError> {
            Err(DatabaseError::Other("database unavailable".to_owned()))
        }
    }

    struct EmptyProfiles;

    #[async_trait]
    impl ProfileRepository for EmptyProfiles {
        async fn find_profile_by_organization_id(&self, _organization_id: i64) -> Result<Option<Profile>, DatabaseError> {
            Ok(None)
        }

        async fn update_profile_with_links(&self, _organization_id: i64, _member_id: i64, _profile: UpdateProfile, _links: Vec<NewLink>) -> Result<bool, DatabaseError> {
            Ok(false)
        }

        async fn update_profile_and_graph_atomically(&self, _organization_id: i64, _member_id: i64, _profile: UpdateProfile, _links: Vec<NewLink>, _positions: Vec<NewPosition>, _connections: Vec<NewPositionConnection>) -> Result<bool, DatabaseError> {
            Ok(false)
        }

        async fn update_profile_image(&self, _image: NewImage) -> Result<Option<Image>, DatabaseError> {
            Ok(None)
        }
    }

    struct EmptyGraph;

    #[async_trait]
    impl GraphRepository for EmptyGraph {
        async fn find_positions_by_organization_id(&self, _organization_id: i64) -> Result<Vec<Position>, DatabaseError> {
            Ok(Vec::new())
        }

        async fn find_position_connections_by_organization_id(&self, _organization_id: i64) -> Result<Vec<PositionConnection>, DatabaseError> {
            Ok(Vec::new())
        }

        async fn replace_graph_by_organization_id(&self, _organization_id: i64, _positions: Vec<crate::storage::database::NewPosition>, _connections: Vec<crate::storage::database::NewPositionConnection>) -> Result<(), DatabaseError> {
            Ok(())
        }
    }

    struct EmptyImages;

    #[async_trait]
    impl ProfileImageRepository for EmptyImages {
        async fn store_profile_image(&self, _key: &str, _data: Vec<u8>, _content_type: &str) -> Result<(), ObjectStorageError> {
            Ok(())
        }

        async fn get_profile_image(&self, _key: &str) -> Result<Vec<u8>, ObjectStorageError> {
            Ok(Vec::new())
        }

        async fn delete_profile_image(&self, _key: &str) -> Result<(), ObjectStorageError> {
            Ok(())
        }

        fn profile_image_url(&self, key: &str) -> String {
            key.to_owned()
        }
    }

    #[tokio::test]
    async fn load_by_slug_propagates_repository_errors() {
        let service = ProfileService::new(Arc::new(FailingOrganizations), Arc::new(EmptyProfiles), Arc::new(EmptyGraph), Arc::new(EmptyImages));

        assert!(matches!(service.load_by_slug("example").await, Err(DatabaseError::Other(_))));
    }
}
