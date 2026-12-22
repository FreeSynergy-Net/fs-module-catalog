//! Pattern: Repository over the list of Git sources.
//! The reference source can be disabled but never removed. The default repositories are data (`data/default-repositories.toml`).

use fs_kernel_catalogs::{Source, SourceId};
use serde::Deserialize;

use crate::address::AddressPolicy;
use crate::trust_tuf::TUF;
use fs_signing_openpgp::OPENPGP_CATALOG;

use crate::address::AddressError;

/// The default sources, shipped as data.
const DEFAULT: &str = include_str!("../data/default-repositories.toml");
/// The deliveries that exist; a row naming another kind is refused.
const KINDS: [&str; 1] = ["git"];
/// The closed set of trust objects a row may pin: the two this module ships. Any other word, an empty one included,
/// refuses the whole file (no default repository, and the page says so).
const KEYS: [&str; 2] = [OPENPGP_CATALOG, TUF];

/// One row of the data.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    id: String,
    url: String,
    kind: String,
    key: String,
    enabled: bool,
    #[serde(default)]
    reference: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    repository: Vec<Row>,
}

/// A default repository: the source and the trust object that must vouch for what is read from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultRepository {
    /// The source as the list holds it.
    pub source: Source,
    /// The key of the trust object that must vouch (`openpgp-catalog`, `tuf`).
    pub key: String,
}

/// The default repositories in the order of the data: the reference source first.
///
/// # Errors
/// Text of the first fault: the data does not read, has no reference row first, names an unknown kind, has no
/// key (or an unknown one) or an address that is not https.
fn read(text: &str) -> Result<Vec<DefaultRepository>, String> {
    let doc: Document = toml::from_str(text).map_err(|e| e.to_string())?;
    if !doc.repository.first().is_some_and(|r| r.reference) {
        return Err("the first row must be the reference source".to_owned());
    }
    if doc.repository.iter().filter(|r| r.reference).count() != 1 {
        return Err("exactly one row may be the reference source".to_owned());
    }
    let policy = AddressPolicy::default();
    doc.repository
        .into_iter()
        .map(|r| {
            if let Err(why) = policy.admit(&r.url) {
                return Err(format!("repository {}: address not taken: {why:?}", r.id));
            }
            if !KINDS.contains(&r.kind.as_str()) {
                return Err(format!("repository {}: unknown kind {}", r.id, r.kind));
            }
            if !KEYS.contains(&r.key.as_str()) {
                return Err(format!(
                    "repository {}: no verifying key (`{}` names none)",
                    r.id, r.key
                ));
            }
            Ok(DefaultRepository {
                source: Source {
                    id: SourceId(r.id),
                    url: r.url,
                    enabled: r.enabled,
                    reference: r.reference,
                },
                key: r.key,
            })
        })
        .collect()
}

/// The default repositories, reference first.
///
/// # Errors
/// Why the shipped data is not taken: then there is NO default repository (fail closed), and the caller says so.
pub fn default_repositories() -> Result<Vec<DefaultRepository>, String> {
    read(DEFAULT)
}

/// The default sources, reference first; none when the shipped data is not taken (see [`default_fault`]).
#[must_use]
pub fn default_sources() -> Vec<Source> {
    default_repositories()
        .unwrap_or_default()
        .into_iter()
        .map(|d| d.source)
        .collect()
}

/// Why there is no default repository, if the shipped data is not taken.
#[must_use]
pub fn default_fault() -> Option<String> {
    default_repositories().err()
}

/// The key of the trust object that must vouch for `source`, when it is a default repository.
#[must_use]
pub fn pinned_key(source: &Source) -> Option<String> {
    default_repositories()
        .ok()?
        .into_iter()
        .find(|d| d.source.id == source.id && d.source.url == source.url)
        .map(|d| d.key)
}

/// The built-in reference source (the first default row).
///
/// # Panics
/// Only if the compiled-in data is broken, which a test holds.
#[must_use]
pub fn reference_source() -> Source {
    default_repositories()
        .expect("the shipped default-repositories.toml reads")
        .remove(0)
        .source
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
    use super::{default_fault, default_sources, pinned_key, read, reference_source};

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
                "[[repository]]\nid=\"a\"\nurl=\"https://x.org/a\"\nkind=\"git\"\nkey=\"openpgp-catalog\"\nenabled=true\n{extra}"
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
        let keyless = row("reference=true").replace("key=\"openpgp-catalog\"\n", "");
        assert!(read(&keyless).is_err(), "no key");
        let unknown = row("reference=true").replace("openpgp-catalog", "nobody");
        assert!(read(&unknown).is_err(), "a key no trust object has");
        let empty = row("reference=true").replace("openpgp-catalog", "");
        assert!(read(&empty).is_err(), "an empty key");
        let third = row("reference=true").replace("openpgp-catalog", "tuf2");
        assert!(read(&third).is_err(), "a third trust object name");
        assert!(read(&row("reference=true").replace("openpgp-catalog", "tuf")).is_ok());
        let why = read(&unknown).unwrap_err();
        assert!(
            why.contains("no verifying key"),
            "the reason is said: {why}"
        );
    }

    #[test]
    fn the_shipped_reference_pins_its_key() {
        assert!(default_fault().is_none());
        assert_eq!(
            pinned_key(&reference_source()).as_deref(),
            Some("openpgp-catalog")
        );
        let mut moved = reference_source();
        moved.url = "https://example.org/Catalog".to_owned();
        assert_eq!(pinned_key(&moved), None);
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
