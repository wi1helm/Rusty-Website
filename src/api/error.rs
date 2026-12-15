use axum::{
    Json,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use std::collections::BTreeMap;

use crate::services::rate_limiter::RateLimitError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ApiErrorCode {
    Validation,
    Unauthorized,
    Forbidden,
    NotFound,
    Conflict,
    RateLimited,
    PayloadTooLarge,
    Server,
}

#[derive(Serialize)]
pub struct ApiErrorResponse {
    pub ok: bool,
    pub error: ApiErrorDetail,
}

#[derive(Serialize)]
pub struct ApiErrorDetail {
    pub code: ApiErrorCode,
    pub message: &'static str,
    #[serde(rename = "messageKey")]
    pub message_key: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fields: Option<BTreeMap<String, String>>,
    #[serde(rename = "fieldKeys", skip_serializing_if = "Option::is_none")]
    pub field_keys: Option<BTreeMap<String, &'static str>>,
}

#[derive(Clone, Copy)]
struct StructuredApiError;

pub fn api_error(status: StatusCode, code: ApiErrorCode, message: &'static str, message_key: &'static str) -> Response {
    api_error_with_fields(status, code, message, message_key, None, None)
}

pub fn validation_error(message: &'static str, message_key: &'static str, fields: &[(&str, &str, &'static str)]) -> Response {
    let field_messages = fields.iter().map(|(field, reason, _)| ((*field).to_owned(), (*reason).to_owned())).collect();
    let field_keys = fields.iter().map(|(field, _, key)| ((*field).to_owned(), *key)).collect();
    api_error_with_fields(StatusCode::BAD_REQUEST, ApiErrorCode::Validation, message, message_key, Some(field_messages), Some(field_keys))
}

fn api_error_with_fields(status: StatusCode, code: ApiErrorCode, message: &'static str, message_key: &'static str, fields: Option<BTreeMap<String, String>>, field_keys: Option<BTreeMap<String, &'static str>>) -> Response {
    let error = ApiErrorDetail { code, message, message_key, fields, field_keys };
    let mut response = (status, Json(ApiErrorResponse { ok: false, error })).into_response();
    response.extensions_mut().insert(StructuredApiError);
    response
}

pub fn rate_limit_error(error: RateLimitError) -> Response {
    match error {
        RateLimitError::Unavailable => api_error(StatusCode::SERVICE_UNAVAILABLE, ApiErrorCode::Server, "The service is temporarily unavailable. Please try again.", "api.error.unavailable"),
        RateLimitError::Exceeded { retry_after, .. } => {
            let mut response = api_error(StatusCode::TOO_MANY_REQUESTS, ApiErrorCode::RateLimited, "Too many attempts. Please try again later.", "api.error.rateLimited");
            let seconds = retry_after.as_secs().saturating_add(u64::from(retry_after.subsec_nanos() > 0)).max(1).to_string();
            if let Ok(value) = HeaderValue::from_str(&seconds) {
                response.headers_mut().insert(header::RETRY_AFTER, value);
            }
            response
        }
    }
}

pub async fn normalize_error_response(response: Response) -> Response {
    if !response.status().is_client_error() && !response.status().is_server_error() {
        return response;
    }

    if response.extensions().get::<StructuredApiError>().is_some() {
        return response;
    }

    let status = response.status();
    let headers = response.headers().clone();
    let (code, message, message_key) = match status {
        StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY | StatusCode::UNSUPPORTED_MEDIA_TYPE | StatusCode::METHOD_NOT_ALLOWED => (ApiErrorCode::Validation, "The request could not be processed. Check the submitted information and try again.", "api.error.invalidRequest"),
        StatusCode::UNAUTHORIZED => (ApiErrorCode::Unauthorized, "Please sign in to continue.", "api.error.signInRequired"),
        StatusCode::FORBIDDEN => (ApiErrorCode::Forbidden, "You are not allowed to perform this action.", "api.error.forbidden"),
        StatusCode::NOT_FOUND => (ApiErrorCode::NotFound, "The requested resource was not found.", "api.error.notFound"),
        StatusCode::CONFLICT => (ApiErrorCode::Conflict, "The request conflicts with the current resource.", "api.error.conflict"),
        StatusCode::PAYLOAD_TOO_LARGE => (ApiErrorCode::PayloadTooLarge, "The uploaded content is larger than the allowed limit.", "api.error.payloadTooLarge"),
        StatusCode::TOO_MANY_REQUESTS => (ApiErrorCode::RateLimited, "Too many requests. Please try again later.", "api.error.rateLimited"),
        StatusCode::SERVICE_UNAVAILABLE => (ApiErrorCode::Server, "The service is temporarily unavailable. Please try again.", "api.error.unavailable"),
        _ if status.is_server_error() => (ApiErrorCode::Server, "Something went wrong. Please try again.", "api.error.generic"),
        _ => (ApiErrorCode::Validation, "The request could not be completed.", "api.error.requestFailed"),
    };

    let mut normalized = api_error(status, code, message, message_key);
    for name in [header::ALLOW, header::RETRY_AFTER, header::SET_COOKIE, header::WWW_AUTHENTICATE] {
        for value in headers.get_all(&name) {
            normalized.headers_mut().append(name.clone(), value.clone());
        }
    }
    normalized
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn normalizes_status_only_errors_to_structured_json() {
        let response = normalize_error_response(StatusCode::BAD_REQUEST.into_response()).await;

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["ok"], false);
        assert_eq!(body["error"]["code"], "VALIDATION");
        assert!(body["error"]["message"].as_str().is_some());
    }

    #[tokio::test]
    async fn normalizes_json_errors_not_created_by_the_api_error_helper() {
        let response = Response::builder().status(StatusCode::BAD_REQUEST).header(header::CONTENT_TYPE, "application/json").body(axum::body::Body::from(r#"{"message":"framework rejection"}"#)).unwrap();

        let response = normalize_error_response(response).await;

        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["error"]["code"], "VALIDATION");
        assert!(body["error"]["message"].as_str().is_some());
    }

    #[tokio::test]
    async fn preserves_structured_errors_created_by_the_api_error_helper() {
        let response = api_error(StatusCode::BAD_REQUEST, ApiErrorCode::Validation, "Please enter a valid email address.", "validation.email");

        let response = normalize_error_response(response).await;

        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["error"]["code"], "VALIDATION");
    }

    #[tokio::test]
    async fn rate_limit_errors_keep_the_structured_code_and_retry_after_header() {
        let response = rate_limit_error(RateLimitError::Exceeded { policy: crate::services::rate_limiter::RateLimitPolicy::LoginIp, retry_after: std::time::Duration::from_millis(1500) });

        let response = normalize_error_response(response).await;

        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(response.headers()[header::RETRY_AFTER], "2");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["error"]["code"], "RATE_LIMITED");
    }

    #[tokio::test]
    async fn validation_errors_include_field_reasons_in_the_shared_envelope() {
        let response = validation_error("Check the submitted information.", "validation.request.check", &[("email", "Enter a valid email address.", "validation.email")]);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();

        assert_eq!(body["ok"], false);
        assert_eq!(body["error"]["fields"]["email"], "Enter a valid email address.");
        assert_eq!(body["error"]["messageKey"], "validation.request.check");
        assert_eq!(body["error"]["fieldKeys"]["email"], "validation.email");
    }
}
