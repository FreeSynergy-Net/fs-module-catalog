//! The long text an entry shows on its own page.
//!
//! Pattern: Value Object - read from a software offer (`AppStream` `<description/>`), in the same language choice as its title
//! and summary; an entry of another kind has none here.

use fs_kernel_catalogs::Entry;
use fs_kernel_catalogs::software::Offer;
use fs_kernel_types::{BasicValue, Language, LanguageChain};

/// The description of one entry, if its kind has one.
pub(crate) struct EntryDescription(String);

impl EntryDescription {
    pub(crate) fn of(entry: &dyn Entry) -> Self {
        let offer = entry.as_any().downcast_ref::<Offer>();
        // The question carries no language: the untranslated text, else English (AppStream: the untranslated one is English).
        let english: Vec<Language> = Language::parse("en").into_iter().collect();
        let shown = offer.map(|o| o.description.show(&LanguageChain::new(english)));
        // Any other language is a fallback and no answer here.
        let text = shown
            .as_ref()
            .filter(|s| s.fallback().is_none())
            .and_then(|s| s.value());
        Self(text.map(|text| text.canonical()).unwrap_or_default())
    }

    /// The wire edge: empty when there is none.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}
