//! The read by schedule: off until a person answered, one read for what was missed, the list kept when it fails.
//!
//! Pattern: Test double (the Fake `Reading` with its clock) over the real module and door.

use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use fs_catalog_service::{AutoRead, CatalogCore, Records, Why, door};
use fs_kernel_interfaces::module::{Page, PageQuery, Refusal, Value};
use fs_kernel_interfaces::object::{
    Budget, Command, Dispatch, Frame, Permit, Permits, ProfileRef, Reply, SECONDS, STEPS,
};
use fs_kernel_types::contract_name::CommandKey;
use fs_kernel_types::{CheckedName, KindName};
use fs_kernel_way::Caller;
use fs_objects::{OpenOptions, Query, Store, TursoStore};
use fs_rpc::handled::Handled;
use fs_rpc::{ActorOfConnection, AllBots, Guarded, OsUserIsPerson, Start, Stop, own_user_id};

use crate::fixtures::*;

pub(crate) const HOUR: u64 = 3600;

pub(crate) async fn opened(
    dir: &Path,
    fake: Arc<Fake>,
    actor: impl ActorOfConnection + 'static,
) -> (Box<dyn Dispatch>, AutoRead, Arc<TursoStore>) {
    let start = Start::new(
        fs_rpc::PrivateDataDir::prepare(dir).expect("a private folder"),
        actor,
    )
    .with_owner(me());
    let options = OpenOptions::default().with_owner(me());
    let store = TursoStore::open_with(dir.join("c.db"), options)
        .await
        .unwrap();
    let store = Arc::new(store);
    let records = Records::new(store.clone());
    let core = CatalogCore::new(records, fake, me(), start.underway());
    let auto = core.auto_read();
    let door = door(core, start.ports().unwrap()).await.unwrap();
    let caller = Caller::made_up(own_user_id().unwrap(), None);
    let own = door.linked(door.ports().seat(&caller, None).map(Rc::new));
    (Box::new(own), auto, store)
}

#[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
pub(crate) async fn run_command(
    link: &dyn Dispatch,
    key: &str,
    args: &[(&str, &str)],
) -> Result<String, Refusal> {
    let kind = KindName::parse("CatalogSchedule").unwrap();
    let key = CommandKey::parse(key).unwrap();
    let mut command = Command::new(kind, "Update", &key);
    command.what.args = args.iter().map(|(p, t)| Value::new(p, t)).collect();
    link.send(command).await.map(|a| a.text)
}

pub(crate) async fn hourly(link: &dyn Dispatch) {
    let args = [("frequency", "hourly"), ("interval", "1")];
    run_command(link, "schedule.set", &args).await.unwrap();
}

async fn page(link: &dyn Dispatch, scope: &str) -> Page {
    let mut query = PageQuery::default();
    "rows@1.0.0".clone_into(&mut query.form);
    scope.clone_into(&mut query.scope);
    let kind = KindName::parse("CatalogSource").unwrap();
    link.page(&kind, query).await.unwrap()
}

/// The value `path` of the first record of `scope`.
pub(crate) async fn value(link: &dyn Dispatch, scope: &str, path: &str) -> Option<String> {
    let records = page(link, scope).await.records;
    let found = records[0].values.iter().find(|v| v.path == path);
    found.map(|v| v.text.clone())
}

pub(crate) fn later(fake: &Fake, seconds: u64) {
    *fake.now.lock().unwrap() += seconds;
}

#[test]
fn nothing_is_read_until_a_person_answered_and_the_list_says_so() {
    run(async |dir, fake| {
        let (own, auto, _) = opened(dir, fake.clone(), OsUserIsPerson).await;
        let own = own.as_ref();
        fake.serves(REFERENCE, 5, &["app"]);
        later(&fake, 1000 * HOUR);
        assert!(!auto.read_if_due().await, "not answered");
        assert_eq!(value(own, "schedule", "state").await.unwrap(), "undecided");
        let empty = page(own, "entry").await;
        assert_eq!(empty.records.len(), 0);
        let said = empty.notice.unwrap();
        assert_eq!(said.text().as_str(), "catalog.notice.undecided");

        run_command(own, "schedule.off", &[]).await.unwrap();
        later(&fake, 1000 * HOUR);
        assert!(!auto.read_if_due().await, "answered no");
        let said = page(own, "entry").await.notice.unwrap();
        assert_eq!(said.text().as_str(), "catalog.notice.never-read");
    });
}

#[test]
fn a_bot_cannot_switch_network_reads_on() {
    run(async |dir, fake| {
        let (own, auto, _) = opened(dir, fake.clone(), AllBots).await;
        fake.serves(REFERENCE, 5, &["app"]);
        for (key, args) in [
            (
                "schedule.set",
                &[("frequency", "hourly"), ("interval", "1")][..],
            ),
            ("schedule.off", &[][..]),
        ] {
            let refused = run_command(own.as_ref(), key, args).await.unwrap_err();
            assert_eq!(refused.status().code(), 403, "{key}");
        }
        later(&fake, 1000 * HOUR);
        assert!(!auto.read_if_due().await);
    });
}

/// Every run profile of this test lists the schedule command: only `human_only` is left to refuse it.
struct ListsSchedule;

impl Permits for ListsSchedule {
    fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
        let keys = vec![CommandKey::parse("schedule.set").unwrap()];
        let budget = Budget::of([(STEPS, 10), (SECONDS, 3600)]);
        Box::pin(std::future::ready(Permit::of(keys, Vec::new(), budget)))
    }
}

