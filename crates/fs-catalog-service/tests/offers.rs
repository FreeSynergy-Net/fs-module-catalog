//! The offers through the door, as a neighbour module gets them: the real mapper of the file, the real door and read
//! link, the contract's `ByLink` and rules.
//!
//! Pattern: Test double (Fake `Reading` that vouches for text it is given) over the real module.
#![cfg(unix)]

use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fs_catalog_appstream::AppStreamCollection;
use fs_catalog_service::{CatalogCore, CatalogKinds, Reading, Records, door};
use fs_interfaces::module::{PageQuery, Value};
use fs_interfaces::object::{Command, Dispatch};
use fs_kernel_catalogs::software::{
    ByLink, OFFER_FORM, OFFER_KIND, OfferRef, OfferRefusal, Offers, PackageName,
};
use fs_kernel_catalogs::{
    Claims, Exchange, Fetched, Source, SourceId, SourceTrust, TrustRefusal, Vouched, conformance,
};
use fs_kernel_registry::Keyed;
use fs_kernel_rights::{KeptRecord, KindSet, RecordKinds, check_record_kinds};
use fs_kernel_signing::Digest;
use fs_module_catalog::{Accepted, Expiry, HeldFloor};
use fs_objects::{OpenOptions, TursoStore};
use fs_rpc::{Caller, Made, OsUserIsPerson, ProviderName, Reader, Start, own_user_id};
use fs_types::{BasicValue as _, CheckedName, KindName, PersonArt, PersonRef, Reference};

const REFERENCE: &str = "freesynergy";
const OTHER: &str = "other";
const OTHER_URL: &str = "https://example.org/Catalog";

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

