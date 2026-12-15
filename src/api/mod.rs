use crate::Context;
use axum::{
    Router,
    extract::Request,
    http::{Method, StatusCode, header},
    middleware::{self, Next},
    response::Response,
    routing::MethodRouter,
};
use std::sync::Arc;

use crate::services::rate_limiter::{EndpointIpPolicy, RateLimiter};

mod auth;
pub mod error;
mod join;
mod members;
mod organizations;
mod profile;
pub(crate) mod response;
pub(crate) mod validation;

#[derive(Clone)]
pub(crate) struct ApiRequest;

pub(crate) async fn mark_as_api_request(mut request: Request, next: Next) -> Response {
    request.extensions_mut().insert(ApiRequest);
    next.run(request).await
}

async fn require_json_content_type(request: Request, next: Next) -> Response {
    let is_mutating = matches!(*request.method(), Method::POST | Method::PUT | Method::PATCH | Method::DELETE);
    let is_image_upload = request.uri().path().ends_with("/profile/image");
    if is_mutating && !is_image_upload {
        let is_json = request.headers().get(header::CONTENT_TYPE).and_then(|value| value.to_str().ok()).and_then(|value| value.split(';').next()).is_some_and(|media_type| media_type.trim().eq_ignore_ascii_case("application/json"));
        if !is_json {
            return error::api_error(StatusCode::UNSUPPORTED_MEDIA_TYPE, error::ApiErrorCode::Validation, "Mutating API requests must use application/json.", "api.error.jsonRequired");
        }
    }

    next.run(request).await
}

/// Builds the `/api/*` routes.
///
/// Returns a `Router<Context>` rather than a fully built `Router` because
/// this is nested into the top-level router, which is the one that
/// actually attaches `Context` via `.with_state(...)`.
pub fn router(context: Context) -> Router<Context> {
    Router::new()
        // Each domain router chooses the appropriate access requirement for its endpoints.
        .nest("/auth", auth::router(context.clone()))
        .nest("/organizations", organizations::router(context.clone()))
        .merge(join::router(context.clone()))
        .nest("/members", members::router(context.clone()))
        .nest("/profile", profile::router(context))
        .layer(middleware::from_fn(require_json_content_type))
        .layer(middleware::from_fn(mark_as_api_request))
}

/// Registers an API route with an explicit IP rate-limit policy.
pub(super) fn rate_limited_api_route(path: &'static str, methods: MethodRouter<Context>, limiter: Arc<RateLimiter>, policy: EndpointIpPolicy) -> Router<Context> {
    Router::new().route(path, crate::middleware::rate_limit::ip_limited(methods, limiter, policy))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, routing::post};
    use tower::ServiceExt;

    fn app() -> Router {
        Router::new().route("/api/test", post(|| async { response::api_success(StatusCode::OK, serde_json::json!({})) })).route("/api/profile/image", post(|| async { response::api_success(StatusCode::OK, serde_json::json!({})) })).layer(middleware::from_fn(require_json_content_type))
    }

    #[tokio::test]
    async fn rejects_mutating_api_requests_without_json_content_type() {
        let response = app().oneshot(axum::http::Request::builder().method(Method::POST).uri("/api/test").body(Body::empty()).unwrap()).await.unwrap();

        assert_eq!(response.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["ok"], false);
        assert_eq!(body["error"]["code"], "VALIDATION");
    }

    #[tokio::test]
    async fn accepts_json_content_type_with_parameters() {
        let response = app().oneshot(axum::http::Request::builder().method(Method::POST).uri("/api/test").header(header::CONTENT_TYPE, "application/json; charset=utf-8").body(Body::from("{}")).unwrap()).await.unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body, serde_json::json!({"ok": true, "data": {}}));
    }

    #[tokio::test]
    async fn multipart_profile_image_route_is_exempt_from_json_content_type() {
        let response = app().oneshot(axum::http::Request::builder().method(Method::POST).uri("/api/profile/image").header(header::CONTENT_TYPE, "multipart/form-data; boundary=example").body(Body::empty()).unwrap()).await.unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }
}
