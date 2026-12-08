//! The version an entry shows.
//!
//! Pattern: Value Object - read from the newest release of a software offer. `Entry::revision` is a change mark
//! (versions and hashes) and is never shown; an entry of another kind has no version here.

use fs_kernel_catalogs::Entry;
use fs_kernel_catalogs::software::{Offer, Release};

/// The version of one entry, if its kind has one.
pub(crate) struct EntryVersion(Option<Release>);

impl EntryVersion {
    pub(crate) fn of(entry: &dyn Entry) -> Self {
        let offer = entry.as_any().downcast_ref::<Offer>();
        Self(offer.and_then(Offer::newest).map(|r| r.version.clone()))
    }

    /// The wire edge: empty when there is none.
    pub(crate) fn as_str(&self) -> &str {
        self.0.as_ref().map_or("", Release::as_str)
    }
}
