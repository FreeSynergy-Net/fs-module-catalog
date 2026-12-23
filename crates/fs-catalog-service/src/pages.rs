//! The records the module draws: the sources and the entries as `rows`, the entries also as `tiles`, one entry as
//! `single-record`, the offers as `offer` (`offers.rs`), what they declare as `declared` (`declared.rs`).
//!
//! Pattern: Strategy in a Registry (`FormTable`, one object per form) + Adapter (values of the module as `RecordView`).
//! Which list `rows` shows is its scope: `source`, `schedule`, or `entry` (also the empty scope).

#![allow(clippy::similar_names)] // `self` and `shelf`

use fs_kernel_catalogs::software::{OFFER_FORM, Offer};
use fs_kernel_catalogs::{Entry, Source, SourceId};
use fs_kernel_interfaces::module::{Page, PageQuery, RecordView, Refusal, Value};
use fs_kernel_interfaces::object::Reply;
use fs_kernel_service_kit::forms::{FormKey, FormTable};
use fs_kernel_types::{BasicValue, Flag};
use fs_module_catalog::{AddressKey, SourceRepository};

use crate::core::Shelf;
use crate::declared::{DECLARED_FORM, DeclaredTree};
use crate::description::EntryDescription;
use crate::handlers::{offered_on, offered_on_entries, offered_on_list};
use crate::ids::{SCHEDULE_RECORD, entry_record, source_of_record, source_record};
use crate::offers::OfferTree;
use crate::schedule_view::schedule_view;
use crate::source_state::SourceState;
use crate::types::PACKAGE_FIELD;
use crate::version::EntryVersion;

/// The most records of one page.
const PAGE: usize = 200;

const ROWS: &str = "rows@1.0.0";
const TILES: &str = "tiles@1.1.0";

/// Whether `form` is one that can be searched: a list of records.
pub(crate) fn searchable(form: &str) -> bool {
    let asked = FormKey::parse(form);
    [ROWS, TILES].iter().any(|one| FormKey::parse(one) == asked)
}

fn view(id: String, values: Vec<Value>) -> RecordView {
    let mut view = RecordView::default();
    view.id = id;
    view.values = values;
    view
}

fn entry_view(source: &SourceId, entry: &dyn Entry) -> RecordView {
    view(
        entry_record(source, &entry.id()),
        vec![
            Value::new("label", &entry.title()),
            Value::new("summary", &entry.summary()),
            Value::new("version", EntryVersion::of(entry).as_str()),
            Value::new("source", &source.0),
        ],
    )
}

/// The record of one entry on its own page: the row and the long text, which no list carries.
async fn one_entry(shelf: &Shelf, id: &str) -> Option<RecordView> {
    let accepted = shelf.accepted.read().await;
    accepted.iter().find_map(|(source, held)| {
        let mut all = held.listed(&shelf.listing);
        let entry = all.find(|e| entry_record(source, &e.id()) == id)?;
        let mut record = entry_view(source, entry);
        let text = EntryDescription::of(entry);
        record.values.push(Value::new("description", text.as_str()));
        // The install command is drawn on this reference; an entry that is no software offer has none.
        let offer = entry.as_any().downcast_ref::<Offer>();
        let package = offer.map(|o| Value::new(PACKAGE_FIELD, o.name.as_str()));
        record.values.extend(package);
        Some(record)
    })
}

/// One source as a record of the type `CatalogSource`, with the commands offered on it.
fn source_view(
    source: &Source,
    state: &dyn SourceState,
    reader: Option<String>,
    next: Option<String>,
) -> RecordView {
    // Yes or no is the value object `Flag`: a window shows it in its own language, nobody compares words.
    let (on, shipped) = (Flag::from(source.enabled), Flag::from(source.reference));
    let mut values = vec![
        Value::new("label", &source.id.0),
        Value::new("url", &source.url),
        Value::new("state", &on.canonical()),
        Value::new("reference", &shipped.canonical()),
        Value::new("reading", state.word()),
    ];
    values.extend(state.why().map(|why| Value::new("why", why.word())));
    values.extend(reader.map(|by| Value::new("reader", &by)));
    values.extend(next.map(|at| Value::new("next", &at)));
    let mut record = view(source_record(&source.id), values);
    record.may = offered_on(source);
    record
}

async fn sources(shelf: &Shelf) -> Result<Vec<RecordView>, Refusal> {
    let list = shelf.records.list().await?.list();
    let choice = shelf.records.schedule(&shelf.limits).await?;
    let mut views = Vec::new();
    for source in &list {
        let state = shelf.state_of(source).await?;
        let key = AddressKey::of(&source.url);
        let written = shelf.records.written(&key).await?;
        let reader = written.map(|w| w.by).filter(|by| !by.is_empty());
        // A switched-off source is not read by schedule either.
        let next = choice.next().filter(|_| source.enabled);
        let next = next.map(|at| at.to_string());
        views.push(source_view(source, state.as_ref(), reader, next));
    }
    Ok(views)
}

