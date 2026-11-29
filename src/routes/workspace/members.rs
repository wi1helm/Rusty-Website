use askama::Template;
use askama_web::WebTemplate;
use axum::{
    Form,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use serde::Deserialize;
use std::sync::Arc;

use crate::{
    auth::{AuthenticatedUser, CurrentUser},
    config::{APP_NAME, APP_YEAR},
    services::organization_management::{OrganizationManagementError, OrganizationManagementService},
    storage::database::{DatabaseError, DatabaseInvitation, DatabaseMember, OrganizationRole},
};

#[derive(Deserialize, Default)]
pub struct MembersQuery {
    notice: Option<String>,
}

#[derive(Template, WebTemplate)]
#[template(path = "workspace/members.html")]
struct MembersTemplate {
    app_name: &'static str,
    year: u16,
    organization_name: String,
    can_edit_profiles: bool,
    can_manage_members: bool,
    members: Vec<MemberRow>,
    invitations: Vec<InvitationRow>,
    notice: String,
    invitation_url: String,
}

struct MemberRow {
    id: i64,
    email: String,
    role: String,
    joined_at: String,
    is_self: bool,
    can_change_role: bool,
    can_remove: bool,
    is_owner: bool,
    role_options: Vec<RoleOption>,
}

struct RoleOption {
    value: &'static str,
    label: &'static str,
    selected: bool,
}

struct InvitationRow {
    id: i64,
    email: String,
    role: String,
    expires_at: String,
}

#[derive(Deserialize)]
pub struct ChangeRoleForm {
    role: String,
}

#[derive(Deserialize)]
pub struct CreateInvitationForm {
    email: String,
    role: String,
}

pub async fn get_page(State(service): State<Arc<OrganizationManagementService>>, CurrentUser(user): CurrentUser, Query(query): Query<MembersQuery>) -> Response {
    let notice = query.notice.as_deref().map(notice_text).unwrap_or_default();
    match create_template(&service, &user, notice, String::new()).await {
        Ok(template) => template.into_response(),
        Err(error) => {
            tracing::error!(?error, organization_id = user.organization.id, "failed to load organization members page");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

pub async fn change_role(Path(member_id): Path<i64>, State(service): State<Arc<OrganizationManagementService>>, CurrentUser(user): CurrentUser, Form(input): Form<ChangeRoleForm>) -> Response {
    let Some(role) = OrganizationRole::from_str(&input.role) else {
        return redirect_notice("invalid-role");
    };
    if role == OrganizationRole::Owner {
        return redirect_notice("invalid-role");
    }
    let result = service.change_member_role(user.organization.id, user.member_id, user.role, member_id, role).await;
    redirect_result(result, "role-updated")
}

pub async fn remove_member(Path(member_id): Path<i64>, State(service): State<Arc<OrganizationManagementService>>, CurrentUser(user): CurrentUser) -> Response {
    let result = service.remove_member(user.organization.id, user.member_id, user.role, member_id).await;
    redirect_result(result, "member-removed")
}

pub async fn revoke_invitation(Path(invitation_id): Path<i64>, State(service): State<Arc<OrganizationManagementService>>, CurrentUser(user): CurrentUser) -> Response {
    let result = service.revoke_invitation(user.organization.id, user.member_id, user.role, invitation_id).await;
    redirect_result(result, "invitation-revoked")
}

pub async fn create_invitation(State(service): State<Arc<OrganizationManagementService>>, CurrentUser(user): CurrentUser, headers: HeaderMap, Form(input): Form<CreateInvitationForm>) -> Response {
    let Some(role) = OrganizationRole::from_str(&input.role) else {
        return redirect_notice("invalid-role");
    };
    if role == OrganizationRole::Owner {
        return redirect_notice("invalid-role");
    }
    let created = match service.create_invitation(user.organization.id, user.member_id, user.role, &input.email, role).await {
        Ok(created) => created,
        Err(error) => return redirect_notice(management_error_notice(&error)),
    };

    let invitation_path = format!("/join/{}", created.code);
    let invitation_url = request_origin(&headers).map(|origin| format!("{origin}{invitation_path}")).unwrap_or(invitation_path);
    match create_template(&service, &user, "invitation-created", invitation_url).await {
        Ok(template) => {
            let mut response = template.into_response();
            response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            response
        }
        Err(error) => {
            tracing::error!(?error, organization_id = user.organization.id, "invitation was created but the members page could not be rendered");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

fn request_origin(headers: &HeaderMap) -> Option<String> {
    let source = headers.get(header::ORIGIN).or_else(|| headers.get(header::REFERER))?.to_str().ok()?;
    let url = url::Url::parse(source).ok()?;
    matches!(url.scheme(), "http" | "https").then(|| url.origin().ascii_serialization())
}

async fn create_template(service: &OrganizationManagementService, user: &AuthenticatedUser, notice: &str, invitation_url: String) -> Result<MembersTemplate, DatabaseError> {
    let (members, invitations) = service.list_members(user.organization.id).await?;
    Ok(MembersTemplate {
        app_name: APP_NAME,
        year: APP_YEAR,
        organization_name: user.organization.name.clone(),
        can_edit_profiles: user.role.can_edit_profiles(),
        can_manage_members: user.role.can_manage_organization(),
        members: members.into_iter().map(|member| member_row(member, user)).collect(),
        invitations: invitations.into_iter().map(invitation_row).collect(),
        notice: notice.to_owned(),
        invitation_url,
    })
}

fn member_row(member: DatabaseMember, user: &AuthenticatedUser) -> MemberRow {
    let is_self = member.id == user.member_id;
    let is_owner = member.role == OrganizationRole::Owner;
    let can_manage = user.role.can_manage_organization();
    let selected_role = member.role;
    MemberRow {
        id: member.id,
        email: member.email,
        role: role_label(member.role).to_owned(),
        joined_at: member.created_at.format("%Y-%m-%d").to_string(),
        is_self,
        can_change_role: can_manage && !is_self && !(user.role == OrganizationRole::Admin && is_owner),
        can_remove: can_manage && !is_self && !(user.role == OrganizationRole::Admin && is_owner),
        is_owner,
        role_options: [OrganizationRole::Member, OrganizationRole::Recruiter, OrganizationRole::Admin].into_iter().map(|role| RoleOption { value: role.as_str(), label: role_label(role), selected: role == selected_role }).collect(),
    }
}

fn invitation_row(invitation: DatabaseInvitation) -> InvitationRow {
    InvitationRow { id: invitation.id, email: invitation.email, role: role_label(invitation.role).to_owned(), expires_at: invitation.expires_at.format("%Y-%m-%d %H:%M UTC").to_string() }
}

fn role_label(role: OrganizationRole) -> &'static str {
    match role {
        OrganizationRole::Owner => "Owner",
        OrganizationRole::Admin => "Admin",
        OrganizationRole::Recruiter => "Recruiter",
        OrganizationRole::Member => "Member",
    }
}

fn redirect_result(result: Result<(), OrganizationManagementError>, success: &'static str) -> Response {
    match result {
        Ok(()) => redirect_notice(success),
        Err(error) => redirect_notice(management_error_notice(&error)),
    }
}

fn management_error_notice(error: &OrganizationManagementError) -> &'static str {
    match error {
        OrganizationManagementError::Forbidden => "forbidden",
        OrganizationManagementError::NotFound => "not-found",
        OrganizationManagementError::LastOwner => "last-owner",
        OrganizationManagementError::InvalidInput => "invalid-input",
        OrganizationManagementError::Conflict => "conflict",
        OrganizationManagementError::InvalidInvitation | OrganizationManagementError::EmailAlreadyExists | OrganizationManagementError::Database(_) => "operation-failed",
    }
}

fn notice_text(notice: &str) -> &'static str {
    match notice {
        "role-updated" => "Member role updated.",
        "member-removed" => "Member removed from the organization.",
        "invitation-revoked" => "Invitation revoked.",
        "invitation-created" => "Invitation created. Copy the link below; it will not be shown again.",
        "forbidden" => "You are not authorized to perform that action.",
        "not-found" => "The requested member or invitation was not found in this organization.",
        "last-owner" => "The organization's last owner cannot be removed or demoted.",
        "invalid-role" => "Choose a valid role. Ownership transfer is not available yet.",
        "invalid-input" => "Check the submitted information and try again.",
        "conflict" => "That invitation already exists or the operation conflicts with current organization data.",
        "operation-failed" => "The operation could not be completed. Please try again.",
        _ => "",
    }
}

fn redirect_notice(notice: &str) -> Response {
    let notice = match notice_text(notice) {
        "" => "operation-failed",
        _ => notice,
    };
    Redirect::to(&format!("/members?notice={notice}")).into_response()
}
