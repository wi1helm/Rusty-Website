use std::sync::Arc;

use crate::storage::database::{DatabaseError, OrganizationRepository, OrganizationRole, OrganizationUpdateOutcome};

pub struct SettingsService {
    organizations: Arc<dyn OrganizationRepository>,
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("you are not allowed to manage organization settings")]
    Forbidden,
    #[error("the organization was not found")]
    NotFound,
    #[error("the organization slug is invalid or reserved")]
    InvalidInput,
    #[error("the organization slug is already in use")]
    Conflict,
    #[error("database operation failed")]
    Database(#[from] DatabaseError),
}

impl SettingsService {
    pub fn new(organizations: Arc<dyn OrganizationRepository>) -> Self {
        Self { organizations }
    }

    pub async fn update_slug(&self, organization_id: i64, actor_id: i64, actor_role: OrganizationRole, input: &str) -> Result<String, SettingsError> {
        if !actor_role.can_manage_organization() {
            return Err(SettingsError::Forbidden);
        }
        let slug = normalize_organization_slug(input)?;
        if crate::routes::is_reserved_organization_slug(&slug) {
            return Err(SettingsError::InvalidInput);
        }

        match self.organizations.update_organization_slug(organization_id, actor_id, &slug).await? {
            OrganizationUpdateOutcome::Updated => Ok(slug),
            OrganizationUpdateOutcome::NotFound => Err(SettingsError::NotFound),
            OrganizationUpdateOutcome::Forbidden => Err(SettingsError::Forbidden),
            OrganizationUpdateOutcome::Conflict => Err(SettingsError::Conflict),
        }
    }
}

fn normalize_organization_slug(value: &str) -> Result<String, SettingsError> {
    let value = value.trim().to_ascii_lowercase();
    let mut slug = String::with_capacity(value.len());
    let mut previous_separator = true;

    for character in value.chars() {
        if character.is_ascii_alphanumeric() {
            slug.push(character);
            previous_separator = false;
        } else if character == '-' || character.is_ascii_whitespace() {
            if !previous_separator && !slug.is_empty() {
                slug.push('-');
                previous_separator = true;
            }
        } else {
            return Err(SettingsError::InvalidInput);
        }
        if slug.len() > 63 {
            return Err(SettingsError::InvalidInput);
        }
    }

    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.len() < 2 {
        return Err(SettingsError::InvalidInput);
    }
    Ok(slug)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::database::{CreateOrganizationError, DatabaseOrganization, NewMember, NewOrganization};
    use async_trait::async_trait;
    use std::{collections::HashSet, sync::Mutex};

    struct FakeOrganizations {
        slug: Mutex<String>,
        occupied: Mutex<HashSet<String>>,
    }

    impl Default for FakeOrganizations {
        fn default() -> Self {
            Self { slug: Mutex::new("acme".to_owned()), occupied: Mutex::new(HashSet::from(["acme".to_owned(), "taken".to_owned()])) }
        }
    }

    #[async_trait]
    impl OrganizationRepository for FakeOrganizations {
        async fn create_organization_with_owner_and_profile(&self, _organization: NewOrganization, _owner: NewMember) -> Result<(i64, i64), CreateOrganizationError> {
            Err(CreateOrganizationError::Database(DatabaseError::Other("unused test method".to_owned())))
        }

        async fn find_organization_by_organization_id(&self, _organization_id: i64) -> Result<Option<DatabaseOrganization>, DatabaseError> {
            Ok(None)
        }

        async fn find_organization_by_slug(&self, _slug: &str) -> Result<Option<DatabaseOrganization>, DatabaseError> {
            Ok(None)
        }

        async fn update_organization_slug(&self, organization_id: i64, actor_id: i64, slug: &str) -> Result<OrganizationUpdateOutcome, DatabaseError> {
            if organization_id != 1 {
                return Ok(OrganizationUpdateOutcome::NotFound);
            }
            if actor_id != 10 {
                return Ok(OrganizationUpdateOutcome::Forbidden);
            }
            let mut current = self.slug.lock().unwrap();
            if *current == slug {
                return Ok(OrganizationUpdateOutcome::Updated);
            }
            let mut occupied = self.occupied.lock().unwrap();
            if occupied.contains(slug) {
                return Ok(OrganizationUpdateOutcome::Conflict);
            }
            occupied.insert(current.clone());
            occupied.insert(slug.to_owned());
            *current = slug.to_owned();
            Ok(OrganizationUpdateOutcome::Updated)
        }
    }

    fn service(organizations: &Arc<FakeOrganizations>) -> SettingsService {
        let repository: Arc<dyn OrganizationRepository> = organizations.clone();
        SettingsService::new(repository)
    }

    #[test]
    fn normalizes_case_whitespace_and_repeated_separators() {
        assert_eq!(normalize_organization_slug(" Acme   Recruitment ").unwrap(), "acme-recruitment");
        assert_eq!(normalize_organization_slug("ACME--TEAM").unwrap(), "acme-team");
    }

    #[test]
    fn rejects_invalid_slug_characters_and_lengths() {
        assert!(matches!(normalize_organization_slug("acme_team"), Err(SettingsError::InvalidInput)));
        assert!(matches!(normalize_organization_slug("équipe"), Err(SettingsError::InvalidInput)));
        assert!(matches!(normalize_organization_slug("a"), Err(SettingsError::InvalidInput)));
        assert!(matches!(normalize_organization_slug(&"a".repeat(64)), Err(SettingsError::InvalidInput)));
    }

    #[test]
    fn reserved_slug_names_are_checked_after_normalization() {
        let slug = normalize_organization_slug(" Members ").unwrap();
        assert!(crate::routes::is_reserved_organization_slug(&slug));
        assert!(crate::routes::is_reserved_organization_slug("settings"));
        assert!(crate::routes::is_reserved_organization_slug("join"));
    }

    #[tokio::test]
    async fn admin_can_change_slug_and_normalized_slug_is_saved() {
        let organizations = Arc::new(FakeOrganizations::default());
        let updated = service(&organizations).update_slug(1, 10, OrganizationRole::Admin, "New Organization").await.unwrap();
        assert_eq!(updated, "new-organization");
        assert_eq!(*organizations.slug.lock().unwrap(), "new-organization");
    }

    #[tokio::test]
    async fn duplicate_invalid_and_reserved_slugs_are_rejected() {
        let organizations = Arc::new(FakeOrganizations::default());
        let service = service(&organizations);
        assert!(matches!(service.update_slug(1, 10, OrganizationRole::Owner, "taken").await, Err(SettingsError::Conflict)));
        assert!(matches!(service.update_slug(1, 10, OrganizationRole::Owner, "bad_slug").await, Err(SettingsError::InvalidInput)));
        assert!(matches!(service.update_slug(1, 10, OrganizationRole::Owner, "Members").await, Err(SettingsError::InvalidInput)));
    }

    #[tokio::test]
    async fn non_admin_members_cannot_change_slug() {
        let organizations = Arc::new(FakeOrganizations::default());
        let result = service(&organizations).update_slug(1, 20, OrganizationRole::Recruiter, "new-slug").await;
        assert!(matches!(result, Err(SettingsError::Forbidden)));
        assert_eq!(*organizations.slug.lock().unwrap(), "acme");
    }
}
