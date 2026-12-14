use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;

#[derive(Serialize)]
pub struct ApiSuccessResponse<T> {
    pub ok: bool,
    pub data: T,
}

pub fn api_success<T: Serialize>(status: StatusCode, data: T) -> Response {
    (status, Json(ApiSuccessResponse { ok: true, data })).into_response()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiRedirectResponse {
    pub redirect_to: &'static str,
}

impl ApiRedirectResponse {
    pub fn redirect_to(redirect_to: &'static str) -> Self {
        Self { redirect_to }
    }
}
