//! Game translation keys and languages: `GET /api/v1/translate`, `POST /api/v1/translate` and
//! `GET /api/v1/languages`.

use serde::Deserialize;
use serde::Serialize;

use crate::current_match::Build;

/// A batch of keys to translate, as `POST /api/v1/translate` takes it, and as the single-key form
/// is read into.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TranslateRequest {
    /// A language directory of the game's `texts` folder, such as `en`, `de` or `pt_br`.
    pub language: String,
    pub keys: Vec<String>,
    /// The build whose translations to read. The loaded build when absent.
    #[serde(default)]
    pub build: Option<Build>,
}

/// One key and its text. `text` is `None` when the language has no entry for the key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Translation {
    pub key: String,
    pub text: Option<String>,
}

/// The answer to a batch, in the order the keys were given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Translations {
    pub language: String,
    pub build: Build,
    pub translations: Vec<Translation>,
}

/// The answer to the single-key form.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SingleTranslation {
    pub language: String,
    pub build: Build,
    pub key: String,
    pub text: Option<String>,
}

impl SingleTranslation {
    /// The single answer `translations` holds, when it holds exactly one.
    pub fn from_batch(translations: Translations) -> Option<Self> {
        let Translations { language, build, translations } = translations;
        let [Translation { key, text }] = <[Translation; 1]>::try_from(translations).ok()?;

        Some(Self { language, build, key, text })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Languages {
    pub build: Build,
    /// The language this program's own translated text is in. `None` when the loaded build has no
    /// translations.
    pub current: Option<String>,
    /// Every language the build has translations in, sorted.
    pub available: Vec<String>,
}
