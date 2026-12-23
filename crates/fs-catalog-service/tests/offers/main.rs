//! The offers through the door, as a neighbour module gets them: the real mapper of the file, the real door and read
//! link, the contract's `ByLink` and rules.
//!
//! Pattern: Test double (Fake `Reading` that vouches for text it is given) over the real module.
#![cfg(unix)]

mod auto_read;
mod declared;
mod fixtures;
mod list_views;
mod read_state;
mod source_fields;
mod stored_choice;

use fixtures::*;
use fs_catalog_service::CatalogKinds;
use fs_kernel_catalogs::conformance;
use fs_kernel_catalogs::software::{ByLink, OFFER_FORM, OFFER_KIND, OfferRefusal, Offers};
use fs_kernel_interfaces::module::PageQuery;
use fs_kernel_interfaces::object::{Command, Dispatch};
use fs_kernel_rights::{KeptRecord, RecordKinds, check_record_kinds};
use fs_kernel_types::contract_name::CommandKey;
use fs_kernel_types::{CheckedName, KindName};

#[test]
fn a_neighbour_reads_accepted_offers_whole_and_from_the_right_source() {
    run(async |dir, fake| {
        let (own, reader) = started(dir, fake.clone()).await;
        let offers = ByLink::new(reader);
        with_two(own.as_ref(), &fake).await;
        let nothing = offers.offer(&any("app")).await;
        assert_eq!(nothing.err(), Some(OfferRefusal::NotRead));

        // The reference is not read: it might hold the package, so no later source answers for the bare name.
        send(own.as_ref(), "source.refresh", &[("id", OTHER)]).await;
        let bare = from(&offers, &any("app")).await;
        assert_eq!(bare, Err(OfferRefusal::Unknown));
        assert_eq!(from(&offers, &of(OTHER, "app")).await.as_deref(), Ok(OTHER));

        send(own.as_ref(), "source.refresh", &[("id", REFERENCE)]).await;
        let first = from(&offers, &any("app")).await;
        assert_eq!(first.as_deref(), Ok(REFERENCE));
        assert_eq!(from(&offers, &any("extra")).await.as_deref(), Ok(OTHER));

        let held = [any("app"), of(OTHER, "app"), of(REFERENCE, "app")];
        let absent = [any("nothing"), of(REFERENCE, "extra"), of("gone", "app")];
        let report = conformance::run_offers(&offers, &held, &absent).await;
        assert!(report.failures().is_empty(), "{:?}", report.failures());

        // Releases arrive newest first: 12 before 2, never sorted as text.
        let offered = offers.offer(&any("app")).await.unwrap();
        let versions: Vec<&str> = offered
            .offer()
            .releases
            .iter()
            .map(|r| r.version.as_str())
            .collect();
        let expected: Vec<String> = (1..=12).rev().map(|v| format!("0.0.{v}")).collect();
        assert_eq!(versions, expected);
        // What decides an install is what the file said.
        let accepted = accepted(5, &file(5, &["app"]));
        let original = accepted.entries[0]
            .as_any()
            .downcast_ref::<fs_kernel_catalogs::software::Offer>()
            .unwrap();
        let got = &offered.offer().releases[0].artifacts[0];
        let said = &original.releases[0].artifacts[0];
        assert_eq!((&got.cell, &got.digest), (&said.cell, &said.digest));
        assert_eq!((got.size, &got.signature), (said.size, &said.signature));
        assert_eq!(got.mirrors[0].url, said.mirrors[0].url);
        assert_eq!(offered.provenance().accepted().serial, 5);
        // The list shows the newest version, not the change mark of the entry.
        let mut query = fs_kernel_interfaces::module::PageQuery::default();
        "rows@1.0.0".clone_into(&mut query.form);
        let listed = own
            .page(&KindName::parse(OFFER_KIND).unwrap(), query)
            .await
            .unwrap()
            .records;
        let shown = listed[0].values.iter().find(|v| v.path == "version");
        assert_eq!(shown.map(|v| v.text.as_str()), Some("0.0.12"));

        let off = [("id", REFERENCE), ("enabled", "false")];
        send(own.as_ref(), "source.enable", &off).await;
        assert_eq!(from(&offers, &any("app")).await.as_deref(), Ok(OTHER));
        let gone = from(&offers, &of(REFERENCE, "app")).await;
        assert_eq!(gone, Err(OfferRefusal::Unknown));
    });
}

