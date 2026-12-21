//! Which source answers for which package: the one rule of the offers and of what they declare.
//!
//! Pattern: Iterator-like Walker (one pass over the sources in list order). `<package>/<source>` is that source's offer;
//! `<package>` is the one of the first enabled source in list order that holds it - and as soon as an enabled source
//! in that order is not read, no later one is taken, because the unread one might hold the package. A source whose
//! accepted file has expired counts as not read. A name a file holds twice names no one offer.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::time::SystemTime;

use fs_kernel_catalogs::software::{Offer, PackageName, Provenance};
use fs_kernel_catalogs::{Source, SourceId};

use crate::held::Held;

/// The offers of one source by package; a name the file holds twice names no one offer.
fn by_package(held: &Held) -> Vec<(&PackageName, Option<&Offer>)> {
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for offer in held.offers() {
        *count.entry(offer.name.as_str()).or_default() += 1;
    }
    let mut seen = BTreeSet::new();
    held.offers()
        .filter(|o| seen.insert(o.name.as_str()))
        .map(|o| (&o.name, (count[o.name.as_str()] == 1).then_some(o)))
        .collect()
}

/// One offer of one read source, and whether it is also the answer for the bare package name.
pub(crate) struct Answer<'a> {
    pub(crate) source: &'a Source,
    pub(crate) from: &'a Provenance,
    pub(crate) package: &'a PackageName,
    pub(crate) offer: &'a Offer,
    /// This source is the one that answers for `<package>` without a source.
    pub(crate) first: bool,
}

/// Every answer of the accepted catalogs, and the mark of the state they come from.
pub(crate) struct Answered<'a> {
    pub(crate) answers: Vec<Answer<'a>>,
    /// One line per enabled source: what was read of it (or that it was not).
    pub(crate) state: String,
    /// Whether any enabled source was read and has not expired.
    pub(crate) read: bool,
}

impl<'a> Answered<'a> {
    /// The answers of `list` (in its order) out of what is `accepted`, at `now`.
    pub(crate) fn of(
        list: &'a [Source],
        accepted: &'a BTreeMap<SourceId, Held>,
        now: SystemTime,
    ) -> Self {
        let mut out = Self {
            answers: Vec::new(),
            state: String::new(),
            read: false,
        };
        let mut chosen = BTreeSet::new();
        let mut every_one_before = true;
        for source in list.iter().filter(|s| s.enabled) {
            let held = accepted.get(&source.id);
            let Some((held, from)) = held.and_then(|h| Some((h, h.vouches_for(source, now)?)))
            else {
                every_one_before = false;
                let _ = writeln!(out.state, "{}", source.id.0);
                continue;
            };
            out.read = true;
            let file = from.accepted();
            let (id, digest) = (&source.id.0, file.digest.as_str());
            let _ = writeln!(out.state, "{id} {} {digest}", file.serial);
            for (package, offer) in by_package(held) {
                let first = every_one_before && chosen.insert(package.as_str().to_owned());
                let Some(offer) = offer else { continue };
                out.answers.push(Answer {
                    source,
                    from,
                    package,
                    offer,
                    first,
                });
            }
        }
        out
    }
}
