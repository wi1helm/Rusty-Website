use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::StatusCode,
    response::Response,
    routing::post,
};
use serde::{Deserialize, Serialize};

use crate::{
    Context,
    api::{
        error::{ApiErrorCode, api_error, validation_error},
        response::api_success,
    },
    auth::{CurrentUser, middleware::session_required},
    middleware::rate_limit::ip_limited,
    services::{
        member::{MemberError, MemberService},
        rate_limiter::EndpointIpPolicy,
    },
    storage::database::Role,
};

#[derive(Deserialize)]
struct CreateInvitationRequest {
    email: String,
}

#[derive(Deserialize)]
struct ChangeRoleRequest {
    role: String,
}

#[derive(Deserialize)]
struct EmptyRequest {}

#[derive(Serialize)]
struct EmptyData {}

pub(super) fn router(context: Context) -> Router<Context> {
    let protected = Router::new().route("/invitations", ip_limited(post(create_invitation).layer(DefaultBodyLimit::max(16 * 1024)), context.rate_limiter.clone(), EndpointIpPolicy::AccountOnboarding)).route("/invitations/{invitation_id}/revoke", post(revoke_invitation)).route("/{member_id}/role", post(change_role)).route("/{member_id}/remove", post(remove_member));

    session_required(protected, &context)
}

async fn create_invitation(State(service): State<Arc<MemberService>>, CurrentUser(user): CurrentUser, Json(input): Json<CreateInvitationRequest>) -> Response {
    match service.create_invitation(user.organization.id, user.member_id, user.role, &input.email, Role::Member).await {
        Ok(()) => api_success(StatusCode::OK, EmptyData {}),
        Err(MemberError::InvalidInput) => validation_error("Enter a valid email address.", "validation.email", &[("email", "Enter a valid email address.", "validation.email")]),
        Err(error) => member_error(error, "failed to create organization invitation"),
    }
}

async fn change_role(Path(member_id): Path<i64>, State(service): State<Arc<MemberService>>, CurrentUser(user): CurrentUser, Json(input): Json<ChangeRoleRequest>) -> Response {
    let Some(role) = Role::from_str(&input.role) else {
        return validation_error("Choose a valid member role.", "validation.member.role", &[("role", "Choose a valid member role.", "validation.member.role")]);
    };
    if role == Role::Owner {
        return validation_error("Choose a valid member role.", "validation.member.role", &[("role", "Members cannot be assigned the owner role.", "validation.member.ownerRole")]);
    }

    match service.change_member_role(user.organization.id, user.member_id, user.role, member_id, role).await {
        Ok(()) => api_success(StatusCode::OK, EmptyData {}),
        Err(error) => member_error(error, "failed to change organization member role"),
    }
}

async fn remove_member(Path(member_id): Path<i64>, State(service): State<Arc<MemberService>>, CurrentUser(user): CurrentUser, Json(_input): Json<EmptyRequest>) -> Response {
    match service.remove_member(user.organization.id, user.member_id, user.role, member_id).await {
        Ok(()) => api_success(StatusCode::OK, EmptyData {}),
        Err(error) => member_error(error, "failed to remove organization member"),
    }
}

async fn revoke_invitation(Path(invitation_id): Path<String>, State(service): State<Arc<MemberService>>, CurrentUser(user): CurrentUser, Json(_input): Json<EmptyRequest>) -> Response {
    match service.revoke_invitation(user.organization.id, user.role, &invitation_id).await {
        Ok(()) => api_success(StatusCode::OK, EmptyData {}),
        Err(error) => member_error(error, "failed to revoke organization invitation"),
    }
}

fn member_error(error: MemberError, message: &'static str) -> Response {
    match error {
        MemberError::Forbidden => api_error(StatusCode::FORBIDDEN, ApiErrorCode::Forbidden, "You are not allowed to perform this action.", "api.error.forbidden"),
        MemberError::NotFound => api_error(StatusCode::NOT_FOUND, ApiErrorCode::NotFound, "The requested member or invitation was not found.", "members.notice.notFound"),
        MemberError::LastOwner => api_error(StatusCode::CONFLICT, ApiErrorCode::Conflict, "The organization's last owner cannot be removed or demoted.", "api.members.lastOwner"),
        MemberError::InvalidInput => validation_error("Check the submitted information.", "validation.request.check", &[("email", "Enter a valid email address.", "validation.email")]),
        MemberError::Conflict => api_error(StatusCode::CONFLICT, ApiErrorCode::Conflict, "An invitation already exists or an account already uses this email.", "api.members.conflict"),
        MemberError::Database(error) => {
            tracing::error!(?error, operation = message, "member management database operation failed");
            api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::Server, "Something went wrong. Please try again.", "api.error.generic")
        }
        MemberError::Cache(error) => {
            tracing::error!(?error, operation = message, "member management invitation store operation failed");
            api_error(StatusCode::SERVICE_UNAVAILABLE, ApiErrorCode::Server, "Invitations are temporarily unavailable. Please try again shortly.", "api.invitation.unavailable")
        }
    }
}