#[test]
fn a_neighbour_sees_offers_only_and_no_id_is_of_two_kinds() {
    run(async |dir, fake| {
        let (own, reader) = started(dir, fake.clone()).await;
        // A source named like a package: the ids stay apart.
        send(
            own.as_ref(),
            "source.add",
            &[("id", "app"), ("url", OTHER_URL)],
        )
        .await;
        fake.serves(REFERENCE, 5, &["app", REFERENCE]);
        fake.serves("app", 6, &[REFERENCE]);
        for id in [REFERENCE, "app"] {
            send(own.as_ref(), "source.refresh", &[("id", id)]).await;
        }
        let mut kept = Vec::new();
        for (form, scope, kind) in [
            ("rows@1.0.0", "source", "CatalogSource"),
            ("rows@1.0.0", "entry", "CatalogEntry"),
            (OFFER_FORM, "", OFFER_KIND),
        ] {
            let mut query = PageQuery::default();
            form.clone_into(&mut query.form);
            scope.clone_into(&mut query.scope);
            let page = own
                .page(&KindName::parse(kind).unwrap(), query.clone())
                .await
                .unwrap();
            assert!(!page.records.is_empty() && page.next.is_empty(), "{kind}");
            for record in &page.records {
                assert!(record.hidden.is_empty(), "{}", record.id);
                let kind = KindName::parse(kind).unwrap();
                assert_eq!(CatalogKinds.kind_of(&record.id), Some(kind.clone()));
                kept.push(KeptRecord::new(&record.id, kind));
            }
            let seen = reader
                .page(&KindName::parse(OFFER_KIND).unwrap(), query)
                .await
                .unwrap();
            let offers = kind == OFFER_KIND;
            assert_eq!(!seen.records.is_empty(), offers, "{kind}");
        }
        assert_eq!(check_record_kinds(&CatalogKinds, &kept), Ok(()));
        let mut ids: Vec<String> = kept.iter().map(|k| format!("{k:?}")).collect();
        let all = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all);
        let sent = reader
            .send(Command::new(
                KindName::parse("CatalogSource").unwrap(),
                "Delete",
                &CommandKey::parse("source.remove").unwrap(),
            ))
            .await;
        assert!(sent.is_err());
    });
}

#[test]
fn an_expired_catalog_is_not_served_by_a_running_module() {
    run(async |dir, fake| {
        let (own, reader) = started(dir, fake.clone()).await;
        let offers = ByLink::new(reader);
        with_two(own.as_ref(), &fake).await;
        for (source, end) in [(REFERENCE, 100), (OTHER, 200)] {
            fake.ends.lock().unwrap().insert(source.to_owned(), end);
            send(own.as_ref(), "source.refresh", &[("id", source)]).await;
        }
        *fake.now.lock().unwrap() = 99;
        let first = from(&offers, &any("app")).await;
        assert_eq!(first.as_deref(), Ok(REFERENCE));

        *fake.now.lock().unwrap() = 100;
        for asked in [any("app"), of(REFERENCE, "app")] {
            let gone = from(&offers, &asked).await;
            assert_eq!(gone, Err(OfferRefusal::Unknown));
        }
        assert_eq!(from(&offers, &of(OTHER, "app")).await.as_deref(), Ok(OTHER));

        *fake.now.lock().unwrap() = 200;
        let nothing = from(&offers, &of(OTHER, "app")).await;
        assert_eq!(nothing, Err(OfferRefusal::NotRead));
    });
}

