//! The record ids of the module, and which kind each one is.
//!
//! Pattern: Value Object + Strategy (`fs_kernel_rights::RecordKinds`). SECURITY: an id names ONE record across all
//! kinds, by its shape alone: a source and an entry carry a prefix with `:`, which no package name holds, and the offer
//! ids are the contract's (`OfferId`, then `#<n>` per level). Whatever fits none of these has no kind and is not shown
//! to a neighbour.

use fs_kernel_catalogs::software::{OFFER_KIND, OfferId};
use fs_kernel_catalogs::{EntryId, SourceId};
use fs_kernel_rights::RecordKinds;
use fs_kernel_types::{CheckedName, KindName};

const SOURCE_PREFIX: &str = "source:";
const ENTRY_PREFIX: &str = "entry:";
/// A record of what a package declares: this prefix, then the offer id, then `#<n>` per level.
pub(crate) const DECLARED_PREFIX: &str = "declared:";
pub(crate) const SOURCE_KIND: &str = "CatalogSource";
pub(crate) const ENTRY_KIND: &str = "CatalogEntry";
pub(crate) const DECLARED_KIND: &str = "SoftwareDeclared";
pub(crate) const SCHEDULE_KIND: &str = "CatalogSchedule";
/// The one record of the person's choice of the automatic read.
pub(crate) const SCHEDULE_RECORD: &str = "schedule:reading";

/// The record of a source.
pub(crate) fn source_record(id: &SourceId) -> String {
    format!("{SOURCE_PREFIX}{}", id.0)
}

/// What a command on a source names: the text after the prefix; `None` for a record that is no source.
pub(crate) fn source_of_record(record: &str) -> Option<&str> {
    record.strip_prefix(SOURCE_PREFIX)
}

/// The record of one entry of one source. A source id has no `/`, so it names exactly one.
pub(crate) fn entry_record(source: &SourceId, entry: &EntryId) -> String {
    format!("{ENTRY_PREFIX}{}/{}", source.0, entry.0)
}

fn offer_shaped(record: &str) -> bool {
    let mut parts = record.split('#');
    let root = parts.next().unwrap_or_default();
    OfferId::new(root).asked().is_some()
        && parts.all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Pattern: Strategy - the kinds of the records of this module.
#[derive(Clone, Copy, Debug, Default)]
pub struct CatalogKinds;

impl RecordKinds for CatalogKinds {
    fn kind_of(&self, record: &str) -> Option<KindName> {
        let name = if record.starts_with(SOURCE_PREFIX) {
            SOURCE_KIND
        } else if record.starts_with(ENTRY_PREFIX) {
            ENTRY_KIND
        } else if record == SCHEDULE_RECORD {
            SCHEDULE_KIND
        } else if record
            .strip_prefix(DECLARED_PREFIX)
            .is_some_and(offer_shaped)
        {
            DECLARED_KIND
        } else if offer_shaped(record) {
            OFFER_KIND
        } else {
            return None;
        };
        KindName::parse(name).ok()
    }
}
