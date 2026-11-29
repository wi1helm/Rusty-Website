use super::mapping::member::{MemberCredentialsRow, MemberWithOrganizationRow, map_member_credentials, map_member_with_organization};
use super::{
    CreateOrganizationError, DatabaseError, DatabaseImage, DatabaseInvitation, DatabaseLink, DatabaseMember, DatabaseMemberWithOrganization, DatabaseOrganization, DatabasePositionConnection, DatabaseProfile, InvitationAcceptOutcome, InvitationActionOutcome, InvitationCreateOutcome, MemberCredentials, MemberManagementOutcome, MemberRepository, NewMember, NewOrganization, NewPosition,
    NewPositionConnection, NewPositionStatus, NewProfile, NewProfileImage, NewProfileLink, OrganizationRepository, OrganizationRole, OrganizationUpdateOutcome, PositionRepository, ProfileImageType, ProfileRepository, UpdateProfile,
};
use crate::storage::database::data::DatabasePosition;
use crate::storage::database::mapping::position::{PositionRow, map_positions};
use crate::storage::object::defaults::{default_banner, default_logo};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row, Transaction};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

#[derive(Clone)]
pub struct PostgresDatabase {
    pool: PgPool,
}

impl PostgresDatabase {
    /// Creates a new PostgreSQL database connection pool and runs pending migrations.
    pub async fn new(url: &str) -> Result<Self, sqlx::Error> {
        let pool = PgPool::connect(url).await?;

        // Run migrations.
        sqlx::migrate!("./migrations").run(&pool).await?;

        Ok(Self { pool })
    }

    /// Creates a new organization and returns its database ID.
    async fn create_organization(&self, tx: &mut Transaction<'_, sqlx::Postgres>, organization: NewOrganization) -> Result<i64, CreateOrganizationError> {
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext('organization-slug-namespace'))").execute(&mut **tx).await?;
        let alias_exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM organization_slug_redirects WHERE slug = $1)").bind(&organization.slug).fetch_one(&mut **tx).await?;
        if alias_exists {
            return Err(CreateOrganizationError::OrganizationSlugAlreadyExists);
        }

        let result = sqlx::query_scalar!(
            r#"
            INSERT INTO organizations (name, slug)
            VALUES ($1, $2)
            RETURNING id
            "#,
            organization.name,
            organization.slug,
        )
        .fetch_one(&mut **tx)
        .await;

        result.map_err(|err| map_unique_violation(err, CreateOrganizationError::OrganizationSlugAlreadyExists))
    }

    /// Creates a member in an existing organization and returns the member ID.
    async fn create_member(&self, tx: &mut Transaction<'_, sqlx::Postgres>, organization_id: i64, member: NewMember) -> Result<i64, CreateOrganizationError> {
        let result = sqlx::query_scalar!(
            r#"
            INSERT INTO organization_members (
                organization_id,
                email,
                password_hash,
                role
            )
            VALUES ($1, $2, $3, $4)
            RETURNING id
            "#,
            organization_id,
            member.email,
            member.password_hash,
            member.role.as_str(),
        )
        .fetch_one(&mut **tx)
        .await;

        result.map_err(|err| map_unique_violation(err, CreateOrganizationError::MemberAlreadyExists))
    }

    /// Creates the profile belonging to an organization and returns its database ID.
    async fn create_profile(&self, tx: &mut Transaction<'_, sqlx::Postgres>, organization_id: i64, member_id: i64, profile: NewProfile) -> Result<i64, DatabaseError> {
        let display_name = profile.display_name;

        let profile_id = sqlx::query_scalar!(
            r#"
            INSERT INTO organization_profiles (
                organization_id,
                display_name,
                updated_by_member_id
            )
            VALUES ($1, $2, $3)
            RETURNING id
            "#,
            organization_id,
            display_name,
            member_id,
        )
        .fetch_one(&mut **tx)
        .await?;

        let logo = default_logo(organization_id).map_err(|_| DatabaseError::InvalidDefaultProfileImage)?;
        let banner = default_banner(organization_id).map_err(|_| DatabaseError::InvalidDefaultProfileImage)?;

        self.create_profile_image(tx, logo).await?;
        self.create_profile_image(tx, banner).await?;
        Ok(profile_id)
    }

    async fn create_profile_image(&self, tx: &mut Transaction<'_, sqlx::Postgres>, image: NewProfileImage) -> Result<(), DatabaseError> {
        sqlx::query!(
            r#"
            INSERT INTO organization_profile_images (
                organization_id,
                image_type,
                storage_key,
                content_type,
                width,
                height,
                file_size
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
            image.organization_id,
            image.image_type.as_str(),
            image.storage_key,
            image.content_type,
            image.width,
            image.height,
            image.file_size,
        )
        .execute(&mut **tx)
        .await?;

        Ok(())
    }
}