#[test]
fn a_run_of_the_person_cannot_switch_network_reads_on() {
    run(async |dir, fake| {
        let start = Start::new(
            fs_rpc::PrivateDataDir::prepare(dir).expect("a private folder"),
            OsUserIsPerson,
        )
        .with_owner(me());
        let options = OpenOptions::default().with_owner(me());
        let store = TursoStore::open_with(dir.join("c.db"), options)
            .await
            .unwrap();
        let records = Records::new(Arc::new(store));
        let core = CatalogCore::new(records, fake, me(), start.underway());
        let ports = start.ports().unwrap().with_permits(ListsSchedule);
        // The door without `build::door`, which gives runs no permits at all: here they have one.
        let door = Guarded::new(Handled::new(core).unwrap(), ports);
        let caller = Caller::made_up(own_user_id().unwrap(), None);
        let person = door.ports().seat(&caller, None).unwrap();
        let profile = ProfileRef::named("test").unwrap();
        let at = fs_kernel_types::Utc::from_millis(0);
        let frame = Frame::new("test", "schedule");
        let started = door.ports().start_run(&person, profile, frame, at).await;
        let seat = door.ports().seat(&caller, Some(started.unwrap()));
        let own = door.linked(seat.map(Rc::new));
        let args = [("frequency", "hourly"), ("interval", "1")];
        let no = run_command(&own, "schedule.set", &args).await.unwrap_err();
        assert_eq!((no.status().code(), no.detail()), (403, "human-only"));
    });
}

#[test]
fn the_interval_is_one_the_data_offers() {
    run(async |dir, fake| {
        let (own, _, _) = opened(dir, fake, OsUserIsPerson).await;
        for (frequency, interval) in [("hourly", "0"), ("weekly", "1"), ("daily", "x")] {
            let args = [("frequency", frequency), ("interval", interval)];
            let no = run_command(own.as_ref(), "schedule.set", &args).await;
            assert_eq!(
                no.unwrap_err().status().code(),
                400,
                "{frequency} {interval}"
            );
        }
    });
}

#[test]
fn a_failed_automatic_read_keeps_the_list_and_says_why_and_when_next() {
    run(async |dir, fake| {
        let (own, auto, _) = opened(dir, fake.clone(), OsUserIsPerson).await;
        let own = own.as_ref();
        fake.serves(REFERENCE, 5, &["app"]);
        hourly(own).await;
        later(&fake, HOUR - 1);
        assert!(!auto.read_if_due().await, "not yet");
        later(&fake, 1);
        assert!(auto.read_if_due().await);
        assert_eq!(page(own, "entry").await.records.len(), 1);

        *fake.down.lock().unwrap() = Some(Why::Unreachable);
        later(&fake, HOUR);
        assert!(auto.read_if_due().await);
        assert_eq!(page(own, "entry").await.records.len(), 1, "kept");
        assert_eq!(value(own, "source", "why").await.unwrap(), "unreachable");
        // The clock stands at two hours: the next try is one interval later, not sooner.
        let next = value(own, "source", "next").await.unwrap();
        assert_eq!(next, "1970-01-01T03:00:00Z");
        later(&fake, HOUR - 1);
        assert!(!auto.read_if_due().await, "no quick retry");
    });
}

#[test]
fn the_record_says_the_schedule_read_not_the_person() {
    run(async |dir, fake| {
        let (own, auto, store) = opened(dir, fake.clone(), OsUserIsPerson).await;
        fake.serves(REFERENCE, 5, &["app"]);
        hourly(own.as_ref()).await;
        later(&fake, HOUR);
        assert!(auto.read_if_due().await);
        let by = value(own.as_ref(), "source", "reader").await;
        assert_eq!(by.as_deref(), Some("schedule"));
        let mut query = Query::default();
        query.object_type = Some("fs:CatalogFloor".to_owned());
        let floors = Store::query(&*store, &query).await.unwrap();
        let filter = fs_objects::ChangeFilter::default();
        let changes = Store::changes_by(&*store, &filter).await.unwrap();
        let floor = changes.iter().find(|c| c.object == floors[0].envelope.id);
        assert_eq!(floor.unwrap().actor, "urn:freesynergy:module:catalog");

        send(own.as_ref(), "source.refresh", &[]).await;
        let by = value(own.as_ref(), "source", "reader").await;
        assert_eq!(by.as_deref(), Some("person"));
    });
}

#[test]
fn what_was_missed_while_off_is_one_read_after_the_start() {
    run(async |dir, fake| {
        fake.serves(REFERENCE, 5, &["app"]);
        {
            let (own, _, _) = opened(dir, fake.clone(), OsUserIsPerson).await;
            hourly(own.as_ref()).await;
        }
        later(&fake, 100 * HOUR);
        let (own, auto, _) = opened(dir, fake.clone(), OsUserIsPerson).await;
        // The loop the module starts: it looks at once.
        let stop = Stop::new();
        let running = tokio::task::spawn_local(auto.clone().run(stop.clone()));
        for _ in 0..500 {
            if page(own.as_ref(), "entry").await.records.len() == 1 {
                break;
            }
            tokio::task::yield_now().await;
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(page(own.as_ref(), "entry").await.records.len(), 1);
        assert!(
            !auto.read_if_due().await,
            "one read, not one per missed hour"
        );
        stop.request();
        running.await.unwrap();

        run_command(own.as_ref(), "schedule.off", &[])
            .await
            .unwrap();
        later(&fake, 100 * HOUR);
        assert!(!auto.read_if_due().await, "switched off");
    });
}
