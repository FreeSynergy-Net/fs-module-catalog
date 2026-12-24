//! Who reads what the catalog publishes: the door answers with the list the catalog keeps (the root asks it before it
//! hands out a read link; fs-rpc 0.6.6). A listed holder is read-linked, an unlisted one gets nothing.
//!
//! Pattern: black-box test over the one `build`.
#![cfg(unix)]

use fs_catalog_service::build;
use fs_kernel_types::{
    BasicValue as _, CheckedName as _, PersonArt, PersonRef, ProviderName, Reference,
};
use fs_rpc::{Made, OsUserIsPerson, Start};

fn me() -> PersonRef {
    PersonRef {
        id: Reference::parse("urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01").unwrap(),
        art: PersonArt::Person,
        abzug: None,
    }
}

fn holder(name: &str) -> ProviderName {
    ProviderName::parse(name).expect("a provider name")
}

fn run(test: impl AsyncFnOnce(&dyn Made)) {
    let dir = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&rt, async {
        let start = Start::new(
            fs_rpc::PrivateDataDir::prepare(&dir.path().join("data")).expect("a private folder"),
            OsUserIsPerson,
        )
        .with_owner(me());
        let door = build(&start).await.unwrap();
        test(&door).await;
    });
}

#[test]
fn a_listed_holder_reads_the_published_kinds() {
    run(async |door| {
        assert!(door.readable().is_some(), "the catalog publishes");
        assert!(door.readers().allows(&holder("packages")));
    });
}

#[test]
fn an_unlisted_holder_gets_nothing() {
    run(async |door| {
        for name in ["group", "intruder", "person", "catalog", "setting"] {
            assert!(!door.readers().allows(&holder(name)), "{name}");
        }
    });
}

#[test]
fn the_default_is_nobody_who_is_not_listed() {
    run(async |door| {
        let listed: Vec<_> = door.readers().iter().map(ToString::to_string).collect();
        assert_eq!(
            listed,
            ["packages"],
            "exactly the data default, nobody else"
        );
    });
}
