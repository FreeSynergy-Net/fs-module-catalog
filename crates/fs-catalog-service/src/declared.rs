//! What a package declares, as the form `declared@1.0.0`: a tree by `parent`, computed from the accepted catalogs.
//!
//! Pattern: Adapter (the `Declared` of an offer, flattened into records) behind the Strategy `Drawn`; which source
//! answers is [`Answered`]'s (Tell, don't ask). The rows state only what a package CLAIMS (its own types, carried by
//! the signed catalog). SECURITY, fail closed: a package without a declaration, an unknown one, one of a source that is
//! not accepted, and one with a value that cannot be said has NO row; a missing row means "not declared", never "none".
//!
//! Tree: the package (`part` package) -> `kind` (name = the kind) -> `field` (name, `basic` = the basic type); and the
//! package -> `uses` (name = the module) -> `kind` (name = a kind of that module).

#![allow(clippy::similar_names)] // `self` and `shelf`

use fs_kernel_catalogs::software::{Declared, OfferId, OfferRef, PackageName};
use fs_kernel_interfaces::module::{AnsweredType, Page, PageQuery, RecordView, Refusal, Value};
use fs_kernel_interfaces::object::Reply;
use fs_kernel_types::CheckedName as _;
use fs_module_catalog::SourceRepository;

use crate::answering::{Answer, Answered};
use crate::core::Shelf;
use crate::ids::{DECLARED_KIND, DECLARED_PREFIX};
use crate::pages::{Drawn, cut};

/// The form of this module's declared facts.
pub(crate) const DECLARED_FORM: &str = "declared@1.0.0";

/// One record: its id, its parent (none for the root), what it is, its name and its basic type.
fn record(
    id: &str,
    parent: Option<&str>,
    part: &str,
    name: &str,
    basic: Option<&str>,
) -> RecordView {
    let mut view = RecordView::default();
    id.clone_into(&mut view.id);
    view.values
        .extend(parent.map(|up| Value::new("parent", up)));
    view.values.push(Value::new("part", part));
    view.values.push(Value::new("name", name));
    view.values
        .extend(basic.map(|word| Value::new("basic", word)));
    view
}

/// The rows of one declaration under the id `root`; `None` when nothing is declared or a value cannot be said.
fn rows(root: &str, package: &PackageName, declared: &Declared) -> Option<Vec<RecordView>> {
    if declared.kinds.is_empty() && declared.uses.is_empty() {
        return None;
    }
    let mut out = vec![record(root, None, "package", package.as_str(), None)];
    let below = |id: &str, count: usize| format!("{id}#{}", count + 1);
    let mut level = 0;
    for kind in &declared.kinds {
        let kind_id = below(root, level);
        level += 1;
        out.push(record(
            &kind_id,
            Some(root),
            "kind",
            kind.kind.as_str(),
            None,
        ));
        for (index, field) in kind.fields.iter().enumerate() {
            // `unknown` is no word a catalog may state: the whole package is then left out.
            let word = field.basic.word();
            if word == "unknown" {
                return None;
            }
            let id = below(&kind_id, index);
            out.push(record(
                &id,
                Some(&kind_id),
                "field",
                &field.name,
                Some(word),
            ));
        }
    }
    for uses in &declared.uses {
        let uses_id = below(root, level);
        level += 1;
        out.push(record(
            &uses_id,
            Some(root),
            "uses",
            uses.module.as_str(),
            None,
        ));
        for (index, kind) in uses.kinds.iter().enumerate() {
            let id = below(&uses_id, index);
            out.push(record(&id, Some(&uses_id), "kind", kind.as_str(), None));
        }
    }
    Some(out)
}

/// The record id of a declaration: the id of the offer it belongs to, behind the prefix.
fn root_of(asked: &OfferRef) -> String {
    format!("{DECLARED_PREFIX}{}", OfferId::of(asked).as_str())
}

fn of_answer(answer: &Answer<'_>, only: Option<&PackageName>) -> Vec<RecordView> {
    if only.is_some_and(|name| name != answer.package) {
        return Vec::new();
    }
    let declared = &answer.offer.declared;
    let named = OfferRef::from_source(answer.source.id.clone(), answer.package.clone());
    let mut out = rows(&root_of(&named), answer.package, declared).unwrap_or_default();
    if answer.first {
        let bare = OfferRef::any_source(answer.package.clone());
        out.extend(rows(&root_of(&bare), answer.package, declared).unwrap_or_default());
    }
    out
}

impl Shelf {
    /// The declarations as they stand now: `None` while no enabled source is read and unexpired.
    /// `only` is one package, or every package.
    pub(crate) async fn declarations(
        &self,
        only: Option<&PackageName>,
    ) -> Result<Option<Vec<RecordView>>, Refusal> {
        let list = self.records.list().await?.list();
        let accepted = self.accepted.read().await;
        let answered = Answered::of(&list, &accepted, self.reading.now());
        let rows = answered.answers.iter().flat_map(|a| of_answer(a, only));
        Ok(answered.read.then(|| rows.collect()))
    }
}

/// `declared@1.0.0`; the scope is one package (empty: all).
pub(crate) struct DeclaredTree;

impl Drawn for DeclaredTree {
    fn page<'a>(&'a self, shelf: &'a Shelf, query: &'a PageQuery) -> Reply<'a, Page> {
        Box::pin(async move {
            // The wire edge: a package name is parsed once, here.
            let only = if query.scope.is_empty() {
                None
            } else {
                let name = PackageName::new(&query.scope);
                Some(name.ok_or_else(|| {
                    Refusal::from_wire("bad-arguments", 400, "not a package name", None)
                })?)
            };
            let Some(all) = shelf.declarations(only.as_ref()).await? else {
                return Err(shelf.not_read().await);
            };
            let mut page = cut(all, query)?;
            // The echo of the type (`PageQuery::admit` of a neighbour that names the type).
            page.answered = AnsweredType::read(DECLARED_KIND);
            Ok(page)
        })
    }
}
