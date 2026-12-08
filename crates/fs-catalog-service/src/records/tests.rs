//! What the commands keep: the records survive a new load, a floor outlives its source and never moves back.
//!
//! Pattern: Round-trip test over the real store.

use std::sync::Arc;

use fs_kernel_catalogs::{Seen, SourceId};
use fs_kernel_signing::Digest;
use fs_module_catalog::{AddressKey, HeldFloor, REFERENCE_ID, SerialMemory, SourceRepository};
use fs_objects::{By, OpenOptions, TursoStore};
use fs_types::{BasicValue as _, PersonArt, PersonRef, Reference};

use super::Records;

fn me() -> PersonRef {
    PersonRef {
        id: Reference::parse("urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01").unwrap(),
        art: PersonArt::Person,
        abzug: None,
    }
}

fn by() -> By {
    By::new(me().id.canonical(), me())
}

#[tokio::test(flavor = "current_thread")]
async fn sources_and_floors_are_kept_and_a_floor_stays_when_its_source_goes() {
    let dir = tempfile::tempdir().unwrap();
    let store = TursoStore::open_with(
        dir.path().join("c.db"),
        OpenOptions::default().with_owner(me()),
    )
    .await
    .unwrap();
    let records = Records::new(Arc::new(store));
    let url = "https://example.org/Catalog";
    let id = SourceId("other".to_owned());

    let mut list = records.list().await.unwrap();
    list.add(url, id.clone()).unwrap();
    list.set_enabled(&SourceId(REFERENCE_ID.to_owned()), false)
        .unwrap();
    for source in list.list() {
        records.keep(&by(), &source).await.unwrap();
    }
    let loaded = records.list().await.unwrap().list();
    assert_eq!(loaded, list.list());

    let key = AddressKey::of(url);
    let seen = Seen {
        serial: 7,
        digest: Digest::of(b"seven"),
    };
    records.raise(&by(), &key, &seen).await.unwrap();
    records.forget(&by(), &id).await.unwrap();
    assert_eq!(records.list().await.unwrap().list().len(), 1);
    // Another spelling of the address has the same floor.
    let again = AddressKey::of("https://example.org/Catalog.git/");
    let floor = records.floor(&again).await.unwrap();
    assert_eq!(floor, Some(seen.clone()));

    let held = HeldFloor::new(again, floor);
    let older = Seen {
        serial: 6,
        digest: Digest::of(b"six"),
    };
    assert!(held.remember(url, &older).is_err(), "rollback");
    let forked = Seen {
        serial: 7,
        digest: Digest::of(b"other"),
    };
    assert!(held.remember(url, &forked).is_err(), "fork");
    assert!(held.remembered("https://example.org/else").is_err());
}