/// Maps a PostgreSQL unique-constraint violation to a specific organization-creation error.
fn map_unique_violation(err: sqlx::Error, mapped: CreateOrganizationError) -> CreateOrganizationError {
    if let sqlx::Error::Database(db_err) = &err {
        if db_err.code().as_deref() == Some("23505") {
            return mapped;
        }
    }
    CreateOrganizationError::Database(DatabaseError::Sqlx(err))
}

fn is_unique_violation(error: &sqlx::Error) -> bool {
    matches!(error, sqlx::Error::Database(database_error) if database_error.code().as_deref() == Some("23505"))
}

#[async_trait]
impl OrganizationRepository for PostgresDatabase {
    /// Creates an organization, assigns its owner, and creates its default profile in a single transaction.
    async fn create_organization_with_owner_and_profile(&self, organization: NewOrganization, owner: NewMember) -> Result<(i64, i64), CreateOrganizationError> {
        let mut tx = self.pool.begin().await?;

        let profile = NewProfile { display_name: organization.name.clone() };

        let member = NewMember { email: owner.email, password_hash: owner.password_hash, role: OrganizationRole::Owner };

        let organization_id = self.create_organization(&mut tx, organization).await?;

        let owner_id = self.create_member(&mut tx, organization_id, member).await?;
        // Just let it void itself but make it exist here so we can use later.
        let _profile_id = self.create_profile(&mut tx, organization_id, owner_id, profile).await?;

        tx.commit().await?;

        Ok((organization_id, owner_id))
    }

    /// Finds an organization by its database ID.
    async fn find_organization_by_organization_id(&self, organization_id: i64) -> Result<Option<DatabaseOrganization>, DatabaseError> {
        let organization = sqlx::query_as!(
            DatabaseOrganization,
            r#"
            SELECT
                id,
                name,
                slug,
                created_at AS "created_at: DateTime<Utc>"
            FROM organizations
            WHERE id = $1
            "#,
            organization_id,
        )
        .fetch_optional(&self.pool)
        .await?;

        Ok(organization)
    }

    /// Finds an organization by its unique slug.
    async fn find_organization_by_slug(&self, slug: &str) -> Result<Option<DatabaseOrganization>, DatabaseError> {
        sqlx::query_as::<_, DatabaseOrganization>("SELECT o.id, o.name, o.slug, o.created_at FROM organizations o WHERE o.slug = $1 OR EXISTS (SELECT 1 FROM organization_slug_redirects r WHERE r.organization_id = o.id AND r.slug = $1) ORDER BY CASE WHEN o.slug = $1 THEN 0 ELSE 1 END LIMIT 1").bind(slug).fetch_optional(&self.pool).await.map_err(DatabaseError::from)
    }

