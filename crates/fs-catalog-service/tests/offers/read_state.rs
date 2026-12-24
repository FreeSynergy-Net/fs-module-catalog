//! A form is told whether a source was never read, failed (why), or is read and really empty.
//!
//! Pattern: Test double (the Fake `Reading` of the fixtures) over the real module and door.

use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use fs_catalog_service::{CatalogCore, Records, Why, door};
use fs_kernel_catalogs::software::{ByLink, OFFER_FORM, OFFER_KIND};
use fs_kernel_interfaces::module::{Page, PageQuery, Refusal};
use fs_kernel_interfaces::object::{Command, Dispatch};
use fs_kernel_registry::Keyed as _;
use fs_kernel_types::contract_name::CommandKey;
use fs_kernel_types::{BasicValue as _, CheckedName, KindName};
use fs_kernel_way::Caller;
use fs_objects::{By, Envelope, OpenOptions, Query, Store, StoredObject, TursoStore, Write};
use fs_rpc::{OsUserIsPerson, Start, own_user_id};

use crate::fixtures::*;

async fn page(link: &dyn Dispatch, scope: &str) -> Page {
    let mut query = PageQuery::default();
    "rows@1.0.0".clone_into(&mut query.form);
    scope.clone_into(&mut query.scope);
    let kind = KindName::parse("CatalogSource").unwrap();
    link.page(&kind, query).await.unwrap()
}

/// The values `reading` and `why` of the reference source.
async fn said(link: &dyn Dispatch) -> (String, Option<String>) {
    let page = page(link, "source").await;
    let one = page.records.iter().find(|r| r.id == "source:freesynergy");
    let value = |path: &str| {
        let values = &one.unwrap().values;
        values
            .iter()
            .find(|v| v.path == path)
            .map(|v| v.text.clone())
    };
    (value("reading").unwrap(), value("why"))
}

/// Kind and text name of the notice of the empty entry list.
async fn noticed(link: &dyn Dispatch) -> Option<(String, String)> {
    let page = page(link, "entry").await;
    page.notice
        .map(|n| (n.kind().as_str().to_owned(), n.text().as_str().to_owned()))
}

fn pair(kind: &str, text: &str) -> (String, String) {
    (kind.to_owned(), text.to_owned())
}

async fn refresh(link: &dyn Dispatch) -> bool {
    refreshed(link).await.is_ok()
}

#[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
async fn refreshed(link: &dyn Dispatch) -> Result<(), Refusal> {
    let kind = KindName::parse("CatalogSource").unwrap();
    let key = CommandKey::parse("source.refresh").unwrap();
    let mut command = Command::new(kind, "Update", &key);
    command.what.record = Some("source:freesynergy".to_owned());
    link.send(command).await.map(|_| ())
}

/// Word, status and detail of the refusal of the offer form.
async fn offers_refused(link: &dyn Dispatch) -> (String, u16, String) {
    let mut query = PageQuery::default();
    OFFER_FORM.clone_into(&mut query.form);
    let kind = KindName::parse(OFFER_KIND).unwrap();
    let no = link.page(&kind, query).await.unwrap_err();
    let word = no.kind().key().to_owned();
    (word, no.status().code(), no.detail().to_owned())
}

fn not_ready(text: &str) -> (String, u16, String) {
    ("not-ready".to_owned(), 409, text.to_owned())
}

async fn store_of(dir: &Path) -> TursoStore {
    let options = OpenOptions::default().with_owner(me());
    TursoStore::open_with(dir.join("c.db"), options)
        .await
        .unwrap()
}

async fn notes(store: &TursoStore) -> Vec<StoredObject> {
    let mut query = Query::default();
    query.object_type = Some("fs:CatalogReading".to_owned());
    Store::query(store, &query).await.unwrap()
}

fn owner() -> By {
    By::new(me().id.canonical(), me())
}

async fn marks(dir: &Path) -> Vec<String> {
    let found = notes(&store_of(dir).await).await;
    let state = |o: &fs_objects::StoredObject| o.content["fs:state"].as_str().map(str::to_owned);
    found.iter().filter_map(state).collect()
}

#[test]
fn the_module_says_never_read_failed_and_really_empty() {
    run(async |dir, fake| {
        let (own, _) = started(dir, fake.clone()).await;
        let own = own.as_ref();
        // The seeded reference source is marked, not only missing.
        assert_eq!(marks(dir).await, ["never-read"]);
        assert_eq!(said(own).await, ("never-read".to_owned(), None));
        let never = pair("never-read", "catalog.notice.undecided");
        assert_eq!(noticed(own).await, Some(never));
        assert!(page(own, "source").await.notice.is_none());
        let offers = offers_refused(own).await;
        assert_eq!(offers, not_ready("catalog.notice.undecided"));

        *fake.down.lock().unwrap() = Some(Why::Unreachable);
        assert!(!refresh(own).await);
        let failed = ("read-failed".to_owned(), Some("unreachable".to_owned()));
        assert_eq!(said(own).await, failed);
        let why = pair("read-failed", "catalog.why.unreachable");
        assert_eq!(noticed(own).await, Some(why));
        let offers = offers_refused(own).await;
        assert_eq!(offers, not_ready("catalog.why.unreachable"));

        *fake.down.lock().unwrap() = None;
        fake.serves(REFERENCE, 5, &[]);
        assert!(refresh(own).await);
        assert_eq!(said(own).await, ("read-empty".to_owned(), None));
        let empty = pair("read-empty", "catalog.notice.read-empty");
        assert_eq!(noticed(own).await, Some(empty));

        fake.serves(REFERENCE, 6, &["app"]);
        assert!(refresh(own).await);
        assert_eq!(said(own).await, ("read".to_owned(), None));
        assert_eq!(noticed(own).await, None);
    });
}