/// A catalog file with these components; `app` has the releases 0.0.1 to 0.0.12.
fn file(serial: u64, packages: &[&str]) -> String {
    let artifact = |version: u32| {
        format!(
            r#"<artifacts><artifact type="binary" platform="x86_64-linux-gnu" fs-format="rpm" fs-signature="https://example.org/{version}.asc"><location>https://example.org/{version}.rpm</location><checksum type="sha256">{}</checksum><size type="download">{version}</size></artifact></artifacts>"#,
            Digest::of(&version.to_le_bytes()).as_str()
        )
    };
    let releases: String = (1..=12)
        .map(|v| format!(r#"<release version="0.0.{v}">{}</release>"#, artifact(v)))
        .collect();
    let components: String = packages
        .iter()
        .map(|id| format!(r#"<component type="desktop-application"><id>{id}</id><name>{id}</name><summary>s</summary><releases>{releases}</releases><custom><value key="fs:kind">program</value></custom></component>"#))
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><components version="1.0" origin="t" fs-serial="{serial}">{components}</components>"#
    )
}

fn accepted(serial: u64, text: &str) -> Accepted {
    let vouched = Vouched::by(&Trust, serial, Digest::of(text.as_bytes()));
    let reading = AppStreamCollection::new()
        .read(text.as_bytes(), &vouched)
        .unwrap();
    Accepted {
        entries: reading.entries,
        skipped: reading.skipped,
        vouched: vec![vouched],
        unhashed: None,
        expires: Expiry::default(),
    }
}

/// Serves one file per source; what it read is also what is "kept".
#[derive(Default)]
struct Fake {
    files: Mutex<BTreeMap<String, (u64, String)>>,
    /// Until when the file of a source says it is valid, in seconds.
    ends: Mutex<BTreeMap<String, u64>>,
    /// The clock of the module, in seconds.
    now: Mutex<u64>,
}

impl Fake {
    fn serves(&self, source: &str, serial: u64, packages: &[&str]) {
        let kept = (serial, file(serial, packages));
        self.files.lock().unwrap().insert(source.to_owned(), kept);
    }
}

impl Reading for Fake {
    fn read(&self, source: &Source, _: HeldFloor) -> Result<Accepted, String> {
        let files = self.files.lock().unwrap();
        let (serial, text) = files.get(&source.id.0).ok_or("no file")?;
        let mut accepted = accepted(*serial, text);
        accepted.expires = Expiry::of(Claims {
            serial: *serial,
            expires: self.ends.lock().unwrap().get(&source.id.0).copied(),
        });
        Ok(accepted)
    }

    fn now(&self) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(*self.now.lock().unwrap())
    }

    fn kept(&self, source: &Source, floor: HeldFloor) -> Result<Accepted, String> {
        self.read(source, floor)
    }
}

fn me() -> PersonRef {
    PersonRef {
        id: Reference::parse("urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01").unwrap(),
        art: PersonArt::Person,
        abzug: None,
    }
}

/// One start of the module over `dir`: the owner's link and the neighbour's.
async fn started(dir: &Path, fake: Arc<Fake>) -> (Box<dyn Dispatch>, Reader) {
    let start = Start::new(dir, OsUserIsPerson).with_owner(me());
    let options = OpenOptions::default().with_owner(me());
    let store = TursoStore::open_with(dir.join("c.db"), options)
        .await
        .unwrap();
    let core = CatalogCore::new(Records::new(Arc::new(store)), fake, me(), start.underway());
    let door = door(core, start.ports().unwrap()).await.unwrap();
    let caller = Caller::new(own_user_id().unwrap(), None);
    let own = door.linked(door.ports().seat(&caller, None).map(Rc::new));
    let reads = KindSet::of([KindName::parse(OFFER_KIND).unwrap()]);
    let holder = ProviderName::parse("test.packages").unwrap();
    let readable = Made::readable(&door).expect("the module publishes");
    (Box::new(own), readable.reader_for(&holder, &reads, &caller))
}

fn run(test: impl AsyncFnOnce(&Path, Arc<Fake>)) {
    let dir = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&rt, test(dir.path(), Arc::default()));
}

async fn send(link: &dyn Dispatch, key: &str, args: &[(&str, &str)]) {
    let mut command = Command::new("CatalogSource", "Update", key);
    command.what.args = args.iter().map(|(p, t)| Value::new(p, t)).collect();
    link.send(command).await.unwrap();
}

fn name(package: &str) -> PackageName {
    PackageName::new(package).unwrap()
}

fn any(package: &str) -> OfferRef {
    OfferRef::any_source(name(package))
}

fn of(source: &str, package: &str) -> OfferRef {
    OfferRef::from_source(SourceId(source.to_owned()), name(package))
}

async fn from(offers: &dyn Offers, asked: &OfferRef) -> Result<String, OfferRefusal> {
    let offered = offers.offer(asked).await?;
    Ok(offered.provenance().source().0.clone())
}

async fn with_two(own: &dyn Dispatch, fake: &Fake) {
    send(own, "source.add", &[("id", OTHER), ("url", OTHER_URL)]).await;
    fake.serves(REFERENCE, 5, &["app"]);
    fake.serves(OTHER, 9, &["app", "extra"]);
}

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
        assert!(report.failures.is_empty(), "{:?}", report.failures);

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
        let mut query = fs_interfaces::module::PageQuery::default();
        "rows@1.0.0".clone_into(&mut query.form);
        let listed = own.page("", query).await.unwrap().records;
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
            let page = own.page("", query.clone()).await.unwrap();
            assert!(!page.records.is_empty() && page.next.is_empty(), "{kind}");
            for record in &page.records {
                assert!(record.hidden.is_empty(), "{}", record.id);
                let kind = KindName::parse(kind).unwrap();
                assert_eq!(CatalogKinds.kind_of(&record.id), Some(kind.clone()));
                kept.push(KeptRecord::new(&record.id, kind));
            }
            let seen = reader.page(OFFER_KIND, query).await.unwrap();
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
            .send(Command::new("CatalogSource", "Delete", "source.remove"))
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