    async fn update_organization_slug(&self, organization_id: i64, actor_id: i64, slug: &str) -> Result<OrganizationUpdateOutcome, DatabaseError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext('organization-slug-namespace'))").execute(&mut *tx).await?;

        let Some(current_slug) = sqlx::query_scalar::<_, String>("SELECT slug FROM organizations WHERE id = $1 FOR UPDATE").bind(organization_id).fetch_optional(&mut *tx).await? else {
            return Ok(OrganizationUpdateOutcome::NotFound);
        };
        let Some(actor_role) = sqlx::query_scalar::<_, String>("SELECT role FROM organization_members WHERE id = $1 AND organization_id = $2").bind(actor_id).bind(organization_id).fetch_optional(&mut *tx).await? else {
            return Ok(OrganizationUpdateOutcome::Forbidden);
        };
        if !matches!(OrganizationRole::from_str(&actor_role), Some(OrganizationRole::Admin | OrganizationRole::Owner)) {
            return Ok(OrganizationUpdateOutcome::Forbidden);
        }
        if current_slug == slug {
            tx.commit().await?;
            return Ok(OrganizationUpdateOutcome::Updated);
        }

        let alias_owner = sqlx::query_scalar::<_, i64>("SELECT organization_id FROM organization_slug_redirects WHERE slug = $1").bind(slug).fetch_optional(&mut *tx).await?;
        if alias_owner.is_some_and(|alias_owner| alias_owner != organization_id) {
            return Ok(OrganizationUpdateOutcome::Conflict);
        }
        sqlx::query("DELETE FROM organization_slug_redirects WHERE organization_id = $1 AND slug = $2").bind(organization_id).bind(slug).execute(&mut *tx).await?;

        let inserted_alias = sqlx::query("INSERT INTO organization_slug_redirects (organization_id, slug) VALUES ($1, $2)").bind(organization_id).bind(&current_slug).execute(&mut *tx).await;
        if let Err(error) = inserted_alias {
            if is_unique_violation(&error) {
                return Ok(OrganizationUpdateOutcome::Conflict);
            }
            return Err(DatabaseError::Sqlx(error));
        }

        let update = sqlx::query("UPDATE organizations SET slug = $1 WHERE id = $2").bind(slug).bind(organization_id).execute(&mut *tx).await;
        if let Err(error) = update {
            if is_unique_violation(&error) {
                return Ok(OrganizationUpdateOutcome::Conflict);
            }
            return Err(DatabaseError::Sqlx(error));
        }

        tx.commit().await?;
        Ok(OrganizationUpdateOutcome::Updated)
    }

    async fn find_pending_invitations(&self, organization_id: i64) -> Result<Vec<DatabaseInvitation>, DatabaseError> {
        let rows = sqlx::query_as::<_, (i64, i64, String, String, DateTime<Utc>, DateTime<Utc>)>("SELECT id, organization_id, email, role, expires_at, created_at FROM organization_invitations WHERE organization_id = $1 AND accepted_at IS NULL AND revoked_at IS NULL AND expires_at > NOW() ORDER BY created_at DESC").bind(organization_id).fetch_all(&self.pool).await?;

        rows.into_iter()
            .map(|(id, organization_id, email, role, expires_at, created_at)| {
                let role = OrganizationRole::from_str(&role).ok_or_else(|| DatabaseError::InvalidOrganizationRole(role))?;
                Ok(DatabaseInvitation { id, organization_id, email, role, expires_at, created_at })
            })
            .collect()
    }

    async fn create_invitation(&self, organization_id: i64, actor_id: i64, email: &str, role: OrganizationRole, token_hash: &str, expires_at: DateTime<Utc>) -> Result<InvitationCreateOutcome, DatabaseError> {
        if role == OrganizationRole::Owner {
            return Ok(InvitationCreateOutcome::Forbidden);
        }

        let mut tx = self.pool.begin().await?;
        let organization_exists = sqlx::query_scalar::<_, i64>("SELECT id FROM organizations WHERE id = $1 FOR UPDATE").bind(organization_id).fetch_optional(&mut *tx).await?;
        if organization_exists.is_none() {
            return Ok(InvitationCreateOutcome::Forbidden);
        }
        let actor_role = sqlx::query_scalar::<_, String>("SELECT role FROM organization_members WHERE id = $1 AND organization_id = $2").bind(actor_id).bind(organization_id).fetch_optional(&mut *tx).await?;
        if !actor_role.as_deref().is_some_and(|value| matches!(OrganizationRole::from_str(value), Some(OrganizationRole::Admin | OrganizationRole::Owner))) {
            return Ok(InvitationCreateOutcome::Forbidden);
        }

        sqlx::query("UPDATE organization_invitations SET revoked_at = NOW() WHERE organization_id = $1 AND lower(email) = lower($2) AND accepted_at IS NULL AND revoked_at IS NULL AND expires_at <= NOW()").bind(organization_id).bind(email).execute(&mut *tx).await?;
        let insert = sqlx::query("INSERT INTO organization_invitations (organization_id, email, role, token_hash, expires_at, created_by_member_id) VALUES ($1, $2, $3, $4, $5, $6)").bind(organization_id).bind(email).bind(role.as_str()).bind(token_hash).bind(expires_at).bind(actor_id).execute(&mut *tx).await;
        if let Err(error) = insert {
            if is_unique_violation(&error) {
                return Ok(InvitationCreateOutcome::Conflict);
            }
            return Err(DatabaseError::Sqlx(error));
        }
        tx.commit().await?;
        Ok(InvitationCreateOutcome::Created)
    }

    async fn revoke_invitation(&self, organization_id: i64, actor_id: i64, invitation_id: i64) -> Result<InvitationActionOutcome, DatabaseError> {
        let mut tx = self.pool.begin().await?;
        let organization_exists = sqlx::query_scalar::<_, i64>("SELECT id FROM organizations WHERE id = $1 FOR UPDATE").bind(organization_id).fetch_optional(&mut *tx).await?;
        if organization_exists.is_none() {
            return Ok(InvitationActionOutcome::NotFound);
        }
        let actor_role = sqlx::query_scalar::<_, String>("SELECT role FROM organization_members WHERE id = $1 AND organization_id = $2").bind(actor_id).bind(organization_id).fetch_optional(&mut *tx).await?;
        if !actor_role.as_deref().is_some_and(|value| matches!(OrganizationRole::from_str(value), Some(OrganizationRole::Admin | OrganizationRole::Owner))) {
            return Ok(InvitationActionOutcome::Forbidden);
        }

        let result = sqlx::query("UPDATE organization_invitations SET revoked_at = NOW() WHERE id = $1 AND organization_id = $2 AND accepted_at IS NULL AND revoked_at IS NULL AND expires_at > NOW()").bind(invitation_id).bind(organization_id).execute(&mut *tx).await?;
        if result.rows_affected() == 0 {
            return Ok(InvitationActionOutcome::NotFound);
        }
        tx.commit().await?;
        Ok(InvitationActionOutcome::Updated)
    }

    async fn accept_invitation(&self, token_hash: &str, password_hash: &str) -> Result<InvitationAcceptOutcome, DatabaseError> {
        let mut tx = self.pool.begin().await?;
        let invitation = sqlx::query_as::<_, (i64, String, String)>("SELECT organization_id, email, role FROM organization_invitations WHERE token_hash = $1 AND accepted_at IS NULL AND revoked_at IS NULL AND expires_at > NOW() FOR UPDATE").bind(token_hash).fetch_optional(&mut *tx).await?;
        let Some((organization_id, email, role)) = invitation else {
            return Ok(InvitationAcceptOutcome::Invalid);
        };
        let role = OrganizationRole::from_str(&role).ok_or_else(|| DatabaseError::InvalidOrganizationRole(role))?;
        let insert = sqlx::query_scalar::<_, i64>("INSERT INTO organization_members (organization_id, email, password_hash, role) VALUES ($1, $2, $3, $4) RETURNING id").bind(organization_id).bind(email).bind(password_hash).bind(role.as_str()).fetch_one(&mut *tx).await;
        let member_id = match insert {
            Ok(member_id) => member_id,
            Err(error) if is_unique_violation(&error) => return Ok(InvitationAcceptOutcome::EmailAlreadyExists),
            Err(error) => return Err(DatabaseError::Sqlx(error)),
        };
        sqlx::query("UPDATE organization_invitations SET accepted_at = NOW() WHERE token_hash = $1").bind(token_hash).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(InvitationAcceptOutcome::Accepted(member_id))
    }
}

