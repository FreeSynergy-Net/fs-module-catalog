//! What `schedule.set` does not take, and what a stored choice that cannot be read does.
//!
//! Pattern: Test double (the Fake `Reading` with its clock) over the real module and door.

use fs_kernel_types::BasicValue as _;
use fs_objects::{By, Query, Store, StoredObject, TursoStore, Write};
use fs_rpc::OsUserIsPerson;

use crate::auto_read::{HOUR, hourly, later, opened, run_command, value};
use crate::fixtures::*;

#[test]
fn an_interval_with_no_next_time_is_refused() {
    run(async |dir, fake| {
        let (own, _, _) = opened(dir, fake, OsUserIsPerson).await;
        for (frequency, interval) in [
            ("hourly", "4294967295"),
            ("daily", "4000000"),
            ("monthly", "100000"),
        ] {
            let args = [("frequency", frequency), ("interval", interval)];
            let no = run_command(own.as_ref(), "schedule.set", &args).await;
            let status = no.map_err(|r| r.status().code());
            assert_eq!(status.err(), Some(400), "{frequency} {interval}");
        }
        let state = value(own.as_ref(), "schedule", "state").await;
        assert_eq!(state.as_deref(), Some("undecided"), "nothing kept");
    });
}

/// Puts `content` in the place of the stored choice.
async fn spoil(store: &TursoStore, content: serde_json::Value) {
    let mut query = Query::default();
    query.object_type = Some("fs:CatalogSchedule".to_owned());
    let found = Store::query(store, &query).await.unwrap().remove(0);
    let expect = Some(found.rev);
    let object = StoredObject::new(found.envelope, found.content_type, content);
    let by = By::new(me().id.canonical(), me());
    let put = Write::Put { object, expect };
    Store::write_by(store, &by, vec![put]).await.unwrap();
}

#[test]
fn a_stored_choice_that_cannot_be_read_says_so_and_reads_nothing() {
    run(async |dir, fake| {
        let (own, auto, store) = opened(dir, fake.clone(), OsUserIsPerson).await;
        let own = own.as_ref();
        fake.serves(REFERENCE, 5, &["app"]);
        hourly(own).await;
        let kind = "fs:CatalogSchedule";
        let on = |interval: &str| {
            serde_json::json!({ "type": kind, "name": "reading", "fs:state": "on",
                "fs:frequency": "hourly", "fs:interval": interval,
                "fs:since": "1970-01-01T00:00:00Z" })
        };
        for spoiled in [
            serde_json::json!({ "type": kind, "name": "reading" }),
            on("often"),
            on("4294967295"),
        ] {
            spoil(&store, spoiled.clone()).await;
            later(&fake, 1000 * HOUR);
            assert!(!auto.read_if_due().await, "{spoiled}");
            let state = value(own, "schedule", "state").await;
            assert_eq!(state.as_deref(), Some("unreadable"), "{spoiled}");
            assert!(value(own, "schedule", "next").await.is_none());
        }
        // The person answers again, and the choice reads again.
        run_command(own, "schedule.off", &[]).await.unwrap();
        assert_eq!(value(own, "schedule", "state").await.unwrap(), "off");
    });
}
