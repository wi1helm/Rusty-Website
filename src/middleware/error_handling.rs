use axum::{
    extract::Request,
    http::{StatusCode, header},
    middleware::Next,
    response::Response,
};

const API_PATH: &str = "/api";

/// Normalizes API failures into the application's structured JSON format.
pub(crate) async fn normalize_api_errors(request: Request, next: Next) -> Response {
    let path = request.uri().path();
    let is_api_request = path == API_PATH || path.starts_with("/api/");
    let response = next.run(request).await;

    if is_api_request { crate::api::error::normalize_error_response(response).await } else { response }
}

/// Renders browser HTML error pages for requests that prefer HTML responses.
pub(crate) async fn normalize_browser_errors(request: Request, next: Next) -> Response {
    let locale = crate::localization::Locale::from_headers(request.headers());
    let path = request.uri().path();
    let is_api_request = path == API_PATH || path.starts_with("/api/");
    let wants_html = request.headers().get(header::ACCEPT).and_then(|value| value.to_str().ok()).is_some_and(|accept| accept.contains("text/html") || accept.contains("application/xhtml+xml"));
    let response = next.run(request).await;

    if !is_api_request && wants_html && (response.status().is_client_error() || response.status().is_server_error()) {
        if response.status() == StatusCode::NOT_FOUND && response.headers().get(header::CONTENT_TYPE).and_then(|value| value.to_str().ok()).is_some_and(|content_type| content_type.starts_with("text/html")) {
            return response;
        }

        let mut html_response = crate::routes::errors::http_error::get_page(response.status(), locale);
        for (name, value) in response.headers() {
            if name == header::SET_COOKIE || name == header::ALLOW || name == header::RETRY_AFTER || name == header::WWW_AUTHENTICATE {
                html_response.headers_mut().append(name.clone(), value.clone());
            }
        }
        html_response
    } else {
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        Router,
        body::Body,
        middleware,
        routing::{get, post},
    };
    use tower::ServiceExt;

    #[tokio::test]
    async fn csrf_rejections_on_api_routes_return_structured_json() {
        let app = Router::new().route("/api/change", post(|| async { StatusCode::NO_CONTENT })).layer(middleware::from_fn(crate::middleware::csrf::csrf_protection)).layer(middleware::from_fn(normalize_api_errors));
        let request = axum::http::Request::builder().method("POST").uri("/api/change").body(Body::empty()).unwrap();

        let response = app.oneshot(request).await.unwrap();

        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["ok"], false);
        assert_eq!(body["error"]["code"], "FORBIDDEN");
    }

    #[tokio::test]
    async fn browser_server_errors_render_html_without_framework_text() {
        let app = Router::new().route("/failure", get(|| async { ([(header::RETRY_AFTER, "60")], StatusCode::INTERNAL_SERVER_ERROR) })).layer(middleware::from_fn(normalize_browser_errors));
        let request = axum::http::Request::builder().uri("/failure").header(header::ACCEPT, "text/html").body(Body::empty()).unwrap();

        let response = app.oneshot(request).await.unwrap();

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert!(response.headers()[header::CONTENT_TYPE].to_str().unwrap().starts_with("text/html"));
        assert_eq!(response.headers()[header::RETRY_AFTER], "60");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let html = std::str::from_utf8(&body).unwrap();
        assert!(html.contains("Something went wrong"));
        assert!(!html.contains("500 Internal Server Error"));
    }
}
