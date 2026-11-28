use axum::{
    extract::Request,
    http::{StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use url::Url;

/// Reject state-changing requests unless the browser identifies them as same-origin.
pub(crate) async fn csrf_protection(request: Request, next: Next) -> Response {
    let method = request.method();
    let state_changing = method != axum::http::Method::GET && method != axum::http::Method::HEAD && method != axum::http::Method::OPTIONS;

    if state_changing && !is_same_origin_request(&request) {
        return StatusCode::FORBIDDEN.into_response();
    }

    next.run(request).await
}

fn is_same_origin_request(request: &Request) -> bool {
    if request.headers().get("sec-fetch-site").is_some_and(|value| value.to_str().ok() != Some("same-origin")) {
        return false;
    }

    let Some(source) = request.headers().get(header::ORIGIN).or_else(|| request.headers().get(header::REFERER)).and_then(|value| value.to_str().ok()).and_then(|value| Url::parse(value).ok()) else {
        return false;
    };

    if !source.username().is_empty() || source.password().is_some() || !matches!(source.scheme(), "http" | "https") {
        return false;
    }

    request_origin(request).is_some_and(|expected| source.origin() == expected)
}

fn request_origin(request: &Request) -> Option<url::Origin> {
    let scheme = match request.headers().get("x-forwarded-proto") {
        Some(value) => value.to_str().ok()?.trim(),
        None => request.uri().scheme_str().unwrap_or("http"),
    };
    if !matches!(scheme, "http" | "https") {
        return None;
    }

    let authority = request.headers().get(header::HOST).and_then(|value| value.to_str().ok()).or_else(|| request.uri().authority().map(|authority| authority.as_str()))?.parse::<axum::http::uri::Authority>().ok()?;

    let target = Url::parse(&format!("{scheme}://{authority}")).ok()?;
    Some(target.origin())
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

    async fn post_status(origin: Option<&str>, referer: Option<&str>, fetch_site: Option<&str>) -> StatusCode {
        let app = Router::new().route("/change", post(|| async { StatusCode::NO_CONTENT })).layer(middleware::from_fn(csrf_protection));

        let mut request = axum::http::Request::builder().method("POST").uri("/change").header(header::HOST, "app.example").header("x-forwarded-proto", "https");
        if let Some(origin) = origin {
            request = request.header(header::ORIGIN, origin);
        }
        if let Some(referer) = referer {
            request = request.header(header::REFERER, referer);
        }
        if let Some(fetch_site) = fetch_site {
            request = request.header("sec-fetch-site", fetch_site);
        }

        app.oneshot(request.body(Body::empty()).unwrap()).await.unwrap().status()
    }

    #[tokio::test]
    async fn csrf_protection_allows_same_origin_posts() {
        assert_eq!(post_status(Some("https://app.example"), None, Some("same-origin")).await, StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn csrf_protection_rejects_cross_origin_posts() {
        assert_eq!(post_status(Some("https://attacker.example"), None, Some("cross-site")).await, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn csrf_protection_rejects_same_site_cross_origin_posts() {
        assert_eq!(post_status(Some("https://other.app.example"), None, Some("same-site")).await, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn csrf_protection_uses_same_origin_referer_when_origin_is_absent() {
        assert_eq!(post_status(None, Some("https://app.example/profile"), None).await, StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn csrf_protection_rejects_posts_without_origin_or_referer() {
        assert_eq!(post_status(None, None, None).await, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn csrf_protection_allows_safe_get_without_origin_headers() {
        let app = Router::new().route("/read", get(|| async { StatusCode::NO_CONTENT })).layer(middleware::from_fn(csrf_protection));
        let request = axum::http::Request::builder().uri("/read").body(Body::empty()).unwrap();

        let response = app.oneshot(request).await.unwrap();

        assert_eq!(response.status(), StatusCode::NO_CONTENT);
    }
}
