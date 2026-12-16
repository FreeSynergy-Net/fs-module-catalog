//! The offers as the form `offer@1.0.0`: records of one kind, tree by `parent`, computed from the accepted catalogs.
//!
//! Pattern: Adapter (the contract's Data Mapper `Offered::to_node`, flattened into records) behind the Strategy
//! `Drawn`. The door builds the tree. Which source answers is decided here (Tell, don't ask):
//! `<package>/<source>` is that source's offer; `<package>` is the one of the first enabled source in list order that
//! holds it - and as soon as an enabled source in that order is not read, no later one is taken, because the unread one
//! might hold the package. A source whose accepted file has expired counts as not read.
//!
//! Records keep the order of the mapper (releases newest first); nothing here sorts. Nothing is listed as hidden: a
//! channel without a value is simply not there.

#![allow(clippy::similar_names)] // `self` and `shelf`

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::time::SystemTime;

use fs_interfaces::module::{Page, PageQuery, RecordView, Refusal, Value};
use fs_interfaces::object::{Node, Reply};
use fs_kernel_catalogs::software::{
    Offer, OfferField, OfferId, OfferRef, Offered, OrderKey, PackageName, REFUSED_NOT_READ,
};
use fs_kernel_catalogs::{Source, SourceId};
use fs_kernel_signing::Digest;
use fs_module_catalog::SourceRepository;

use crate::core::Shelf;
use crate::held::Held;
use crate::pages::Drawn;
use crate::types::PACKAGE_FIELD;

/// The most records of one page: the door reads a tree in pages.
const PAGE: usize = 1000;

/// What the door's tree takes (`fs_rpc`, not exported by it): children of one node, nodes below a root, records of one
/// form. Beyond these a reader gets a cut tree or none, and refuses it.
const MOST_CHILDREN: usize = 128;
const MOST_NODES: usize = 1024;
const MOST_RECORDS: usize = 4096;

/// The records of all offers, and the mark of the state they were made from.
pub(crate) struct Shelved {
    records: Vec<RecordView>,
    state: Digest,
    oversized: usize,
}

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

/// The offer with "none" (`-`, as the form writes it) for the destination of a copy the file does not name (the
/// `AppStream` reader leaves it empty, the form takes no empty value). Address, hash and signature are untouched.
fn named_copies(offer: &Offer) -> Offer {
    let mut offer = offer.clone();
    let files = offer.releases.iter_mut().flat_map(|r| &mut r.artifacts);
    for copy in files.flat_map(|a| &mut a.mirrors) {
        if copy.destination.0.is_empty() {
            "-".clone_into(&mut copy.destination.0);
        }
    }
    offer
}

/// The widest node and the number of nodes below `node`.
fn measure(node: &Node) -> (usize, usize) {
    node.children.iter().map(measure).fold(
        (node.children.len(), node.children.len()),
        |(wide, all), (w, a)| (wide.max(w), all + a),
    )
}

/// `node` and everything below it as records, parents first, siblings in their order.
fn flatten(node: Node, parent: Option<&str>, out: &mut Vec<RecordView>) {
    let mut record = RecordView::default();
    record.id = node.id;
    record.values = node.values;
    if parent.is_none() {
        // The root is the offer: its name is the package, typed for the install command (`ref:Package`).
        let name = record
            .values
            .iter()
            .find(|v| v.path == OfferField::NAME.as_str())
            .map(|v| v.text.clone());
        if let Some(name) = name {
            record.values.push(Value::new(PACKAGE_FIELD, &name));
        }
    }
    if let Some(parent) = parent {
        record
            .values
            .push(Value::new(OfferField::PARENT.as_str(), parent));
    }
    let id = record.id.clone();
    out.push(record);
    for child in node.children {
        flatten(child, Some(&id), out);
    }
}

impl Shelved {
    fn put(&mut self, offered: &Offered, asked: &OfferRef) {
        let node = offered.to_node(&OfferId::of(asked));
        let (wide, below) = measure(&node);
        self.oversized += usize::from(wide > MOST_CHILDREN || below > MOST_NODES);
        flatten(node, None, &mut self.records);
    }

