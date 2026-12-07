//! Pattern: Repository over the list of Git sources.
//! The reference source can be disabled but never removed.

use fs_kernel_catalogs::{Source, SourceId};

use crate::address::AddressError;

/// Id of the built-in reference source.
pub const REFERENCE_ID: &str = "freesynergy";
/// Git URL of the built-in reference source.
pub const REFERENCE_URL: &str = "https://github.com/FreeSynergy-Net/Catalog";

/// The built-in reference source, enabled.
#[must_use]
pub fn reference_source() -> Source {
    Source {
        id: SourceId(REFERENCE_ID.to_owned()),
        url: REFERENCE_URL.to_owned(),
        enabled: true,
        reference: true,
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
