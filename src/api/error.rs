use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ApiErrorCode {
    InvalidRequest,
    AuthenticationRequired,
    Forbidden,
    NotFound,
    Conflict,
    PayloadTooLarge,
    UnsupportedMediaType,
    ServiceUnavailable,
    ServerError,
    RequestFailed,
    InvalidEmail,
    InvalidPassword,
    InvalidName,
    PasswordsMismatch,
    InvalidSlug,
    AccountCreated,
    OrganizationExists,
    SignupFailed,
    InvalidCredentials,
    InvalidGraph,
    ProfileNotFound,
    InvalidDisplayName,
    InvalidAbout,
    InvalidLink,
}

#[derive(Serialize)]
pub struct ApiErrorResponse {
    pub error: ApiErrorDetail,
}

#[derive(Serialize)]
pub struct ApiErrorDetail {
    pub code: ApiErrorCode,
    pub message: &'static str,
}

#[derive(Clone, Copy)]
struct StructuredApiError;

pub fn api_error(status: StatusCode, code: ApiErrorCode, message: &'static str) -> Response {
    let mut response = (status, Json(ApiErrorResponse { error: ApiErrorDetail { code, message } })).into_response();
    response.extensions_mut().insert(StructuredApiError);
    response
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
    let (code, message) = match status {
        StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY => (ApiErrorCode::InvalidRequest, "The request could not be processed. Check the submitted information and try again."),
        StatusCode::UNAUTHORIZED => (ApiErrorCode::AuthenticationRequired, "Please sign in to continue."),
        StatusCode::FORBIDDEN => (ApiErrorCode::Forbidden, "You are not allowed to perform this action."),
        StatusCode::NOT_FOUND => (ApiErrorCode::NotFound, "The requested resource was not found."),
        StatusCode::CONFLICT => (ApiErrorCode::Conflict, "The request conflicts with the current resource."),
        StatusCode::PAYLOAD_TOO_LARGE => (ApiErrorCode::PayloadTooLarge, "The uploaded content is larger than the allowed limit."),
        StatusCode::UNSUPPORTED_MEDIA_TYPE => (ApiErrorCode::UnsupportedMediaType, "The submitted content type is not supported."),
        StatusCode::SERVICE_UNAVAILABLE => (ApiErrorCode::ServiceUnavailable, "The service is temporarily unavailable. Please try again."),
        _ if status.is_server_error() => (ApiErrorCode::ServerError, "Something went wrong. Please try again."),
        _ => (ApiErrorCode::RequestFailed, "The request could not be completed."),
    };

    let mut normalized = api_error(status, code, message);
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
        assert_eq!(body["error"]["code"], "invalid-request");
        assert!(body["error"]["message"].as_str().is_some());
    }

    #[tokio::test]
    async fn normalizes_json_errors_not_created_by_the_api_error_helper() {
        let response =
            Response::builder().status(StatusCode::BAD_REQUEST).header(header::CONTENT_TYPE, "application/json").body(axum::body::Body::from(r#"{"message":"framework rejection"}"#)).unwrap();

        let response = normalize_error_response(response).await;

        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["error"]["code"], "invalid-request");
        assert!(body["error"]["message"].as_str().is_some());
    }

    #[tokio::test]
    async fn preserves_structured_errors_created_by_the_api_error_helper() {
        let response = api_error(StatusCode::BAD_REQUEST, ApiErrorCode::InvalidEmail, "Please enter a valid email address.");

        let response = normalize_error_response(response).await;

        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["error"]["code"], "invalid-email");
    }
}