async fn entries(shelf: &Shelf) -> Vec<RecordView> {
    let accepted = shelf.accepted.read().await;
    accepted
        .iter()
        .flat_map(|(source, held)| {
            let list = held.listed(&shelf.listing);
            list.map(move |e| entry_view(source, e))
        })
        .collect()
}

/// A page of the entries, and why it is empty when it is: what `rows` and `tiles` share.
async fn entry_page(shelf: &Shelf, query: &PageQuery) -> Result<Page, Refusal> {
    let mut page = cut(entries(shelf).await, query)?;
    // The page of offers has no record: the read is offered on the page itself, so an empty page still has its button.
    page.may = offered_on_entries();
    if page.total == Some(0) {
        page.notice = shelf.empty_notice().await?;
    }
    Ok(page)
}

fn unknown_scope(said: &str) -> Refusal {
    Refusal::from_wire("unknown-scope", 404, said, None)
}

/// One page; the cursor is the number of records before it.
pub(crate) fn cut(all: Vec<RecordView>, query: &PageQuery) -> Result<Page, Refusal> {
    let from: usize = if query.cursor.is_empty() {
        0
    } else {
        query
            .cursor
            .parse()
            .map_err(|_| Refusal::from_wire("bad-arguments", 400, "not a cursor", None))?
    };
    let most = match usize::try_from(query.limit) {
        Ok(0) | Err(_) => PAGE,
        Ok(n) => n.min(PAGE),
    };
    let total = all.len();
    let mut page = Page::default();
    page.records = all.into_iter().skip(from).take(most).collect();
    page.total = u64::try_from(total).ok();
    let next = from.saturating_add(page.records.len());
    if next < total {
        page.next = next.to_string();
    }
    Ok(page)
}

/// Pattern: Strategy – what draws one form.
pub(crate) trait Drawn: Send + Sync {
    /// The page of this form.
    fn page<'a>(&'a self, shelf: &'a Shelf, query: &'a PageQuery) -> Reply<'a, Page>;
}

/// `rows`: the list of its scope.
struct Rows;
/// `tiles`: the entries only, the same records as `rows`; the channels are mapped in `catalog/forms.json`.
struct Tiles;
/// `single-record`: the source or entry its scope names.
struct One;

impl Drawn for Rows {
    fn page<'a>(&'a self, shelf: &'a Shelf, query: &'a PageQuery) -> Reply<'a, Page> {
        Box::pin(async move {
            // The two lists of this module, told apart in this one place.
            match query.scope.as_str() {
                "source" => {
                    let mut page = cut(sources(shelf).await?, query)?;
                    page.may = offered_on_list();
                    Ok(page)
                }
                "schedule" => cut(vec![schedule_view(shelf).await?], query),
                "" | "entry" => entry_page(shelf, query).await,
                _ => Err(unknown_scope("source, schedule or entry")),
            }
        })
    }
}

impl Drawn for Tiles {
    fn page<'a>(&'a self, shelf: &'a Shelf, query: &'a PageQuery) -> Reply<'a, Page> {
        Box::pin(async move {
            match query.scope.as_str() {
                "" | "entry" => entry_page(shelf, query).await,
                _ => Err(unknown_scope("entry")),
            }
        })
    }
}

impl Drawn for One {
    fn page<'a>(&'a self, shelf: &'a Shelf, query: &'a PageQuery) -> Reply<'a, Page> {
        Box::pin(async move {
            // The id says which list holds it (`ids.rs`).
            let one = match source_of_record(&query.scope) {
                Some(_) => {
                    let all = sources(shelf).await?;
                    all.into_iter().find(|r| r.id == query.scope)
                }
                None if query.scope == SCHEDULE_RECORD => Some(schedule_view(shelf).await?),
                None => one_entry(shelf, &query.scope).await,
            };
            let mut page = Page::default();
            page.records = one.into_iter().collect();
            Ok(page)
        })
    }
}

/// The forms of the module: the ONE place of registration.
pub(crate) fn forms() -> FormTable<Box<dyn Drawn>> {
    let all: [(&str, Box<dyn Drawn>); 5] = [
        (OFFER_FORM, Box::new(OfferTree)),
        (DECLARED_FORM, Box::new(DeclaredTree)),
        (ROWS, Box::new(Rows)),
        (TILES, Box::new(Tiles)),
        ("single-record@1.2.0", Box::new(One)),
    ];
    let mut table = FormTable::new();
    for (form, drawn) in all {
        let key = FormKey::parse(form).expect("a constant form key");
        table.register(key, drawn).expect("two different forms");
    }
    table
}
