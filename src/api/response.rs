use serde::Serialize;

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