#[async_trait]
impl MemberRepository for PostgresDatabase {
    async fn find_member_credentials_by_email(&self, email: &str) -> Result<Option<MemberCredentials>, DatabaseError> {
        let Some(row) = sqlx::query_as!(
            MemberCredentialsRow,
            r#"
            SELECT
                id AS member_id,
                password_hash
            FROM organization_members
            WHERE email = $1
            "#,
            email,
        )
        .fetch_optional(&self.pool)
        .await?
        else {
            return Ok(None);
        };

        Ok(Some(map_member_credentials(row)))
    }

    /// Finds a member by their ID, including their organization.
    async fn find_member_with_organization_by_member_id(&self, member_id: i64) -> Result<Option<DatabaseMemberWithOrganization>, DatabaseError> {
        let Some(row) = sqlx::query_as!(
            MemberWithOrganizationRow,
            r#"
            SELECT
                m.id AS member_id,
                m.organization_id AS member_organization_id,
                m.email AS member_email,
                m.role AS member_role,
                m.created_at AS member_created_at,
                m.updated_at AS member_updated_at,

                o.id AS organization_id,
                o.name AS organization_name,
                o.slug AS organization_slug,
                o.created_at AS organization_created_at
            FROM organization_members m
            INNER JOIN organizations o
                ON o.id = m.organization_id
            WHERE m.id = $1
            "#,
            member_id,
        )
        .fetch_optional(&self.pool)
        .await?
        else {
            return Ok(None);
        };

        Ok(Some(map_member_with_organization(row)?))
    }

    async fn find_members_by_organization_id(&self, organization_id: i64) -> Result<Vec<DatabaseMember>, DatabaseError> {
        let rows = sqlx::query_as::<_, (i64, i64, String, String, DateTime<Utc>, DateTime<Utc>)>("SELECT id, organization_id, email, role, created_at, updated_at FROM organization_members WHERE organization_id = $1 ORDER BY created_at, id").bind(organization_id).fetch_all(&self.pool).await?;

        rows.into_iter()
            .map(|(id, organization_id, email, role, created_at, updated_at)| {
                let role = OrganizationRole::from_str(&role).ok_or_else(|| DatabaseError::InvalidOrganizationRole(role))?;
                Ok(DatabaseMember { id, organization_id, email, role, created_at, updated_at })
            })
            .collect()
    }

