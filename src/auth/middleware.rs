use crate::api::error::{ApiErrorCode, api_error};
use crate::auth::cookie::expire_session_cookie;
use crate::auth::session::SessionError;
use crate::auth::session::SessionManager;
use crate::auth::{AssociatedOrganization, AuthenticatedUser};
use crate::storage::database::MemberRepository;
use crate::{Context, api, config::CookieConfig};
use axum::{
    Router,
    extract::{FromRef, Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
};
use axum_extra::extract::cookie::CookieJar;
use std::sync::Arc;

/// The database and session store required only while authenticating requests.
#[derive(Clone)]
pub struct AuthState {
    members: Arc<dyn MemberRepository>,
    session_manager: Arc<SessionManager>,
    cookies: CookieConfig,
}

impl FromRef<Context> for AuthState {
    fn from_ref(context: &Context) -> Self {
        Self { members: context.member_repository.clone(), session_manager: context.session_manager.clone(), cookies: context.cookies.clone() }
    }
}

/// Applies the session requirement to a group of routes.
pub(crate) fn session_required(router: Router<Context>, context: &Context) -> Router<Context> {
    let auth_state = AuthState::from_ref(context);
    router.layer(middleware::from_fn_with_state(auth_state, require_session))
}

/// Authentication middleware for routes that require a valid session.
///
/// The browser only sends the session ID in the `session` cookie. The actual
/// session data remains server-side in the session store (Redis as of writing).
///
/// The middleware is responsible for:
/// - reading the session cookie
/// - looking up the session in the session store
/// - rejecting requests that are not authenticated
/// - resolving the organization associated with the authenticated session
/// - constructing the application-level `AuthenticatedUser` context
/// - putting the authenticated user context into request extensions
/// - passing authenticated requests to the actual route handler
///
/// This keeps authentication and session-store details out of individual
/// session-required handlers.
///
/// A handler such as `dashboard` can simply extract `CurrentUser` and access
/// the authenticated member and organization without knowing anything about
/// cookies, Redis, or the underlying `Session` type.
///
/// Note: this middleware should only be applied to session-required routes.
pub async fn require_session(State(state): State<AuthState>, jar: CookieJar, mut request: Request, next: Next) -> Response {
    let is_api_request = request.extensions().get::<api::ApiRequest>().is_some();

    // The session cookie contains the ID of the server-side session.
    //
    // The cookie itself does not contain the authenticated member or
    // organization information. It only gives us the identifier we need to
    // look up the server-side session.
    //
    // No cookie means there is no session ID that we can use to authenticate
    // the request, so send the user to the login page.
    let Some(cookie) = jar.get("session") else {
        return create_authentication_response(is_api_request, StatusCode::UNAUTHORIZED, ApiErrorCode::Unauthorized, "Please sign in to continue.", "api.error.signInRequired");
    };

    let session_id = cookie.value();

    // Look up the session using the ID supplied by the browser.
    //
    // The session itself is stored server-side. A successfully retrieved
    // session establishes which member and organization this request belongs
    // to.
    let session = match state.session_manager.get(session_id).await {
        // The session exists and was successfully loaded.
        //
        // Authentication has succeeded. We continue below and use the session
        // to construct the application-level authenticated user context.
        Ok(Some(session)) => session,

        // The session store lookup succeeded, but there is no session with
        // this ID.
        //
        // This can happen when:
        // - the session expired
        // - the user logged out
        // - the session was deleted
        // - the cookie contains an invalid or old session ID
        //
        // This is not a server error. From the application's perspective,
        // the request simply isn't authenticated anymore.
        Ok(None) => {
            let response = create_authentication_response(is_api_request, StatusCode::UNAUTHORIZED, ApiErrorCode::Unauthorized, "Please sign in to continue.", "api.error.signInRequired");
            return expire_session_cookie(response, &state.cookies);
        }

        // The session store itself could not be accessed.
        //
        // This is different from `Ok(None)`: we don't know whether the user
        // actually has a valid session because the server failed to check.
        //
        // Cache errors are generally expected to be transient infrastructure
        // problems, such as Redis being unavailable or a connection timing
        // out.
        Err(SessionError::Cache(error)) => {
            tracing::warn!("session cache error during authentication: {error}");
            return create_authentication_response(is_api_request, StatusCode::SERVICE_UNAVAILABLE, ApiErrorCode::Server, "The service is temporarily unavailable. Please try again.", "api.error.unavailable");
        }

        // The session data existed, but we could not deserialize it.
        //
        // This is more serious than a normal cache failure. It could indicate
        // corrupted data or that the format of stored sessions has changed
        // without handling old sessions.
        Err(SessionError::Serialization(error)) => {
            // The session ID is effectively a bearer credential. Someone who
            // obtains a valid session ID may be able to authenticate as that
            // user.
            //
            // IMPORTANT: Do not log the session ID. Application logs could
            // potentially be accessed by people or systems that should not
            // have access to authentication credentials.
            tracing::error!("session serialization error during authentication: {error}");
            return create_authentication_response(is_api_request, StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::Server, "Something went wrong. Please try again.", "api.error.generic");
        }
    };

    // The session is valid, so authentication has succeeded.
    //
    // The session is an internal authentication/session-store representation.
    // It is intentionally not exposed to downstream handlers.
    //
    // Instead, resolve the organization referenced by the session and create
    // the application-level authentication context that handlers actually
    // need.
    let member_with_organization = match state.members.find_member_with_organization_by_member_id(session.member_id).await {
        // The member and its organization both exist.
        //
        // The INNER JOIN used by the database query guarantees that this
        // represents a valid member-organization relationship.
        Ok(Some(member_with_organization)) => member_with_organization,

        // The session references a member that no longer exists.
        //
        // This can happen when the member was deleted, for example as a result
        // of their organization being deleted. The session is therefore stale
        // and cannot be used to construct an authenticated request context.
        Ok(None) => {
            tracing::warn!(member_id = session.member_id, "authenticated session references a missing member");
            if let Err(error) = state.session_manager.delete(&session.id).await {
                tracing::warn!(?error, member_id = session.member_id, "failed to delete stale session");
            }
            let response = create_authentication_response(is_api_request, StatusCode::UNAUTHORIZED, ApiErrorCode::Unauthorized, "Please sign in to continue.", "api.error.signInRequired");
            return expire_session_cookie(response, &state.cookies);
        }

        // The database lookup failed, so we cannot determine whether the
        // authenticated member still exists or which organization they belong to.
        Err(error) => {
            tracing::error!(?error, member_id = session.member_id, "failed to load member and organization for authenticated request");
            return create_authentication_response(is_api_request, StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::Server, "Something went wrong. Please try again.", "api.error.generic");
        }
    };

    // Construct the application-level authenticated request context.
    //
    // `Session` remains an internal authentication concern. Downstream
    // handlers receive `AuthenticatedUser` instead, which contains only the
    // identity and organization context they need.
    let authenticated_user = AuthenticatedUser { member_id: member_with_organization.member.id, role: member_with_organization.member.role, organization: AssociatedOrganization { id: member_with_organization.organization.id, name: member_with_organization.organization.name } };

    // Store the authenticated user context in the request's extensions so
    // downstream handlers can extract it without needing to read the session
    // cookie, access Redis, or query the organization themselves.
    request.extensions_mut().insert(authenticated_user);

    // Authentication and request-context resolution are complete.
    //
    // Pass the request to the next middleware or the final route handler.
    next.run(request).await
}

fn create_authentication_response(is_api_request: bool, status: StatusCode, code: ApiErrorCode, message: &'static str, message_key: &'static str) -> Response {
    if is_api_request {
        return api_error(status, code, message, message_key);
    }
    if status == StatusCode::UNAUTHORIZED {
        return Redirect::to("/login").into_response();
    }
    status.into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{
        cache::{CacheError, SessionRepository},
        database::{CreateMemberError, DatabaseError, Member, MemberCredentials, MemberManagementOutcome, MemberRepository, MemberWithOrganization, NewMember, Role},
    };
    use async_trait::async_trait;
    use axum::{
        Router,
        body::Body,
        http::{Request, StatusCode, header},
        middleware,
        routing::get,
    };
    use std::{collections::HashMap, sync::Mutex, time::Duration};
    use tower::ServiceExt;

    #[derive(Default)]
    struct MemoryCache {
        sessions: Mutex<HashMap<String, Vec<u8>>>,
    }

    #[async_trait]
    impl SessionRepository for MemoryCache {
        async fn get_session(&self, key: &str) -> Result<Option<Vec<u8>>, CacheError> {
            Ok(self.sessions.lock().unwrap().get(key).cloned())
        }

        async fn store_session(&self, key: &str, value: &[u8], _ttl: Duration) -> Result<(), CacheError> {
            self.sessions.lock().unwrap().insert(key.to_owned(), value.to_vec());
            Ok(())
        }

        async fn delete_session(&self, key: &str) -> Result<(), CacheError> {
            self.sessions.lock().unwrap().remove(key);
            Ok(())
        }
    }

    struct EmptyMembers;

    #[async_trait]
    impl MemberRepository for EmptyMembers {
        async fn create_invited_member(&self, _organization_id: i64, _member: NewMember) -> Result<i64, CreateMemberError> {
            Err(CreateMemberError::MemberAlreadyExists)
        }

        async fn find_member_credentials_by_email(&self, _email: &str) -> Result<Option<MemberCredentials>, DatabaseError> {
            Ok(None)
        }

        async fn find_member_with_organization_by_member_id(&self, _member_id: i64) -> Result<Option<MemberWithOrganization>, DatabaseError> {
            Ok(None)
        }

        async fn find_members_by_organization_id(&self, _organization_id: i64) -> Result<Vec<Member>, DatabaseError> {
            Ok(Vec::new())
        }

        async fn update_member_role(&self, _organization_id: i64, _actor_id: i64, _target_member_id: i64, _role: Role) -> Result<MemberManagementOutcome, DatabaseError> {
            Ok(MemberManagementOutcome::NotFound)
        }

        async fn remove_member(&self, _organization_id: i64, _actor_id: i64, _target_member_id: i64) -> Result<MemberManagementOutcome, DatabaseError> {
            Ok(MemberManagementOutcome::NotFound)
        }
    }

    fn session_router(state: AuthState) -> Router {
        let api_router = Router::new().route("/api/private", get(|| async { StatusCode::NO_CONTENT })).layer(middleware::from_fn_with_state(state.clone(), require_session)).layer(middleware::from_fn(crate::api::mark_as_api_request));

        Router::new().route("/private", get(|| async { StatusCode::NO_CONTENT })).layer(middleware::from_fn_with_state(state, require_session)).merge(api_router)
    }

    fn auth_state(cache: Arc<MemoryCache>) -> AuthState {
        AuthState { members: Arc::new(EmptyMembers), session_manager: Arc::new(SessionManager::new(cache)), cookies: CookieConfig { secure: false, http_only: true, same_site: crate::config::CookieSameSite::Lax } }
    }

    async fn request_private(cookie: Option<&str>) -> Response {
        request_private_path("/private", cookie).await
    }

    async fn request_private_path(path: &str, cookie: Option<&str>) -> Response {
        request_private_path_with_state(path, cookie, auth_state(Arc::new(MemoryCache::default()))).await
    }

    async fn request_private_path_with_state(path: &str, cookie: Option<&str>, state: AuthState) -> Response {
        let mut request = Request::builder().uri(path);
        if let Some(cookie) = cookie {
            request = request.header(header::COOKIE, cookie);
        }

        session_router(state).oneshot(request.body(Body::empty()).unwrap()).await.unwrap()
    }

    #[tokio::test]
    async fn session_required_route_redirects_when_session_cookie_is_missing() {
        let response = request_private(None).await;

        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(response.headers()[header::LOCATION], "/login");
    }

    #[tokio::test]
    async fn session_required_route_redirects_when_session_does_not_exist() {
        let response = request_private(Some("session=unknown-session")).await;

        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(response.headers()[header::LOCATION], "/login");
        assert!(response.headers()[header::SET_COOKIE].to_str().unwrap().contains("Max-Age=0"));
    }

    #[tokio::test]
    async fn deleted_member_session_is_removed_and_cookie_is_expired() {
        let cache = Arc::new(MemoryCache::default());
        let session_manager = Arc::new(SessionManager::new(cache.clone()));
        let session = session_manager.create(42).await.unwrap();
        let state = AuthState { members: Arc::new(EmptyMembers), session_manager, cookies: CookieConfig { secure: false, http_only: true, same_site: crate::config::CookieSameSite::Lax } };

        let response = request_private_path_with_state("/private", Some(&format!("session={}", session.id)), state).await;

        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(response.headers()[header::LOCATION], "/login");
        assert!(response.headers()[header::SET_COOKIE].to_str().unwrap().contains("Max-Age=0"));
        assert!(!cache.sessions.lock().unwrap().contains_key(&format!("session:{}", session.id)));
    }

    #[tokio::test]
    async fn session_required_api_returns_a_structured_unauthorized_error() {
        let response = request_private_path("/api/private", None).await;

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["ok"], false);
        assert_eq!(body["error"]["code"], "UNAUTHORIZED");
    }
}
