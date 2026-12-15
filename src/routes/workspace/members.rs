use askama::Template;
use askama_web::WebTemplate;
use axum::{
    Form,
    extract::{Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use serde::Deserialize;
use std::sync::Arc;

use crate::{
    auth::{AuthenticatedUser, CurrentUser},
    config::{APP_NAME, APP_YEAR},
    localization::Locale,
    services::member::{MemberError, MemberService},
    storage::{
        cache::CachedInvitation,
        database::{Member, Role},
    },
};

#[derive(Deserialize, Default)]
pub struct MembersQuery {
    notice: Option<String>,
}

#[derive(Template, WebTemplate)]
#[template(path = "workspace/members.html")]
pub struct MembersTemplate {
    app_name: &'static str,
    year: u16,
    locale: Locale,
    organization_name: String,
    can_edit_profiles: bool,
    can_manage_members: bool,
    members: Vec<MemberCard>,
    invitations: Vec<InvitationCard>,
    notice: String,
}

pub struct MemberCard {
    id: i64,
    email: String,
    role: String,
    role_class: &'static str,
    joined_at: String,
    is_self: bool,
    can_change_role: bool,
    can_remove: bool,
    is_owner: bool,
    role_options: Vec<RoleOption>,
}

pub struct RoleOption {
    value: &'static str,
    label: String,
    selected: bool,
}

pub struct InvitationCard {
    id: String,
    email: String,
    expires_at: String,
    code: String,
}

#[derive(Deserialize)]
pub struct ChangeRoleForm {
    role: String,
}

#[derive(Deserialize)]
pub struct CreateInvitationForm {
    email: String,
}

pub async fn get_page(State(service): State<Arc<MemberService>>, CurrentUser(user): CurrentUser, Query(query): Query<MembersQuery>, locale: Locale) -> Response {
    let notice = query.notice.as_deref().map(|notice| notice_text(notice, locale)).unwrap_or_default();
    match create_template(&service, &user, &notice, locale).await {
        Ok(template) => no_store(template.into_response()),
        Err(error) => {
            tracing::error!(?error, organization_id = user.organization.id, "failed to load organization members page");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

pub async fn change_role(Path(member_id): Path<i64>, State(service): State<Arc<MemberService>>, CurrentUser(user): CurrentUser, Form(input): Form<ChangeRoleForm>) -> Response {
    let Some(role) = Role::from_str(&input.role) else {
        return redirect_notice("invalid-role");
    };
    if role == Role::Owner {
        return redirect_notice("invalid-role");
    }
    let result = service.change_member_role(user.organization.id, user.member_id, user.role, member_id, role).await;
    redirect_result(result, "role-updated")
}

pub async fn remove_member(Path(member_id): Path<i64>, State(service): State<Arc<MemberService>>, CurrentUser(user): CurrentUser) -> Response {
    let result = service.remove_member(user.organization.id, user.member_id, user.role, member_id).await;
    redirect_result(result, "member-removed")
}

pub async fn revoke_invitation(Path(invitation_id): Path<String>, State(service): State<Arc<MemberService>>, CurrentUser(user): CurrentUser) -> Response {
    let result = service.revoke_invitation(user.organization.id, user.role, &invitation_id).await;
    redirect_result(result, "invitation-revoked")
}

pub async fn create_invitation(State(service): State<Arc<MemberService>>, CurrentUser(user): CurrentUser, locale: Locale, Form(input): Form<CreateInvitationForm>) -> Response {
    if let Err(error) = service.create_invitation(user.organization.id, user.member_id, user.role, &input.email, Role::Member).await {
        return redirect_notice(management_error_notice(&error));
    }

    let notice = notice_text("invitation-created", locale);
    match create_template(&service, &user, &notice, locale).await {
        Ok(template) => no_store(template.into_response()),
        Err(error) => {
            tracing::error!(?error, organization_id = user.organization.id, "invitation was created but the members page could not be rendered");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn create_template(service: &MemberService, user: &AuthenticatedUser, notice: &str, locale: Locale) -> Result<MembersTemplate, MemberError> {
    let (members, invitations) = service.list_members(user.organization.id).await?;
    let members = members.into_iter().map(|member| member_card(member, user, locale)).collect();
    let invitations = invitations.into_iter().map(invitation_card).collect();

    Ok(MembersTemplate { app_name: APP_NAME, year: APP_YEAR, locale, organization_name: user.organization.name.clone(), can_edit_profiles: user.role.can_edit_profiles(), can_manage_members: user.role.can_manage_organization(), members, invitations, notice: notice.to_owned() })
}

fn member_card(member: Member, user: &AuthenticatedUser, locale: Locale) -> MemberCard {
    let is_self = member.id == user.member_id;
    let is_owner = member.role == Role::Owner;
    let can_manage = user.role.can_manage_organization();

    MemberCard {
        id: member.id,
        email: member.email,
        role: role_label(member.role, locale),
        role_class: role_class(member.role),
        joined_at: member.created_at.format("%Y-%m-%d").to_string(),
        is_self,
        can_change_role: can_manage && !is_self && !(user.role == Role::Admin && is_owner),
        can_remove: can_manage && !is_self && !(user.role == Role::Admin && is_owner),
        is_owner,
        role_options: [Role::Member, Role::Recruiter, Role::Admin].into_iter().map(|role| RoleOption { value: role.as_str(), label: role_label(role, locale), selected: role == member.role }).collect(),
    }
}

fn invitation_card(invitation: CachedInvitation) -> InvitationCard {
    InvitationCard { id: invitation.id, email: invitation.email, expires_at: invitation.expires_at.format("%Y-%m-%d %H:%M UTC").to_string(), code: invitation.code }
}

fn role_label(role: Role, locale: Locale) -> String {
    let key = match role {
        Role::Owner => "members.role.owner",
        Role::Admin => "members.role.admin",
        Role::Recruiter => "members.role.recruiter",
        Role::Member => "members.role.member",
    };
    locale.text(key)
}

fn role_class(role: Role) -> &'static str {
    match role {
        Role::Owner => "owner",
        Role::Admin => "admin",
        Role::Recruiter => "recruiter",
        Role::Member => "member",
    }
}

fn redirect_result(result: Result<(), MemberError>, success: &'static str) -> Response {
    match result {
        Ok(()) => redirect_notice(success),
        Err(error) => redirect_notice(management_error_notice(&error)),
    }
}

fn management_error_notice(error: &MemberError) -> &'static str {
    match error {
        MemberError::Forbidden => "forbidden",
        MemberError::NotFound => "not-found",
        MemberError::LastOwner => "last-owner",
        MemberError::InvalidInput => "invalid-input",
        MemberError::Conflict => "conflict",
        MemberError::Database(_) | MemberError::Cache(_) => "operation-failed",
    }
}

fn notice_text(notice: &str, locale: Locale) -> String {
    let key = match notice {
        "role-updated" => "members.notice.roleUpdated",
        "member-removed" => "members.notice.memberRemoved",
        "invitation-revoked" => "members.notice.invitationRevoked",
        "invitation-created" => "members.notice.invitationCreated",
        "forbidden" => "members.notice.forbidden",
        "not-found" => "members.notice.notFound",
        "last-owner" => "members.notice.lastOwner",
        "invalid-role" => "members.notice.invalidRole",
        "invalid-input" => "members.notice.invalidInput",
        "conflict" => "members.notice.conflict",
        "operation-failed" => "members.notice.operationFailed",
        _ => return String::new(),
    };
    locale.text(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_invitation_renders_its_role_and_cached_code() {
        let code = "a".repeat(32);
        let template = MembersTemplate {
            app_name: APP_NAME,
            year: APP_YEAR,
            locale: Locale::English,
            organization_name: "Example Organization".to_owned(),
            can_edit_profiles: true,
            can_manage_members: true,
            members: Vec::new(),
            invitations: vec![InvitationCard { id: "invitation-id".to_owned(), email: "invitee@example.com".to_owned(), expires_at: "2026-12-11 20:00 UTC".to_owned(), code: code.clone() }],
            notice: String::new(),
        };

        let html = template.render().unwrap();

        assert!(html.contains("role-pending"));
        assert!(html.contains("Pending"));
        assert!(html.contains(&code));
        assert!(html.find("invitee@example.com").unwrap() < html.find(&code).unwrap());
        assert!(html.find(&code).unwrap() < html.find("role-pending").unwrap());
    }
}

fn redirect_notice(notice: &str) -> Response {
    let notice = match notice {
        "role-updated" | "member-removed" | "invitation-revoked" | "invitation-created" | "forbidden" | "not-found" | "last-owner" | "invalid-role" | "invalid-input" | "conflict" | "operation-failed" => notice,
        _ => "operation-failed",
    };
    Redirect::to(&format!("/members?notice={notice}")).into_response()
}

fn no_store(mut response: Response) -> Response {
    response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}
