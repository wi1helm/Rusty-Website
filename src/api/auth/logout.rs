use std::sync::Arc;

use axum::{Json, extract::State, http::StatusCode, response::Response};
use axum_extra::extract::cookie::CookieJar;
use serde::Deserialize;

use crate::{
    api::error::{ApiErrorCode, api_error},
    api::response::{ApiRedirectResponse, api_success},
    auth::cookie::expire_session_cookie,
    auth::session::SessionManager,
    config::CookieConfig,
};

#[derive(Deserialize)]
pub(super) struct LogoutRequest {}

pub async fn logout(State(session_manager): State<Arc<SessionManager>>, State(cookies): State<CookieConfig>, jar: CookieJar, Json(_input): Json<LogoutRequest>) -> Response {
    let Some(session_cookie) = jar.get("session") else {
        return api_error(StatusCode::UNAUTHORIZED, ApiErrorCode::Unauthorized, "Please sign in to continue.", "api.error.signInRequired");
    };

    if let Err(error) = session_manager.delete(session_cookie.value()).await {
        tracing::error!(?error, "failed to delete server-side session during logout");
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::Server, "Something went wrong. Please try again.", "api.error.generic");
    }

    expire_session_cookie(api_success(StatusCode::OK, ApiRedirectResponse::redirect_to("/login")), &cookies)
}