    async fn update_member_role(&self, organization_id: i64, actor_id: i64, target_member_id: i64, role: OrganizationRole) -> Result<MemberManagementOutcome, DatabaseError> {
        let mut tx = self.pool.begin().await?;
        let organization_exists = sqlx::query_scalar::<_, i64>("SELECT id FROM organizations WHERE id = $1 FOR UPDATE").bind(organization_id).fetch_optional(&mut *tx).await?;
        if organization_exists.is_none() {
            return Ok(MemberManagementOutcome::NotFound);
        }
        if actor_id == target_member_id || role == OrganizationRole::Owner {
            return Ok(MemberManagementOutcome::Forbidden);
        }

        let roles = sqlx::query_as::<_, (String, String)>("SELECT actor.role, target.role FROM organization_members actor JOIN organization_members target ON target.organization_id = actor.organization_id WHERE actor.id = $1 AND target.id = $2 AND actor.organization_id = $3 FOR UPDATE OF actor, target").bind(actor_id).bind(target_member_id).bind(organization_id).fetch_optional(&mut *tx).await?;
        let Some((actor_role, target_role)) = roles else {
            return Ok(MemberManagementOutcome::NotFound);
        };
        let actor_role = OrganizationRole::from_str(&actor_role).ok_or_else(|| DatabaseError::InvalidOrganizationRole(actor_role))?;
        let target_role = OrganizationRole::from_str(&target_role).ok_or_else(|| DatabaseError::InvalidOrganizationRole(target_role))?;
        if !actor_role.can_manage_organization() || (actor_role == OrganizationRole::Admin && target_role == OrganizationRole::Owner) {
            return Ok(MemberManagementOutcome::Forbidden);
        }
        if target_role == OrganizationRole::Owner {
            let other_owners: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM organization_members WHERE organization_id = $1 AND role = 'owner' AND id <> $2").bind(organization_id).bind(target_member_id).fetch_one(&mut *tx).await?;
            if other_owners == 0 {
                return Ok(MemberManagementOutcome::LastOwner);
            }
        }

        sqlx::query("UPDATE organization_members SET role = $1, updated_at = NOW() WHERE id = $2 AND organization_id = $3").bind(role.as_str()).bind(target_member_id).bind(organization_id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(MemberManagementOutcome::Updated)
    }

    async fn remove_member(&self, organization_id: i64, actor_id: i64, target_member_id: i64) -> Result<MemberManagementOutcome, DatabaseError> {
        let mut tx = self.pool.begin().await?;
        let organization_exists = sqlx::query_scalar::<_, i64>("SELECT id FROM organizations WHERE id = $1 FOR UPDATE").bind(organization_id).fetch_optional(&mut *tx).await?;
        if organization_exists.is_none() {
            return Ok(MemberManagementOutcome::NotFound);
        }
        if actor_id == target_member_id {
            return Ok(MemberManagementOutcome::Forbidden);
        }

        let roles = sqlx::query_as::<_, (String, String)>("SELECT actor.role, target.role FROM organization_members actor JOIN organization_members target ON target.organization_id = actor.organization_id WHERE actor.id = $1 AND target.id = $2 AND actor.organization_id = $3 FOR UPDATE OF actor, target").bind(actor_id).bind(target_member_id).bind(organization_id).fetch_optional(&mut *tx).await?;
        let Some((actor_role, target_role)) = roles else {
            return Ok(MemberManagementOutcome::NotFound);
        };
        let actor_role = OrganizationRole::from_str(&actor_role).ok_or_else(|| DatabaseError::InvalidOrganizationRole(actor_role))?;
        let target_role = OrganizationRole::from_str(&target_role).ok_or_else(|| DatabaseError::InvalidOrganizationRole(target_role))?;
        if !actor_role.can_manage_organization() || (actor_role == OrganizationRole::Admin && target_role == OrganizationRole::Owner) {
            return Ok(MemberManagementOutcome::Forbidden);
        }
        if target_role == OrganizationRole::Owner {
            let other_owners: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM organization_members WHERE organization_id = $1 AND role = 'owner' AND id <> $2").bind(organization_id).bind(target_member_id).fetch_one(&mut *tx).await?;
            if other_owners == 0 {
                return Ok(MemberManagementOutcome::LastOwner);
            }
        }

        let result = sqlx::query("DELETE FROM organization_members WHERE id = $1 AND organization_id = $2").bind(target_member_id).bind(organization_id).execute(&mut *tx).await?;
        if result.rows_affected() == 0 {
            return Ok(MemberManagementOutcome::NotFound);
        }
        tx.commit().await?;
        Ok(MemberManagementOutcome::Updated)
    }
}

#[async_trait]
impl ProfileRepository for PostgresDatabase {
    /// Finds the profile associated with an organization.
    async fn find_profile_by_organization_id(&self, organization_id: i64) -> Result<Option<DatabaseProfile>, DatabaseError> {
        let profile = sqlx::query_as::<_, (i64, i64, String, String, Option<i64>, DateTime<Utc>, DateTime<Utc>)>("SELECT id, organization_id, display_name, about, updated_by_member_id, created_at, updated_at FROM organization_profiles WHERE organization_id = $1").bind(organization_id).fetch_optional(&self.pool).await?;
        let Some((id, organization_id, display_name, about, updated_by_member_id, created_at, updated_at)) = profile else {
            return Ok(None);
        };

        let images = sqlx::query!(
            r#"
            SELECT
                id,
                organization_id,
                image_type,
                storage_key,
                content_type,
                width,
                height,
                file_size,
                created_at AS "created_at: DateTime<Utc>",
                updated_at AS "updated_at: DateTime<Utc>"
            FROM organization_profile_images
            WHERE organization_id = $1
            "#,
            organization_id,
        )
        .fetch_all(&self.pool)
        .await?;

        let mut logo: Option<DatabaseImage> = None;
        let mut banner: Option<DatabaseImage> = None;

        for image in images {
            let image_type = ProfileImageType::from_str(&image.image_type).ok_or_else(|| DatabaseError::InvalidProfileImageType(image.image_type.clone()))?;
            let database_image = DatabaseImage { id: image.id, organization_id: image.organization_id, image_type, storage_key: image.storage_key, content_type: image.content_type, width: image.width, height: image.height, file_size: image.file_size, created_at: image.created_at, updated_at: image.updated_at };

            match image_type {
                ProfileImageType::Logo => logo = Some(database_image),
                ProfileImageType::Banner => banner = Some(database_image),
            }
        }

        let logo = logo.ok_or_else(|| DatabaseError::Other(format!("Missing profile logo for organization {organization_id}")))?;

        let banner = banner.ok_or_else(|| DatabaseError::Other(format!("Missing profile banner for organization {organization_id}")))?;

        let links = sqlx::query_as!(
            DatabaseLink,
            r#"
            SELECT
                id,
                organization_id,
                label,
                url,
                position,
                created_at AS "created_at: DateTime<Utc>",
                updated_at AS "updated_at: DateTime<Utc>"
            FROM organization_profile_links
            WHERE organization_id = $1
            ORDER BY position ASC
            "#,
            organization_id,
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(Some(DatabaseProfile { id, organization_id, display_name, about, logo, banner, links, updated_by_member_id, created_at, updated_at }))
    }

    /// Updates the profile associated with an organization.
    async fn update_profile(&self, organization_id: i64, member_id: i64, profile: UpdateProfile) -> Result<Option<DatabaseProfile>, DatabaseError> {
        let updated_profile_id = sqlx::query_scalar!(
            r#"
            UPDATE organization_profiles
            SET
                display_name = $2,
                about = $3,
                updated_by_member_id = $4,
                updated_at = NOW()
            WHERE organization_id = $1
            RETURNING id
            "#,
            organization_id,
            profile.display_name,
            profile.about,
            member_id,
        )
        .fetch_optional(&self.pool)
        .await?;

        let Some(_) = updated_profile_id else {
            return Ok(None);
        };

        self.find_profile_by_organization_id(organization_id).await
    }

    /// Updates an organization's profile image.
    async fn update_profile_image(&self, image: NewProfileImage) -> Result<Option<DatabaseImage>, DatabaseError> {
        let image_type = image.image_type.as_str();

        let Some(image) = sqlx::query!(
            r#"
            INSERT INTO organization_profile_images (
                organization_id,
                image_type,
                storage_key,
                content_type,
                width,
                height,
                file_size
            )
            SELECT
                $1, $2, $3, $4, $5, $6, $7
            FROM organization_profiles
            WHERE organization_id = $1
            ON CONFLICT (organization_id, image_type)
            DO UPDATE SET
                storage_key = EXCLUDED.storage_key,
                content_type = EXCLUDED.content_type,
                width = EXCLUDED.width,
                height = EXCLUDED.height,
                file_size = EXCLUDED.file_size,
                updated_at = NOW()
            RETURNING
                id,
                organization_id,
                image_type,
                storage_key,
                content_type,
                width,
                height,
                file_size,
                created_at AS "created_at: DateTime<Utc>",
                updated_at AS "updated_at: DateTime<Utc>"
            "#,
            image.organization_id,
            image_type,
            image.storage_key,
            image.content_type,
            image.width,
            image.height,
            image.file_size,
        )
        .fetch_optional(&self.pool)
        .await?
        else {
            return Ok(None);
        };

        let image_type = ProfileImageType::from_str(&image.image_type).ok_or_else(|| DatabaseError::InvalidProfileImageType(image.image_type))?;

        Ok(Some(DatabaseImage {
            id: image.id,
            organization_id: image.organization_id,
            image_type,
            storage_key: image.storage_key,
            content_type: image.content_type,
            width: image.width,
            height: image.height,
            file_size: image.file_size,
            created_at: image.created_at,
            updated_at: image.updated_at,
        }))
    }

    /// Updates the profile links associated with an organization.
    async fn update_profile_links(&self, organization_id: i64, links: Vec<NewProfileLink>) -> Result<Vec<DatabaseLink>, DatabaseError> {
        let mut tx = self.pool.begin().await?;

        // Make sure the organization has a profile.
        // Lock the profile row while replacing its links.
        let profile_id = sqlx::query_scalar!(
            r#"
            SELECT id
            FROM organization_profiles
            WHERE organization_id = $1
            FOR UPDATE
            "#,
            organization_id,
        )
        .fetch_optional(&mut *tx)
        .await?;

        let Some(_) = profile_id else {
            return Ok(Vec::new());
        };

        // Remove the existing links.
        sqlx::query!(
            r#"
            DELETE FROM organization_profile_links
            WHERE organization_id = $1
            "#,
            organization_id,
        )
        .execute(&mut *tx)
        .await?;

        // Insert the replacement links.
        for link in links {
            sqlx::query!(
                r#"
                INSERT INTO organization_profile_links (
                    organization_id,
                    label,
                    url,
                    position
                )
                VALUES ($1, $2, $3, $4)
                "#,
                organization_id,
                link.label,
                link.url,
                link.position,
            )
            .execute(&mut *tx)
            .await?;
        }

        // Load the resulting links in display order.
        let links = sqlx::query_as!(
            DatabaseLink,
            r#"
            SELECT
                id,
                organization_id,
                label,
                url,
                position,
                created_at AS "created_at: DateTime<Utc>",
                updated_at AS "updated_at: DateTime<Utc>"
            FROM organization_profile_links
            WHERE organization_id = $1
            ORDER BY position ASC
            "#,
            organization_id,
        )
        .fetch_all(&mut *tx)
        .await?;

        tx.commit().await?;

        Ok(links)
    }
}

#[async_trait]
impl PositionRepository for PostgresDatabase {
    async fn find_positions_by_organization_id(&self, organization_id: i64) -> Result<Vec<DatabasePosition>, DatabaseError> {
        let rows = sqlx::query_as!(
            PositionRow,
            r#"
            SELECT
                p.id,
                p.organization_id,
                p.title,
                p.description,
                p.current_status_id,
                p.created_at,
                p.updated_at,

                s.id AS status_id,
                s.position_id AS status_position_id,
                s.status,
                s.information,
                s.created_at AS status_created_at

            FROM organization_positions p

            INNER JOIN organization_position_statuses s
                ON s.position_id = p.id

            WHERE p.organization_id = $1

            ORDER BY p.created_at, p.id, s.created_at
            "#,
            organization_id
        )
        .fetch_all(&self.pool)
        .await?;

        map_positions(rows)
    }

