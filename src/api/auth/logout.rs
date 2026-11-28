use std::sync::Arc;

use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
};
use axum_extra::extract::cookie::CookieJar;

use crate::{
    api::error::{ApiErrorCode, api_error},
    auth::cookie::expire_session_cookie,
    auth::session::SessionManager,
    config::CookieConfig,
};

pub async fn logout(State(session_manager): State<Arc<SessionManager>>, State(cookies): State<CookieConfig>, jar: CookieJar) -> Response {
    let Some(session_cookie) = jar.get("session") else {
        return api_error(StatusCode::UNAUTHORIZED, ApiErrorCode::AuthenticationRequired, "Please sign in to continue.");
    };

    if let Err(error) = session_manager.delete(session_cookie.value()).await {
        tracing::error!(?error, "failed to delete server-side session during logout");
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::ServerError, "Something went wrong. Please try again.");
    }

    expire_session_cookie(Redirect::to("/login").into_response(), &cookies)
}
