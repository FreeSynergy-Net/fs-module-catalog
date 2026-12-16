//! Which entries are listed to the person, by their kind, as data.
//!
//! Pattern: Specification (one object answers "is this listed") over a named data default (`data/listing.toml`).
//! SECURITY: this is what is shown, never what is offered: the offers keep every kind.

use std::io;

use fs_kernel_catalogs::Entry;

/// The default, shipped as data.
const DEFAULT: &str = include_str!("../data/listing.toml");
/// The custom value of a catalog entry that names its kind.
const KIND: &str = "fs:kind";
/// The one key of the data.
const KEY: &str = "unlisted_kinds";

/// The kinds that are not listed.
pub(crate) struct Listing {
    unlisted: Vec<String>,
}

impl Listing {
    /// The list in `text` (TOML: `unlisted_kinds = ["component", ...]`).
    fn of(text: &str) -> io::Result<Self> {
        let bad = |why: &str| io::Error::new(io::ErrorKind::InvalidData, format!("listing: {why}"));
        let table: toml::Table = text
            .parse()
            .map_err(|e: toml::de::Error| bad(&e.to_string()))?;
        if table.keys().any(|k| k != KEY) {
            return Err(bad("unknown key"));
        }
        let kinds = table
            .get(KEY)
            .and_then(toml::Value::as_array)
            .ok_or_else(|| bad("no `unlisted_kinds` array"))?;
        let unlisted = kinds
            .iter()
            .map(|k| k.as_str().map(str::to_owned))
            .collect::<Option<_>>()
            .ok_or_else(|| bad("a kind is no text"))?;
        Ok(Self { unlisted })
    }

    /// The shipped default.
    ///
    /// # Panics
    /// Only if the compiled-in data is broken, which a test holds.
    pub(crate) fn built_in() -> Self {
        Self::of(DEFAULT).expect("the embedded listing.toml reads")
    }

    /// Whether `entry` is listed to the person; an entry without a kind is.
    pub(crate) fn shows(&self, entry: &dyn Entry) -> bool {
        !self.unlisted.iter().any(|kind| entry.holds(KIND, kind))
    }
}

#[cfg(test)]
mod tests {
    use super::Listing;

    #[test]
    fn the_default_leaves_out_components_only() {
        assert_eq!(Listing::built_in().unlisted, ["component"]);
        for text in ["", "unlisted_kinds = 1", "unlisted_kinds = [1]", "x = []"] {
            assert!(Listing::of(text).is_err(), "{text}");
        }
    }
}
