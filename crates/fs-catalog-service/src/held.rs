//! What the module holds of one source after its catalog file was accepted.
//!
//! Pattern: Value Object. Only [`Held::of`] makes one, from an `Accepted` of the one reading flow: there is no second
//! store and nothing unverified in here.

use std::time::SystemTime;

use fs_kernel_catalogs::software::{Offer, Provenance, TrustName};
use fs_kernel_catalogs::{Entry, Source};
use fs_module_catalog::{Accepted, Expiry};

use crate::listing::Listing;

/// The accepted catalog of one source.
pub(crate) struct Held {
    source: Source,
    /// `None`: someone vouched under a name that cannot travel; then nothing of it is offered.
    provenance: Option<Provenance>,
    entries: Vec<Box<dyn Entry>>,
    expires: Expiry,
}

impl Held {
    /// What was `accepted` from `source`; `None` for an acceptance nobody vouched for.
    pub(crate) fn of(source: Source, accepted: Accepted) -> Option<Self> {
        let seen = accepted.vouched.first()?.seen().clone();
        // Every name that vouched, or none: a name is never left out silently.
        let names: Option<Vec<TrustName>> = accepted.vouched.iter().map(TrustName::of).collect();
        let provenance = names.map(|names| Provenance::new(source.id.clone(), seen, names));
        Some(Self {
            source,
            provenance,
            entries: accepted.entries,
            expires: accepted.expires,
        })
    }

    /// The entries a person is shown. The offers ([`Self::offers`]) keep every kind.
    pub(crate) fn listed<'a>(
        &'a self,
        listing: &'a Listing,
    ) -> impl Iterator<Item = &'a dyn Entry> {
        let all = self.entries.iter().map(AsRef::as_ref);
        all.filter(|e| listing.shows(*e))
    }

    /// Where the offers of this catalog come from, if it is still the catalog of `source` as the list holds it now
    /// and the file has not expired at `now` (freeze attack: refreshes that fail must not keep an old file alive).
    pub(crate) fn vouches_for(&self, source: &Source, now: SystemTime) -> Option<&Provenance> {
        self.provenance
            .as_ref()
            .filter(|_| &self.source == source && !self.expires.passed(now))
    }

    /// The software offers among the entries, in the order of the file.
    pub(crate) fn offers(&self) -> impl Iterator<Item = &Offer> {
        self.entries
            .iter()
            .filter_map(|e| e.as_any().downcast_ref::<Offer>())
    }
}
