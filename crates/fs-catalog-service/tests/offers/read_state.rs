//! A form is told whether a source was never read, failed (why), or is read and really empty.
//!
//! Pattern: Test double (the Fake `Reading` of the fixtures) over the real module and door.

use std::path::Path;

use fs_catalog_service::Why;
use fs_interfaces::module::{Page, PageQuery};
use fs_interfaces::object::{Command, Dispatch};
use fs_objects::{OpenOptions, Query, Store, TursoStore};
use fs_types::contract_name::CommandKey;
use fs_types::{CheckedName, KindName};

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
    let kind = KindName::parse("CatalogSource").unwrap();
    let key = CommandKey::parse("source.refresh").unwrap();
    let mut command = Command::new(kind, "Update", &key);
    command.what.record = Some("source:freesynergy".to_owned());
    link.send(command).await.is_ok()
}

async fn marks(dir: &Path) -> Vec<String> {
    let options = OpenOptions::default().with_owner(me());
    let store = TursoStore::open_with(dir.join("c.db"), options)
        .await
        .unwrap();
    let mut query = Query::default();
    query.object_type = Some("fs:CatalogReading".to_owned());
    let found = Store::query(&store, &query).await.unwrap();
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
        let never = pair("never-read", "catalog.notice.never-read");
        assert_eq!(noticed(own).await, Some(never));
        assert!(page(own, "source").await.notice.is_none());

        *fake.down.lock().unwrap() = Some(Why::Unreachable);
        assert!(!refresh(own).await);
        let failed = ("read-failed".to_owned(), Some("unreachable".to_owned()));
        assert_eq!(said(own).await, failed);
        let why = pair("read-failed", "catalog.why.unreachable");
        assert_eq!(noticed(own).await, Some(why));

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
