//! Pattern: Repository over the list of Git sources.
//! The reference source can be disabled but never removed.

use fs_kernel_catalogs::{Source, SourceId};
use serde::Deserialize;

use crate::address::AddressPolicy;

use crate::address::AddressError;

/// The default sources, shipped as data.
const DEFAULT: &str = include_str!("../data/sources.toml");
/// The deliveries that exist; a row naming another kind is refused.
const KINDS: [&str; 1] = ["git"];

/// One row of the data.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    id: String,
    url: String,
    kind: String,
    enabled: bool,
    #[serde(default)]
    reference: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    source: Vec<Row>,
}

/// The default sources in the order of the data: the reference source first.
///
/// # Errors
/// Text of the first fault: the data does not read, has no reference row first, or names an unknown kind.
fn read(text: &str) -> Result<Vec<Source>, String> {
    let doc: Document = toml::from_str(text).map_err(|e| e.to_string())?;
    if !doc.source.first().is_some_and(|r| r.reference) {
        return Err("the first row must be the reference source".to_owned());
    }
    if doc.source.iter().filter(|r| r.reference).count() != 1 {
        return Err("exactly one row may be the reference source".to_owned());
    }
    let policy = AddressPolicy::default();
    doc.source
        .into_iter()
        .map(|r| {
            if let Err(why) = policy.admit(&r.url) {
                return Err(format!("source {}: address not taken: {why:?}", r.id));
            }
            if !KINDS.contains(&r.kind.as_str()) {
                return Err(format!("source {}: unknown kind {}", r.id, r.kind));
            }
            Ok(Source {
                id: SourceId(r.id),
                url: r.url,
                enabled: r.enabled,
                reference: r.reference,
            })
        })
        .collect()
}

/// The default sources, reference first.
///
/// # Panics
/// Only if the compiled-in data is broken, which a test holds.
#[must_use]
pub fn default_sources() -> Vec<Source> {
    read(DEFAULT).expect("the embedded sources.toml reads")
}

/// The built-in reference source (the first default row).
#[must_use]
pub fn reference_source() -> Source {
    default_sources().remove(0)
}

/// Id of the built-in reference source.
#[must_use]
pub fn reference_id() -> SourceId {
    reference_source().id
}

/// Git URL of the built-in reference source.
#[must_use]
pub fn reference_url() -> String {
    reference_source().url
}

#[cfg(test)]
mod tests {
    use super::{default_sources, read};

    #[test]
    fn the_shipped_data_reads_with_the_reference_first() {
        let all = default_sources();
        assert!(all[0].reference && all[0].enabled);
        assert_eq!(all[0].id.0, "freesynergy");
        assert_eq!(all[0].url, "https://github.com/FreeSynergy-Net/Catalog");
        assert_eq!(all.iter().filter(|s| s.reference).count(), 1);
    }

    #[test]
    fn broken_data_is_refused() {
        let row = |extra: &str| {
            format!(
                "[[source]]\nid=\"a\"\nurl=\"https://x.org/a\"\nkind=\"git\"\nenabled=true\n{extra}"
            )
        };
        assert!(read(&row("reference=true")).is_ok());
        assert!(read(&row("")).is_err(), "no reference row first");
        assert!(read(&row("reference=true\nmore=1")).is_err(), "unknown key");
        let other = row("reference=true").replace("git", "ftp");
        assert!(read(&other).is_err(), "unknown kind");
        assert!(read("").is_err());
        let second = format!(
            "{}{}",
            row("reference=true"),
            row("reference=true").replace("\"a\"", "\"b\"")
        );
        assert!(read(&second).is_err(), "a second reference row");
        let plain = row("reference=true").replace("https", "http");
        assert!(read(&plain).is_err(), "not https");
    }
}

/// Why a source operation failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceError {
    /// The built-in reference source cannot be removed.
    ReferenceSource,
    /// No source with this id.
    NotFound,
    /// A source with this id or address (in any spelling) exists already.
    Duplicate,
    /// The address is not taken.
    Address(AddressError),
}

/// The list of sources.
pub trait SourceRepository {
    /// All sources, reference first.
    fn list(&self) -> Vec<Source>;
    /// Adds a (never reference) source.
    ///
    /// # Errors
    /// `Duplicate` when the id or the address exists, `Address` when the address is not allowed.
    fn add(&mut self, url: &str, id: SourceId) -> Result<(), SourceError>;
    /// Enables or disables a source; allowed for the reference source too.
    ///
    /// # Errors
    /// `NotFound` for an unknown id.
    fn set_enabled(&mut self, id: &SourceId, enabled: bool) -> Result<(), SourceError>;
    /// Removes a source.
    ///
    /// # Errors
    /// `ReferenceSource` for the built-in one, `NotFound` for an unknown id.
    fn remove(&mut self, id: &SourceId) -> Result<(), SourceError>;
}
