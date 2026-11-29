use askama::Template;
use askama_web::WebTemplate;
use axum::{
    Form,
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
};
use serde::Deserialize;
use std::sync::Arc;

use crate::{
    auth::CurrentUser,
    config::{APP_NAME, APP_YEAR},
    services::organization_management::{OrganizationManagementError, OrganizationManagementService},
    storage::database::OrganizationRepository,
};

#[derive(Deserialize, Default)]
pub struct SettingsQuery {
    notice: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdateSlugForm {
    slug: String,
}

#[derive(Template, WebTemplate)]
#[template(path = "workspace/settings.html")]
struct SettingsTemplate {
    app_name: &'static str,
    year: u16,
    organization_name: String,
    can_edit_profiles: bool,
    can_manage_settings: bool,
    slug: String,
    notice: &'static str,
}

pub async fn get_page(State(organizations): State<Arc<dyn OrganizationRepository>>, CurrentUser(user): CurrentUser, Query(query): Query<SettingsQuery>) -> Response {
    let organization = match organizations.find_organization_by_organization_id(user.organization.id).await {
        Ok(Some(organization)) => organization,
        Ok(None) => return StatusCode::NOT_FOUND.into_response(),
        Err(error) => {
            tracing::error!(?error, organization_id = user.organization.id, "failed to load organization settings");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    SettingsTemplate { app_name: APP_NAME, year: APP_YEAR, organization_name: organization.name, can_edit_profiles: user.role.can_edit_profiles(), can_manage_settings: user.role.can_manage_organization(), slug: organization.slug, notice: query.notice.as_deref().map(notice_text).unwrap_or("") }.into_response()
}

pub async fn update_slug(State(service): State<Arc<OrganizationManagementService>>, CurrentUser(user): CurrentUser, Form(input): Form<UpdateSlugForm>) -> Response {
    match service.update_slug(user.organization.id, user.member_id, user.role, &input.slug).await {
        Ok(_) => Redirect::to("/settings?notice=slug-updated").into_response(),
        Err(error) => Redirect::to(&format!("/settings?notice={}", error_notice(&error))).into_response(),
    }
}

fn error_notice(error: &OrganizationManagementError) -> &'static str {
    match error {
        OrganizationManagementError::Forbidden => "forbidden",
        OrganizationManagementError::NotFound => "not-found",
        OrganizationManagementError::InvalidInput => "invalid-slug",
        OrganizationManagementError::Conflict => "slug-conflict",
        _ => "operation-failed",
    }
}

fn notice_text(notice: &str) -> &'static str {
    match notice {
        "slug-updated" => "Organization URL updated. The previous URL will redirect here.",
        "forbidden" => "You are not authorized to change organization settings.",
        "not-found" => "The organization could not be found.",
        "invalid-slug" => "Enter a valid slug using letters, numbers, and hyphens; reserved routes cannot be used.",
        "slug-conflict" => "That slug is already in use.",
        "operation-failed" => "The setting could not be updated. Please try again.",
        _ => "",
    }
}
