use axum::{
    extract::FromRequestParts,
    http::{HeaderMap, header, request::Parts},
};
use std::{collections::BTreeMap, convert::Infallible, sync::OnceLock};

pub(crate) const LANGUAGE_COOKIE_NAME: &str = "ui_language";

type Catalogs = BTreeMap<String, BTreeMap<String, String>>;

static CATALOGS: OnceLock<Catalogs> = OnceLock::new();

fn catalogs() -> &'static Catalogs {
    CATALOGS.get_or_init(|| serde_json::from_str(include_str!("../frontend/locales/interface.json")).expect("locale catalog must be valid JSON"))
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Locale {
    #[default]
    English,
    Swedish,
}

impl Locale {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value {
            "en" => Some(Self::English),
            "sv" => Some(Self::Swedish),
            _ => None,
        }
    }

    pub(crate) fn from_headers(headers: &HeaderMap) -> Self {
        headers.get_all(header::COOKIE).iter().filter_map(|header| header.to_str().ok()).flat_map(|cookies| cookies.split(';')).filter_map(|cookie| cookie.trim().split_once('=')).find_map(|(name, value)| (name.trim() == LANGUAGE_COOKIE_NAME).then(|| Self::parse(value.trim())).flatten()).unwrap_or_default()
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Swedish => "sv",
        }
    }

    pub(crate) fn text(self, key: &'static str) -> String {
        let catalogs = catalogs();
        catalogs.get(self.as_str()).and_then(|catalog| catalog.get(key)).or_else(|| catalogs.get("en").and_then(|catalog| catalog.get(key))).cloned().unwrap_or_else(|| key.to_owned())
    }

    pub(crate) fn catalog_json(self) -> String {
        let catalogs = catalogs();
        let mut messages = catalogs.get("en").expect("English locale catalog must exist").clone();
        if let Some(localized) = catalogs.get(self.as_str()) {
            messages.extend(localized.clone());
        }
        serde_json::to_string(&messages).expect("locale catalog must serialize")
    }
}

impl<S> FromRequestParts<S> for Locale
where
    S: Send + Sync,
{
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        Ok(Self::from_headers(&parts.headers))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_parsing_supports_only_english_and_swedish() {
        assert_eq!(Locale::parse("en"), Some(Locale::English));
        assert_eq!(Locale::parse("sv"), Some(Locale::Swedish));
        assert_eq!(Locale::parse("SV"), None);
        assert_eq!(Locale::parse("fr"), None);
    }

    #[test]
    fn missing_or_invalid_language_cookie_defaults_to_english() {
        assert_eq!(Locale::from_headers(&HeaderMap::new()), Locale::English);

        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, "session=abc; ui_language=invalid".parse().unwrap());

        assert_eq!(Locale::from_headers(&headers), Locale::English);
    }

    #[test]
    fn supported_language_cookie_resolves_to_swedish() {
        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, "session=abc; ui_language=sv".parse().unwrap());

        assert_eq!(Locale::from_headers(&headers), Locale::Swedish);
    }

    #[test]
    fn locale_catalog_includes_english_fallback_and_known_keys() {
        assert_eq!(Locale::Swedish.text("language.switchToEnglish"), "Byt till engelska");
        assert_eq!(Locale::Swedish.text("language.switchToSwedish"), "Byt till svenska");
        assert_eq!(Locale::Swedish.text("unknown.key"), "unknown.key");

        let catalog: serde_json::Value = serde_json::from_str(&Locale::Swedish.catalog_json()).unwrap();
        assert_eq!(catalog["language.switchToEnglish"], "Byt till engelska");
        assert_eq!(catalog["language.switchToSwedish"], "Byt till svenska");
    }

    #[test]
    fn english_and_swedish_catalogs_have_matching_keys() {
        let english = catalogs().get("en").unwrap();
        let swedish = catalogs().get("sv").unwrap();

        assert_eq!(english.len(), swedish.len());
        assert!(english.keys().all(|key| swedish.contains_key(key)));
    }
}
