//! `source.refresh` through the door with a Fake reading: what is refused and what happens to the floor.
//!
//! Pattern: Test double (Fake `Reading`) over the real records and the real door.
#![cfg(unix)]

use fs_kernel_types::contract_name::{CheckedName, CommandKey, KindName};
use std::any::Any;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use fs_catalog_service::{CatalogCore, Reading, Records};
use fs_kernel_catalogs::{Entry, EntryId, Fetched, Source, SourceTrust, TrustRefusal, Vouched};
use fs_kernel_interfaces::module::{PageQuery, Value};
use fs_kernel_interfaces::object::{Command, Dispatch};
use fs_kernel_registry::Keyed;
use fs_kernel_signing::Digest;
use fs_kernel_types::{BasicValue as _, PersonArt, PersonRef, Reference};
use fs_kernel_way::Caller;
use fs_module_catalog::{Accepted, Expiry, HeldFloor, SerialMemory};
use fs_objects::{OpenOptions, TursoStore};
use fs_rpc::handled::Handled;
use fs_rpc::{Guarded, OsUserIsPerson, Start, own_user_id};
use tokio::sync::Notify;

const URL: &str = "https://example.org/Catalog";
const OTHER_SPELLING: &str = "https://example.org/Catalog.git/";

struct One;

impl Entry for One {
    fn id(&self) -> EntryId {
        EntryId("one".into())
    }
    fn title(&self) -> String {
        "One".into()
    }
    fn summary(&self) -> String {
        String::new()
    }
    fn revision(&self) -> String {
        "1".into()
    }
    fn property(&self, _: &str) -> Option<String> {
        None
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

struct Trust;

impl Keyed for Trust {
    fn key(&self) -> &'static str {
        "fake"
    }
}

impl SourceTrust for Trust {
    fn check(&self, _: &Fetched<'_>) -> Result<Vouched, TrustRefusal> {
        Err(TrustRefusal::Unsigned)
    }
}

/// Answers with the file it is set to, whatever the floor says (so the re-check of the service is what is tested), and
/// can be held in the middle of a fetch.
#[derive(Default)]
struct Fake {
    file: Mutex<(u64, &'static str)>,
    handed: Mutex<Vec<Option<u64>>>,
    hold: Mutex<Option<std::sync::mpsc::Receiver<()>>>,
    entered: Notify,
}

impl Fake {
    fn serves(&self, serial: u64, bytes: &'static str) {
        *self.file.lock().unwrap() = (serial, bytes);
    }
    fn reads(&self) -> usize {
        self.handed.lock().unwrap().len()
    }
}

impl Reading for Fake {
    fn read(&self, source: &Source, floor: HeldFloor) -> Result<Accepted, String> {
        let seen = floor
            .remembered(&source.url)
            .map_err(|e| format!("{e:?}"))?;
        let handed = seen.seen.map(|s| s.serial);
        self.handed.lock().unwrap().push(handed);
        let held = self.hold.lock().unwrap().take();
        if let Some(go) = held {
            self.entered.notify_one();
            go.recv().map_err(|e| e.to_string())?;
        }
        let (serial, bytes) = *self.file.lock().unwrap();
        Ok(Accepted {
            entries: vec![Box::new(One)],
            skipped: Vec::new(),
            vouched: vec![Vouched::by(&Trust, serial, Digest::of(bytes.as_bytes()))],
            unhashed: None,
            expires: Expiry::default(),
        })
    }
}

fn me() -> PersonRef {
    PersonRef {
        id: Reference::parse("urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01").unwrap(),
        art: PersonArt::Person,
        abzug: None,
    }
}

fn command(key: &str, args: &[(&str, &str)]) -> Command {
    let mut command = Command::new(
        KindName::parse("CatalogSource").unwrap(),
        "Update",
        &CommandKey::parse(key).unwrap(),
    );
    command.what.args = args.iter().map(|(p, t)| Value::new(p, t)).collect();
    command
}

fn refresh() -> Command {
    command("source.refresh", &[("id", "other")])
}

fn enable(on: &str) -> Command {
    command("source.enable", &[("id", "other"), ("enabled", on)])
}

async fn entries(link: &dyn Dispatch) -> usize {
    let mut query = PageQuery::default();
    "rows@1.0.0".clone_into(&mut query.form);
    link.page(&KindName::parse("CatalogSource").unwrap(), query)
        .await
        .unwrap()
        .records
        .len()
}

fn run(test: impl AsyncFnOnce(&dyn Dispatch, &Fake)) {
    let dir = tempfile::tempdir().unwrap();
    let fake = Arc::new(Fake::default());
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&rt, async {
        let start = Start::new(
            fs_rpc::PrivateDataDir::prepare(dir.path()).expect("a private folder"),
            OsUserIsPerson,
        )
        .with_owner(me());
        let options = OpenOptions::default().with_owner(me());
        let store = TursoStore::open_with(dir.path().join("c.db"), options)
            .await
            .unwrap();
        let core = CatalogCore::new(
            Records::new(Arc::new(store)),
            fake.clone(),
            me(),
            start.underway(),
        );
        let door = Guarded::new(Handled::new(core).unwrap(), start.ports().unwrap());
        let caller = Caller::made_up(own_user_id().unwrap(), None);
        let link = door.linked(door.ports().seat(&caller, None).map(Rc::new));
        let add = command("source.add", &[("id", "other"), ("url", URL)]);
        link.send(add).await.unwrap();
        test(&link, &fake).await;
    });
}

#[test]
fn a_disabled_source_is_not_fetched_and_shows_nothing() {
    run(async |link, fake| {
        fake.serves(7, "seven");
        link.send(refresh()).await.unwrap();
        assert_eq!(entries(link).await, 1);
        link.send(enable("false")).await.unwrap();
        let refused = link.send(refresh()).await.unwrap_err();
        assert_eq!(refused.status().code(), 422, "{}", refused.detail());
        assert_eq!(fake.reads(), 1, "never asked");
        assert_eq!(entries(link).await, 0);
    });
}

#[test]
fn a_source_switched_off_during_the_fetch_keeps_nothing() {
    run(async |link, fake| {
        fake.serves(7, "seven");
        let (go, held) = std::sync::mpsc::channel();
        *fake.hold.lock().unwrap() = Some(held);
        let meanwhile = async {
            fake.entered.notified().await;
            link.send(enable("false")).await.unwrap();
            go.send(()).unwrap();
        };
        let (refreshed, ()) = tokio::join!(link.send(refresh()), meanwhile);
        let refused = refreshed.unwrap_err();
        assert_eq!(refused.status().code(), 409, "{}", refused.detail());
        assert_eq!(entries(link).await, 0);
        link.send(enable("true")).await.unwrap();
        link.send(refresh()).await.unwrap();
        assert_eq!(
            fake.handed.lock().unwrap().last(),
            Some(&None),
            "no floor was raised"
        );
    });
}

#[test]
fn a_rollback_or_fork_is_refused_also_after_remove_and_add() {
    run(async |link, fake| {
        fake.serves(7, "seven");
        link.send(refresh()).await.unwrap();
        let remove = command("source.remove", &[("id", "other")]);
        link.send(remove).await.unwrap();
        let add = command("source.add", &[("id", "other"), ("url", OTHER_SPELLING)]);
        link.send(add).await.unwrap();
        for (serial, bytes) in [(6, "six"), (7, "another seven")] {
            fake.serves(serial, bytes);
            let refused = link.send(refresh()).await.unwrap_err();
            assert_eq!(
                refused.status().code(),
                409,
                "{serial}: {}",
                refused.detail()
            );
            assert_eq!(entries(link).await, 0);
        }
        fake.serves(7, "seven");
        link.send(refresh()).await.unwrap();
        // Every read after the first got the floor 7: the refused ones neither raised nor lowered it.
        let handed = fake.handed.lock().unwrap().clone();
        assert_eq!(handed, [None, Some(7), Some(7), Some(7)]);
    });
}

#[test]
fn a_repeated_refresh_step_does_not_fetch_again() {
    run(async |link, fake| {
        fake.serves(7, "seven");
        let step = || {
            let mut again = refresh();
            again.what.step = Some(fs_kernel_interfaces::module::StepRef::new("window-1", "1"));
            again
        };
        link.send(step()).await.unwrap();
        assert_eq!(link.send(step()).await.unwrap().text, "repeated");
        assert_eq!(fake.reads(), 1);
    });
}