#[test]
fn after_a_restart_only_the_file_of_the_floor_is_read_back() {
    run(async |dir, fake| {
        {
            let (own, _) = started(dir, fake.clone()).await;
            fake.serves(REFERENCE, 5, &["app"]);
            send(own.as_ref(), "source.refresh", &[("id", REFERENCE)]).await;
        }
        let (_, reader) = started(dir, fake.clone()).await;
        assert!(ByLink::new(reader).offer(&any("app")).await.is_ok());
        // Another file under the same serial, an older one and a newer one that was never accepted.
        for (serial, packages) in [(5, &["app", "x"][..]), (4, &["app"]), (6, &["app"])] {
            fake.serves(REFERENCE, serial, packages);
            let (_, reader) = started(dir, fake.clone()).await;
            let answer = ByLink::new(reader).offer(&any("app")).await;
            assert_eq!(answer.err(), Some(OfferRefusal::NotRead), "{serial}");
        }
    });
}

#[test]
fn the_offer_names_its_package_as_a_typed_reference_for_the_install_command() {
    // Pattern: Contract test - the offer page sends `package` typed `ref:Package`, the value is the offer's name.
    use fs_kernel_types::BasicType;
    let package = fs_catalog_service::type_registry()
        .get(OFFER_KIND)
        .and_then(|t| t.fields.iter().find(|f| f.name == "package").cloned())
        .expect("the offer type has a `package` field");
    assert_eq!(package.basic, BasicType::Reference);
    assert_eq!(package.target, "Package");
    run(async |dir, fake| {
        let (own, _) = started(dir, fake.clone()).await;
        with_two(own.as_ref(), &fake).await;
        send(own.as_ref(), "source.refresh", &[("id", REFERENCE)]).await;
        let mut query = PageQuery::default();
        OFFER_FORM.clone_into(&mut query.form);
        let page = own
            .page(&KindName::parse(OFFER_KIND).unwrap(), query)
            .await
            .unwrap();
        let value = |r: &fs_kernel_interfaces::module::RecordView, path: &str| {
            r.values
                .iter()
                .find(|v| v.path == path)
                .map(|v| v.text.clone())
        };
        let roots: Vec<_> = page
            .records
            .iter()
            .filter(|r| value(r, "part").as_deref() == Some("offer"))
            .collect();
        assert!(roots.len() > 1, "the offers are listed");
        for root in roots {
            assert_eq!(value(root, "package"), value(root, "name"));
            assert!(value(root, "package").is_some());
        }
        let others = page
            .records
            .iter()
            .filter(|r| value(r, "part").as_deref() != Some("offer"));
        assert!(others.into_iter().all(|r| value(r, "package").is_none()));
    });
}

#[test]
fn a_neighbour_that_names_the_type_takes_the_answer_of_the_offer_page() {
    // Pattern: Contract test - a reader names the type of the kind it reads (`PageQuery::of_type`); the page must say that
    // type (`Page::answered`), else the reader refuses it as `unknown-form` (the installed Installed page stayed empty).
    use fs_kernel_interfaces::module::TargetType;
    run(async |dir, fake| {
        let (own, _) = started(dir, fake.clone()).await;
        with_two(own.as_ref(), &fake).await;
        send(own.as_ref(), "source.refresh", &[("id", REFERENCE)]).await;
        let mut query = PageQuery::default().of_type(TargetType::parse(OFFER_KIND).unwrap());
        OFFER_FORM.clone_into(&mut query.form);
        let page = own
            .page(&KindName::parse(OFFER_KIND).unwrap(), query.clone())
            .await
            .unwrap();
        assert_ne!(page.records.len(), 0);
        assert_eq!(query.admit(&page.answered), Ok(()));
        // Another type is not taken from this answer.
        let other = PageQuery::default().of_type(TargetType::parse("CatalogEntry").unwrap());
        assert!(other.admit(&page.answered).is_err());
    });
}
