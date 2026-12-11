use crate::api::error::{ApiErrorCode, api_error};
use askama_web::__askama_web_impl::axum_core_0_5::IntoResponse;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use std::sync::Arc;

use crate::api::profile::get_profile;
use crate::api::validation::{is_valid_about, is_valid_name, is_valid_url};
use crate::auth::CurrentUser;
use crate::storage::database::{NewLink, Profile, ProfileRepository, UpdateProfile};

#[derive(Debug)]
pub enum UpdateRequestValidationError {
    InvalidDisplayName,
    InvalidAbout,
    InvalidLink,
    TooManyLinks,
}

const MAX_PROFILE_LINKS: usize = 10;

#[derive(Debug, Deserialize)]
pub struct UpdateRequest {
    pub display_name: String,
    pub about: String,
    pub links: Vec<ProfileLink>,
}

#[derive(Debug, Deserialize)]
pub struct ProfileLink {
    pub label: String,
    pub url: String,
}
#[derive(PartialEq)]
pub struct ValidatedUpdateRequest {
    pub display_name: String,
    pub about: String,
    pub links: Vec<ValidatedLink>,
}
#[derive(PartialEq)]
pub struct ValidatedLink {
    pub label: String,
    pub url: String,
}

impl UpdateRequest {
    fn validate(self) -> Result<ValidatedUpdateRequest, UpdateRequestValidationError> {
        if !is_valid_name(&self.display_name) {
            return Err(UpdateRequestValidationError::InvalidDisplayName);
        }
        if !is_valid_about(&self.about) {
            return Err(UpdateRequestValidationError::InvalidAbout);
        }
        if self.links.len() > MAX_PROFILE_LINKS {
            return Err(UpdateRequestValidationError::TooManyLinks);
        }

        let mut links = Vec::with_capacity(self.links.len());

        for link in self.links {
            if !is_valid_name(&link.label) || !is_valid_url(&link.url) {
                return Err(UpdateRequestValidationError::InvalidLink);
            }

            links.push(ValidatedLink { label: link.label, url: link.url });
        }

        Ok(ValidatedUpdateRequest { display_name: self.display_name, about: self.about, links })
    }
}

impl PartialEq<ValidatedUpdateRequest> for Profile {
    fn eq(&self, other: &ValidatedUpdateRequest) -> bool {
        self.display_name == other.display_name && self.about == other.about && self.links.len() == other.links.len() && self.links.iter().zip(&other.links).all(|(old, new)| old.label == new.label && old.url == new.url)
    }
}

pub async fn update(State(profiles): State<Arc<dyn ProfileRepository>>, CurrentUser(user): CurrentUser, Json(input): Json<UpdateRequest>) -> impl IntoResponse {
    if !user.role.can_edit_profiles() {
        return api_error(StatusCode::FORBIDDEN, ApiErrorCode::Forbidden, "Your organization role cannot edit profiles.");
    }

    let validated = match input.validate() {
        Ok(validated) => validated,
        Err(UpdateRequestValidationError::InvalidDisplayName) => {
            return api_error(StatusCode::BAD_REQUEST, ApiErrorCode::InvalidDisplayName, "Please enter a valid display name.");
        }
        Err(UpdateRequestValidationError::InvalidAbout) => {
            return api_error(StatusCode::BAD_REQUEST, ApiErrorCode::InvalidAbout, "The about section is too long.");
        }
        Err(UpdateRequestValidationError::InvalidLink) => {
            return api_error(StatusCode::BAD_REQUEST, ApiErrorCode::InvalidLink, "Please check the profile links and try again.");
        }
        Err(UpdateRequestValidationError::TooManyLinks) => {
            return api_error(StatusCode::BAD_REQUEST, ApiErrorCode::InvalidLink, "A profile can have no more than 10 links.");
        }
    };
    let old_profile = match get_profile(profiles.as_ref(), user.organization.id).await {
        Ok(profile) => profile,
        Err(response) => return response,
    };
    // If nothing changed from what's already in db disregard this request
    if old_profile == validated {
        return StatusCode::OK.into_response();
    }

    let new_links = validated.links.into_iter().enumerate().map(|(position, link)| NewLink { label: link.label, url: link.url, position: position as i32 }).collect();

    let new_profile = UpdateProfile { display_name: validated.display_name, about: validated.about };
    match profiles.update_profile_with_links(user.organization.id, user.member_id, new_profile, new_links).await {
        Ok(true) => {}
        Ok(false) => {
            return api_error(StatusCode::NOT_FOUND, ApiErrorCode::ProfileNotFound, "The organization profile could not be found.");
        }
        Err(error) => {
            tracing::error!(?error, profile_id = old_profile.id, "failed to update profile and links");
            return api_error(StatusCode::INTERNAL_SERVER_ERROR, ApiErrorCode::ServerError, "Something went wrong. Please try again.");
        }
    }

    StatusCode::OK.into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_update_request() -> UpdateRequest {
        UpdateRequest { display_name: "Example Organization".to_owned(), about: "About this organization".to_owned(), links: vec![ProfileLink { label: "Website".to_owned(), url: "https://example.com".to_owned() }] }
    }

    #[test]
    fn accepts_valid_profile_update() {
        let validated = valid_update_request().validate().expect("valid profile update should pass validation");

        assert_eq!(validated.display_name, "Example Organization");
        assert_eq!(validated.about, "About this organization");
        assert_eq!(validated.links.len(), 1);
        assert_eq!(validated.links[0].label, "Website");
        assert_eq!(validated.links[0].url, "https://example.com");
    }

    #[test]
    fn accepts_about_at_5000_unicode_characters() {
        let mut request = valid_update_request();
        request.about = "é".repeat(5000);

        assert!(request.validate().is_ok());
    }

    #[test]
    fn rejects_invalid_display_name() {
        let mut request = valid_update_request();
        request.display_name = "<script>".to_owned();

        assert!(matches!(request.validate(), Err(UpdateRequestValidationError::InvalidDisplayName)));
    }

    #[test]
    fn rejects_about_above_5000_unicode_characters() {
        let mut request = valid_update_request();
        request.about = "é".repeat(5001);

        assert!(matches!(request.validate(), Err(UpdateRequestValidationError::InvalidAbout)));
    }

    #[test]
    fn rejects_invalid_profile_links() {
        let mut request = valid_update_request();
        request.links[0].url = "javascript:alert(1)".to_owned();

        assert!(matches!(request.validate(), Err(UpdateRequestValidationError::InvalidLink)));
    }

    #[test]
    fn rejects_more_than_the_profile_link_limit() {
        let mut request = valid_update_request();
        request.links = (0..=MAX_PROFILE_LINKS).map(|index| ProfileLink { label: format!("Link {index}"), url: format!("https://example.com/{index}") }).collect();

        assert!(matches!(request.validate(), Err(UpdateRequestValidationError::TooManyLinks)));
    }

    #[test]
    fn accepts_the_profile_link_limit() {
        let mut request = valid_update_request();
        request.links = (0..MAX_PROFILE_LINKS).map(|index| ProfileLink { label: format!("Link {index}"), url: format!("https://example.com/{index}") }).collect();

        assert!(request.validate().is_ok());
    }
}
