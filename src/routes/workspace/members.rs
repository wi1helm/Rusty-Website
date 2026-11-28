use askama::Template;
use askama_web::WebTemplate;
use axum::{
    Form,
    extract::{Query, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use serde::Deserialize;
use std::sync::Arc;

use crate::{
    auth::{AuthenticatedUser, CurrentUser},
    config::{APP_NAME, APP_YEAR},
    services::{
        rate_limiter::RateLimitError,
        registration::{PendingInvitation, RegistrationError, RegistrationService},
    },
    storage::database::DatabaseMember,
};

#[derive(Template, WebTemplate)]
#[template(path = "workspace/members.html")]
struct MembersTemplate {
    app_name: &'static str,
    year: u16,
    organization_name: String,
    members: Vec<MemberView>,
    invitations: Vec<InvitationView>,
    can_manage_invitations: bool,
    show_notice: bool,
    notice_kind: &'static str,
    notice_message: &'static str,
}

struct MemberView {
    email: String,
    role: &'static str,
    joined_at: String,
}

struct InvitationView {
    email: String,
    code: String,
    expires_at: String,
}

#[derive(Deserialize)]
pub(super) struct MembersQuery {
    notice: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct InvitationRequest {
    email: String,
}

#[derive(Clone, Copy)]
struct PageNotice {
    kind: &'static str,
    message: &'static str,
}

const NOTICE_CREATED: PageNotice = PageNotice { kind: "success", message: "Invitation created. Share the email-bound code below with its recipient." };
const NOTICE_INVALID_EMAIL: PageNotice = PageNotice { kind: "error", message: "Enter a valid email address." };
const NOTICE_EMAIL_REGISTERED: PageNotice = PageNotice { kind: "error", message: "That email address already belongs to an account." };
const NOTICE_FORBIDDEN: PageNotice = PageNotice { kind: "error", message: "Only owners and admins can create invitations." };
const NOTICE_RATE_LIMITED: PageNotice = PageNotice { kind: "error", message: "Too many invitation requests. Please try again later." };
const NOTICE_UNAVAILABLE: PageNotice = PageNotice { kind: "error", message: "The invitation could not be created right now. Please try again." };

pub async fn get_page(State(service): State<Arc<RegistrationService>>, CurrentUser(user): CurrentUser, Query(query): Query<MembersQuery>) -> Response {
    let notice = match query.notice.as_deref() {
        Some("created") => Some(NOTICE_CREATED),
        Some("invalid-email") => Some(NOTICE_INVALID_EMAIL),
        Some("email-registered") => Some(NOTICE_EMAIL_REGISTERED),
        Some("forbidden") => Some(NOTICE_FORBIDDEN),
        Some("rate-limited") => Some(NOTICE_RATE_LIMITED),
        Some("unavailable") => Some(NOTICE_UNAVAILABLE),
        _ => None,
    };

    match render_page(&service, &user, notice).await {
        Ok(response) => response,
        Err(status) => status.into_response(),
    }
}

pub async fn create_invitation(State(service): State<Arc<RegistrationService>>, CurrentUser(user): CurrentUser, Form(request): Form<InvitationRequest>) -> Response {
    if !crate::api::validation::is_valid_email(&request.email) {
        return match render_page(&service, &user, Some(NOTICE_INVALID_EMAIL)).await {
            Ok(mut response) => {
                *response.status_mut() = StatusCode::BAD_REQUEST;
                response
            }
            Err(status) => status.into_response(),
        };
    }

    match service.create_invitation(&user, request.email).await {
        Ok(_) => Redirect::to("/members?notice=created").into_response(),
        Err(RegistrationError::EmailAlreadyRegistered) => render_error_page(&service, &user, StatusCode::CONFLICT, NOTICE_EMAIL_REGISTERED, None).await,
        Err(RegistrationError::InvitationPermissionDenied) => render_error_page(&service, &user, StatusCode::FORBIDDEN, NOTICE_FORBIDDEN, None).await,
        Err(RegistrationError::RateLimit(RateLimitError::Exceeded { retry_after, .. })) => render_error_page(&service, &user, StatusCode::TOO_MANY_REQUESTS, NOTICE_RATE_LIMITED, Some(retry_after)).await,
        Err(error @ RegistrationError::RateLimit(RateLimitError::Unavailable)) | Err(error @ RegistrationError::Cache(_)) => {
            tracing::error!(?error, organization_id = user.organization.id, "invitation service unavailable");
            render_error_page(&service, &user, StatusCode::SERVICE_UNAVAILABLE, NOTICE_UNAVAILABLE, None).await
        }
        Err(error) => {
            tracing::error!(?error, organization_id = user.organization.id, "failed to create organization invitation");
            render_error_page(&service, &user, StatusCode::INTERNAL_SERVER_ERROR, NOTICE_UNAVAILABLE, None).await
        }
    }
}

async fn render_error_page(service: &RegistrationService, user: &AuthenticatedUser, status: StatusCode, notice: PageNotice, retry_after: Option<std::time::Duration>) -> Response {
    let mut response = match render_page(service, user, Some(notice)).await {
        Ok(response) => response,
        Err(status) => return status.into_response(),
    };
    *response.status_mut() = status;
    if let Some(retry_after) = retry_after {
        let seconds = retry_after.as_secs().saturating_add(u64::from(retry_after.subsec_nanos() > 0)).max(1).to_string();
        if let Ok(value) = HeaderValue::from_str(&seconds) {
            response.headers_mut().insert(header::RETRY_AFTER, value);
        }
    }
    response
}

async fn render_page(service: &RegistrationService, user: &AuthenticatedUser, notice: Option<PageNotice>) -> Result<Response, StatusCode> {
    let members = match service.list_members(user).await {
        Ok(members) => members.into_iter().map(member_view).collect(),
        Err(error) => {
            tracing::error!(?error, organization_id = user.organization.id, "failed to load organization members");
            return Err(StatusCode::INTERNAL_SERVER_ERROR);
        }
    };

    let invitations = match service.list_pending_invitations(user).await {
        Ok(invitations) => Some(invitations),
        Err(RegistrationError::InvitationPermissionDenied) => None,
        Err(error) => {
            tracing::error!(?error, organization_id = user.organization.id, "failed to load organization invitations");
            return Err(if matches!(error, RegistrationError::Cache(_)) { StatusCode::SERVICE_UNAVAILABLE } else { StatusCode::INTERNAL_SERVER_ERROR });
        }
    };

    let can_manage_invitations = invitations.is_some();
    let invitations = invitations.unwrap_or_default().into_iter().map(invitation_view).collect();
    let notice = notice.unwrap_or(PageNotice { kind: "", message: "" });

    Ok(MembersTemplate { app_name: APP_NAME, year: APP_YEAR, organization_name: user.organization.name.clone(), members, invitations, can_manage_invitations, show_notice: !notice.message.is_empty(), notice_kind: notice.kind, notice_message: notice.message }.into_response())
}

fn member_view(member: DatabaseMember) -> MemberView {
    MemberView { email: member.email, role: member.role.as_str(), joined_at: member.created_at.format("%Y-%m-%d %H:%M UTC").to_string() }
}

fn invitation_view(invitation: PendingInvitation) -> InvitationView {
    InvitationView { email: invitation.email, code: invitation.code, expires_at: invitation.expires_at.format("%Y-%m-%d %H:%M UTC").to_string() }
}