    /// The offers of `list` (in its order) out of what is `accepted`; `None` while no enabled source is read
    /// and unexpired at `now`.
    pub(crate) fn of(
        list: &[Source],
        accepted: &BTreeMap<SourceId, Held>,
        order: &OrderKey,
        now: SystemTime,
    ) -> Option<Self> {
        let mut out = Self {
            records: Vec::new(),
            state: Digest::of(b""),
            oversized: 0,
        };
        let mut state = String::new();
        let mut chosen = BTreeSet::new();
        let (mut read, mut every_one_before) = (false, true);
        for source in list.iter().filter(|s| s.enabled) {
            let held = accepted.get(&source.id);
            let Some((held, from)) = held.and_then(|h| Some((h, h.vouches_for(source, now)?)))
            else {
                every_one_before = false;
                let _ = writeln!(state, "{}", source.id.0);
                continue;
            };
            read = true;
            let file = from.accepted();
            let (id, digest) = (&source.id.0, file.digest.as_str());
            let _ = writeln!(state, "{id} {} {digest}", file.serial);
            for (package, offer) in by_package(held) {
                let first = every_one_before && chosen.insert(package.as_str().to_owned());
                let Some(offer) = offer else { continue };
                let offered = Offered::new(named_copies(offer), order.clone(), from.clone());
                let named = OfferRef::from_source(source.id.clone(), package.clone());
                out.put(&offered, &named);
                if first {
                    out.put(&offered, &OfferRef::any_source(package.clone()));
                }
            }
        }
        out.state = Digest::of(state.as_bytes());
        read.then_some(out)
    }

    /// What of this the door cannot give whole, for whoever just read a catalog.
    pub(crate) fn too_large(&self) -> Option<String> {
        let whole = self.records.len() > MOST_RECORDS;
        (whole || self.oversized > 0).then(|| {
            format!(
                "offers too large for a tree: {} single, {} records of {MOST_RECORDS}",
                self.oversized,
                self.records.len()
            )
        })
    }

    /// One page. The cursor carries the state: pages of two different states are never put together.
    fn cut(self, query: &PageQuery) -> Result<Page, Refusal> {
        let state = &self.state.as_str()[..16];
        let from: usize = if query.cursor.is_empty() {
            0
        } else {
            let (from, of) = query
                .cursor
                .split_once('.')
                .and_then(|(n, of)| Some((n.parse().ok()?, of)))
                .ok_or_else(|| Refusal::from_wire("bad-arguments", 400, "not a cursor", None))?;
            if of != state {
                return Err(Refusal::from_wire(
                    "read-again",
                    503,
                    "the catalog changed",
                    None,
                ));
            }
            from
        };
        let most = match usize::try_from(query.limit) {
            Ok(0) | Err(_) => PAGE,
            Ok(n) => n.min(PAGE),
        };
        let total = self.records.len();
        let mut page = Page::default();
        page.records = self.records.into_iter().skip(from).take(most).collect();
        let next = from.saturating_add(page.records.len());
        if next < total {
            page.next = format!("{next}.{state}");
        }
        Ok(page)
    }
}

impl Shelf {
    /// The offers as they stand now.
    pub(crate) async fn offers(&self) -> Result<Option<Shelved>, Refusal> {
        let list = self.records.list().await?.list();
        let accepted = self.accepted.read().await;
        let now = self.reading.now();
        Ok(Shelved::of(&list, &accepted, &self.reading.order(), now))
    }
}

/// `offer@1.0.0`.
pub(crate) struct OfferTree;

impl Drawn for OfferTree {
    fn page<'a>(&'a self, shelf: &'a Shelf, query: &'a PageQuery) -> Reply<'a, Page> {
        Box::pin(async move {
            let not_read =
                || Refusal::from_wire(REFUSED_NOT_READ, 503, "no catalog is read yet", None);
            let mut page = shelf.offers().await?.ok_or_else(not_read)?.cut(query)?;
            if page.records.is_empty() {
                page.notice = shelf.empty_notice().await?;
            }
            Ok(page)
        })
    }
}