    async fn find_position_connections_by_organization_id(&self, organization_id: i64) -> Result<Vec<DatabasePositionConnection>, DatabaseError> {
        let rows = sqlx::query(
            r#"
            SELECT source_position_id, target_position_id
            FROM organization_position_connections
            WHERE organization_id = $1
            ORDER BY source_position_id, target_position_id
            "#,
        )
        .bind(organization_id)
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(|row| Ok(DatabasePositionConnection { from: row.try_get("source_position_id")?, to: row.try_get("target_position_id")? })).collect()
    }

    async fn replace_graph_by_organization_id(&self, organization_id: i64, positions: Vec<NewPosition>, connections: Vec<NewPositionConnection>) -> Result<(), DatabaseError> {
        let mut tx = self.pool.begin().await?;

        let profile_id: Option<i64> = sqlx::query_scalar(
            r#"
            SELECT id
            FROM organization_profiles
            WHERE organization_id = $1
            FOR UPDATE
            "#,
        )
        .bind(organization_id)
        .fetch_optional(&mut *tx)
        .await?;

        if profile_id.is_none() {
            return Err(DatabaseError::Other(format!("missing profile for organization {organization_id}")));
        }

        let existing_position_ids: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM organization_positions WHERE organization_id = $1 FOR UPDATE").bind(organization_id).fetch_all(&mut *tx).await?;
        let mut available_position_ids = existing_position_ids.iter().copied().collect::<HashSet<_>>();

        let existing_status_rows = sqlx::query(
            r#"
            SELECT s.position_id, s.id, s.status
            FROM organization_position_statuses s
            INNER JOIN organization_positions p ON p.id = s.position_id
            WHERE p.organization_id = $1
            "#,
        )
        .bind(organization_id)
        .fetch_all(&mut *tx)
        .await?;
        let mut existing_status_ids = HashMap::new();
        for row in existing_status_rows {
            let position_id: Uuid = row.try_get("position_id")?;
            let status_id: Uuid = row.try_get("id")?;
            let status: String = row.try_get("status")?;
            existing_status_ids.insert((position_id, status.to_ascii_lowercase()), status_id);
        }

        let mut graph_position_ids = HashMap::new();
        let mut persisted_positions = Vec::with_capacity(positions.len());
        for position in positions {
            let NewPosition { id: requested_id, client_id, title, description, current_status, statuses: input_statuses } = position;
            let id = requested_id.filter(|id| available_position_ids.remove(id)).unwrap_or_else(Uuid::new_v4);
            let statuses = input_statuses
                .into_iter()
                .map(|status| {
                    let status_id = existing_status_ids.get(&(id, status.status.as_str().to_owned())).copied().unwrap_or_else(Uuid::new_v4);
                    (status, status_id)
                })
                .collect::<Vec<(NewPositionStatus, Uuid)>>();
            let current_status_id = statuses.iter().find(|(status, _)| status.status == current_status).map(|(_, status_id)| *status_id).ok_or_else(|| DatabaseError::Other("graph position has no current status".to_owned()))?;

            graph_position_ids.insert(client_id, id);
            persisted_positions.push((id, current_status_id, title, description, statuses));
        }

        sqlx::query("DELETE FROM organization_position_connections WHERE organization_id = $1").bind(organization_id).execute(&mut *tx).await?;

        sqlx::query(
            r#"
            DELETE FROM organization_position_statuses s
            USING organization_positions p
            WHERE s.position_id = p.id
                AND p.organization_id = $1
                AND NOT (s.id = ANY($2))
            "#,
        )
        .bind(organization_id)
        .bind(persisted_positions.iter().flat_map(|(_, _, _, _, statuses)| statuses.iter().map(|(_, status_id)| *status_id)).collect::<Vec<_>>())
        .execute(&mut *tx)
        .await?;

        sqlx::query("DELETE FROM organization_positions WHERE organization_id = $1 AND NOT (id = ANY($2))").bind(organization_id).bind(persisted_positions.iter().map(|(id, _, _, _, _)| *id).collect::<Vec<_>>()).execute(&mut *tx).await?;

        for (position_id, current_status_id, title, description, statuses) in persisted_positions {
            if existing_position_ids.contains(&position_id) {
                sqlx::query(
                    r#"
                    UPDATE organization_positions
                    SET current_status_id = $3, title = $4, description = $5, updated_at = NOW()
                    WHERE organization_id = $1 AND id = $2
                    "#,
                )
                .bind(organization_id)
                .bind(position_id)
                .bind(current_status_id)
                .bind(&title)
                .bind(&description)
                .execute(&mut *tx)
                .await?;
            } else {
                sqlx::query(
                    r#"
                    INSERT INTO organization_positions (
                        id, organization_id, current_status_id, title, description
                    )
                    VALUES ($1, $2, $3, $4, $5)
                    "#,
                )
                .bind(position_id)
                .bind(organization_id)
                .bind(current_status_id)
                .bind(&title)
                .bind(&description)
                .execute(&mut *tx)
                .await?;
            }

            for (status, status_id) in statuses {
                let database_status = status.status.as_str().to_ascii_uppercase();
                sqlx::query(
                    r#"
                    INSERT INTO organization_position_statuses (id, position_id, status, information)
                    VALUES ($1, $2, $3, $4)
                    ON CONFLICT (id) DO UPDATE SET information = EXCLUDED.information
                    "#,
                )
                .bind(status_id)
                .bind(position_id)
                .bind(database_status)
                .bind(status.information)
                .execute(&mut *tx)
                .await?;
            }
        }

        for connection in connections {
            let source_position_id = graph_position_ids.get(&connection.from).copied().ok_or_else(|| DatabaseError::Other("graph connection source was not found".to_owned()))?;
            let target_position_id = graph_position_ids.get(&connection.to).copied().ok_or_else(|| DatabaseError::Other("graph connection target was not found".to_owned()))?;

            sqlx::query(
                r#"
                INSERT INTO organization_position_connections (
                    organization_id, source_position_id, target_position_id
                )
                VALUES ($1, $2, $3)
                "#,
            )
            .bind(organization_id)
            .bind(source_position_id)
            .bind(target_position_id)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(())
    }
}