#[test]
fn a_restart_keeps_the_failure_and_says_when_a_read_catalog_is_gone() {
    run(async |dir, fake| {
        {
            let (own, _) = started(dir, fake.clone()).await;
            fake.serves(REFERENCE, 5, &["app"]);
            assert!(refresh(own.as_ref()).await);
        }
        fake.files.lock().unwrap().clear();
        let (own, _) = started(dir, fake.clone()).await;
        let gone = ("read-failed".to_owned(), Some("not-loaded".to_owned()));
        assert_eq!(said(own.as_ref()).await, gone);
        *fake.down.lock().unwrap() = Some(Why::NotTrusted);
        assert!(!refresh(own.as_ref()).await);
        drop(own);
        let (own, _) = started(dir, fake.clone()).await;
        let still = ("read-failed".to_owned(), Some("not-trusted".to_owned()));
        assert_eq!(said(own.as_ref()).await, still);
    });
}

#[test]
fn a_floor_without_a_note_is_not_loaded_never_never_read() {
    run(async |dir, fake| {
        {
            let (own, _) = started(dir, fake.clone()).await;
            fake.serves(REFERENCE, 5, &["app"]);
            assert!(refresh(own.as_ref()).await);
        }
        {
            // An older store: the floor is there, the note is not.
            let store = store_of(dir).await;
            let writes = notes(&store).await.into_iter().map(|o| Write::Delete {
                id: o.envelope.id,
                expect: Some(o.rev),
            });
            let writes = writes.collect();
            Store::write_by(&store, &owner(), writes).await.unwrap();
            assert_eq!(notes(&store).await.len(), 0);
        }
        fake.files.lock().unwrap().clear();
        let (own, _) = started(dir, fake.clone()).await;
        let gone = ("read-failed".to_owned(), Some("not-loaded".to_owned()));
        assert_eq!(said(own.as_ref()).await, gone);
    });
}

#[test]
fn a_note_that_cannot_be_written_changes_nothing_of_the_read() {
    run(async |dir, fake| {
        let store = Arc::new(store_of(dir).await);
        let start = Start::new(
            fs_rpc::PrivateDataDir::prepare(dir).expect("a private folder"),
            OsUserIsPerson,
        )
        .with_owner(me());
        let records = Records::new(store.clone());
        let core = CatalogCore::new(records, fake.clone(), me(), start.underway());
        let door = door(core, start.ports().unwrap()).await.unwrap();
        let caller = Caller::made_up(own_user_id().unwrap(), None);
        let own = door.linked(door.ports().seat(&caller, None).map(Rc::new));
        // More notes than the repository reads: every write of one fails from here on.
        let full = (0..1000).map(|n| {
            let envelope = Envelope::new("fs:CatalogReading", format!("full-{n}"));
            let content = serde_json::json!({ "type": "fs:CatalogReading" });
            let object = StoredObject::new(envelope, "application/activity+json", content);
            Write::Put {
                object,
                expect: None,
            }
        });
        let full = full.collect();
        Store::write_by(&*store, &owner(), full).await.unwrap();

        *fake.down.lock().unwrap() = Some(Why::Unreachable);
        let no = refreshed(&own).await.unwrap_err();
        assert_eq!((no.status().code(), no.detail()), (422, "down"));

        *fake.down.lock().unwrap() = None;
        fake.serves(REFERENCE, 5, &["app"]);
        refreshed(&own).await.unwrap();
        assert_eq!(page(&own, "entry").await.records.len(), 1);
    });
}

#[test]
fn the_record_of_an_entry_refers_to_its_package() {
    run(async |dir, fake| {
        let (own, _) = started(dir, fake.clone()).await;
        fake.serves(REFERENCE, 5, &["app"]);
        assert!(refresh(own.as_ref()).await);
        let listed = page(own.as_ref(), "entry").await.records;
        let mut query = PageQuery::default();
        "single-record@1.2.0".clone_into(&mut query.form);
        query.scope.clone_from(&listed[0].id);
        let kind = KindName::parse("CatalogEntry").unwrap();
        let one = own.page(&kind, query).await.unwrap().records;
        let package = one[0].values.iter().find(|v| v.path == "package");
        assert_eq!(package.map(|v| v.text.as_str()), Some("app"));
    });
}

#[test]
fn a_component_is_not_listed_and_is_still_offered() {
    run(async |dir, fake| {
        let (own, reader) = started(dir, fake.clone()).await;
        fake.serves(REFERENCE, 5, &["app", "app-simple"]);
        assert!(refresh(own.as_ref()).await);
        let listed = page(own.as_ref(), "entry").await.records;
        let ids: Vec<&str> = listed.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["entry:freesynergy/app"]);
        // The neighbour that installs still gets the component.
        let offers = ByLink::new(reader);
        let part = from(&offers, &any("app-simple")).await;
        assert_eq!(part.as_deref(), Ok(REFERENCE));

        // A catalog of components only lists nothing, and says so.
        fake.serves(REFERENCE, 6, &["app-simple"]);
        assert!(refresh(own.as_ref()).await);
        assert_eq!(said(own.as_ref()).await, ("read-empty".to_owned(), None));
        let empty = pair("read-empty", "catalog.notice.read-empty");
        assert_eq!(noticed(own.as_ref()).await, Some(empty));
    });
}
