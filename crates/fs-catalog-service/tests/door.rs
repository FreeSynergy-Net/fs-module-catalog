//! The module through its door, as a program that links it in holds it: only a person changes the sources.
//!
//! Pattern: black-box test over the one `build`.
#![cfg(unix)]

use fs_kernel_types::contract_name::{CheckedName, CommandKey, KindName};
use std::rc::Rc;

use fs_catalog_service::build;
use fs_kernel_interfaces::module::{PageQuery, StepRef, Value};
use fs_kernel_interfaces::object::Keyed;
use fs_kernel_interfaces::object::{Command, ConditionSpec, Dispatch};
use fs_kernel_types::{BasicValue as _, PersonArt, PersonRef, Reference};
use fs_kernel_way::Caller;
use fs_rpc::{ActorOfConnection, AllBots, OsUserIsPerson, Start, own_user_id};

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
        "Create",
        &CommandKey::parse(key).unwrap(),
    );
    command.what.args = args.iter().map(|(p, t)| Value::new(p, t)).collect();
    command
}

fn rows(scope: &str, search: Option<&str>) -> PageQuery {
    let mut query = PageQuery::default();
    "rows@1.0.0".clone_into(&mut query.form);
    scope.clone_into(&mut query.scope);
    query.filter = search.map(|text| {
        let mut spec = ConditionSpec::default();
        "catalog.search".clone_into(&mut spec.kind);
        spec.args = vec![Value::new("text", text)];
        spec
    });
    query
}

fn run(actor: impl ActorOfConnection + 'static, test: impl AsyncFnOnce(Box<dyn Dispatch>)) {
    let dir = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&rt, async {
        let start = Start::new(
            fs_rpc::PrivateDataDir::prepare(&dir.path().join("data")).expect("a private folder"),
            actor,
        )
        .with_owner(me());
        let door = build(&start).await.unwrap();
        let caller = Caller::made_up(own_user_id().unwrap(), None);
        let seat = door.ports().seat(&caller, None).map(Rc::new);
        test(Box::new(door.linked(seat))).await;
    });
}

#[test]
fn a_person_changes_the_sources_and_searches_them() {
    run(OsUserIsPerson, async |link| {
        let url = "https://example.org/Catalog";
        let add = command("source.add", &[("id", "other"), ("url", url)]);
        link.send(add).await.unwrap();
        for (id, bad) in [
            ("twice", url),
            ("plain", "http://example.org/x"),
            ("local", "/etc"),
            ("Bad/Id", "https://example.org/y"),
        ] {
            let add = command("source.add", &[("id", id), ("url", bad)]);
            assert!(link.send(add).await.is_err(), "{id}");
        }
        let all = link
            .page(
                &KindName::parse("CatalogSource").unwrap(),
                rows("source", None),
            )
            .await
            .unwrap();
        assert_eq!(all.records.len(), 2);
        let found = link
            .page(
                &KindName::parse("CatalogSource").unwrap(),
                rows("source", Some("EXAMPLE")),
            )
            .await
            .unwrap();
        assert_eq!(found.records.len(), 1);

        let off = command("source.enable", &[("id", "other"), ("enabled", "false")]);
        link.send(off).await.unwrap();
        // A disabled source is not read: the refusal comes before any network.
        let refresh = command("source.refresh", &[("id", "other")]);
        let refused = link.send(refresh).await.unwrap_err();
        assert_eq!(refused.kind().key(), "rejected", "{}", refused.detail());

        let reference = command("source.remove", &[("id", "freesynergy")]);
        assert!(link.send(reference).await.is_err());
        link.send(command("source.remove", &[("id", "other")]))
            .await
            .unwrap();
        let left = link
            .page(
                &KindName::parse("CatalogSource").unwrap(),
                rows("source", None),
            )
            .await
            .unwrap();
        assert_eq!(left.records.len(), 1);
    });
}

#[test]
fn a_bot_changes_nothing() {
    run(AllBots, async |link| {
        for (key, args) in [
            (
                "source.add",
                &[("id", "x"), ("url", "https://example.org/x")][..],
            ),
            (
                "source.enable",
                &[("id", "freesynergy"), ("enabled", "false")][..],
            ),
            ("source.remove", &[("id", "freesynergy")][..]),
            ("source.refresh", &[("id", "freesynergy")][..]),
        ] {
            let refused = link.send(command(key, args)).await.unwrap_err();
            assert_eq!(refused.status().code(), 403, "{key}: {}", refused.detail());
        }
    });
}

fn stepped(key: &str, args: &[(&str, &str)], step: &str) -> Command {
    let mut command = command(key, args);
    command.what.step = Some(StepRef::new("window-1", step));
    command
}

#[test]
fn the_list_says_what_is_offered_and_each_source_for_itself() {
    run(OsUserIsPerson, async |link| {
        let add = command(
            "source.add",
            &[("id", "other"), ("url", "https://example.org/x")],
        );
        link.send(add).await.unwrap();
        let off = command("source.enable", &[("id", "other"), ("enabled", "false")]);
        link.send(off).await.unwrap();
        let page = link
            .page(
                &KindName::parse("CatalogSource").unwrap(),
                rows("source", None),
            )
            .await
            .unwrap();
        assert_eq!(
            page.may,
            [
                "source.add",
                "source.refresh",
                "schedule.set",
                "schedule.off"
            ]
        );
        let may = |id: &str| {
            let one = page.records.iter().find(|r| r.id == id).unwrap();
            let mut may = one.may.clone();
            may.sort();
            may
        };
        // The reference source is never removed; a switched off one is not read.
        assert_eq!(
            may("source:freesynergy"),
            ["source.enable", "source.refresh"]
        );
        assert_eq!(may("source:other"), ["source.enable", "source.remove"]);
        // The record alone names the source.
        let mut remove = command("source.remove", &[]);
        remove.what.record = Some("source:other".to_owned());
        link.send(remove).await.unwrap();
    });
}

#[test]
fn a_repeated_step_does_not_run_twice() {
    run(OsUserIsPerson, async |link| {
        let args = [("id", "other"), ("url", "https://example.org/x")];
        let add = || stepped("source.add", &args, "1");
        assert_eq!(link.send(add()).await.unwrap().text, "added");
        let again = link.send(add()).await.unwrap();
        assert_eq!(
            (again.record.as_str(), again.text.as_str()),
            ("source:other", "repeated")
        );
        let gone = stepped("source.remove", &[("id", "other")], "2");
        link.send(gone).await.unwrap();
        // Removed since: the old step does not bring it back.
        assert_eq!(link.send(add()).await.unwrap().text, "repeated");
        let left = link
            .page(
                &KindName::parse("CatalogSource").unwrap(),
                rows("source", None),
            )
            .await
            .unwrap();
        assert_eq!(left.records.len(), 1);
        // The same step for another request is refused, never run.
        let other = [("id", "third"), ("url", "https://example.org/y")];
        let reused = link.send(stepped("source.add", &other, "1")).await;
        assert_eq!(reused.unwrap_err().status().code(), 422);
        let left = link
            .page(
                &KindName::parse("CatalogSource").unwrap(),
                rows("source", None),
            )
            .await
            .unwrap();
        assert_eq!(left.records.len(), 1);
    });
}
