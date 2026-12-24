//! What every offer test starts with.
//!
//! Pattern: Test double (Fake `Reading`) and the one start of the module over a folder.
#![allow(clippy::format_collect)] // the text of a fixture file

use fs_kernel_types::contract_name::CommandKey;
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fs_catalog_appstream::AppStreamCollection;
use fs_catalog_service::{CatalogCore, ReadFailure, Reading, Records, Why, door};
use fs_kernel_catalogs::software::{
    Declared, OFFER_KIND, Offer, OfferRef, OfferRefusal, Offers, PackageName,
};
use fs_kernel_catalogs::{
    Claims, Exchange, Fetched, Source, SourceId, SourceTrust, TrustRefusal, Vouched,
};
use fs_kernel_interfaces::module::Value;
use fs_kernel_interfaces::object::{Command, Dispatch};
use fs_kernel_registry::Keyed;
use fs_kernel_rights::KindSet;
use fs_kernel_signing::Digest;
use fs_kernel_types::{BasicValue as _, CheckedName, KindName, PersonArt, PersonRef, Reference};
use fs_kernel_way::Caller;
use fs_module_catalog::{Accepted, Expiry, HeldFloor};
use fs_objects::{OpenOptions, TursoStore};
use fs_rpc::{Made, OsUserIsPerson, ProviderName, Reader, Start, own_user_id};

pub(crate) const REFERENCE: &str = "freesynergy";
pub(crate) const OTHER: &str = "other";
pub(crate) const OTHER_URL: &str = "https://example.org/Catalog";

pub(crate) struct Trust;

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
pub(crate) fn file(serial: u64, packages: &[&str]) -> String {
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
        .map(|id| {
            // A package named `...-simple` is a part another one needs.
            let kind = if id.ends_with("-simple") { "component" } else { "program" };
            format!(r#"<component type="desktop-application"><id>{id}</id><name>{id}</name><summary>s</summary><releases>{releases}</releases><custom><value key="fs:kind">{kind}</value></custom></component>"#)
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><components version="1.0" origin="t" fs-serial="{serial}">{components}</components>"#
    )
}

pub(crate) fn accepted(serial: u64, text: &str) -> Accepted {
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
pub(crate) struct Fake {
    pub(crate) files: Mutex<BTreeMap<String, (u64, String)>>,
    /// Until when the file of a source says it is valid, in seconds.
    pub(crate) ends: Mutex<BTreeMap<String, u64>>,
    /// The clock of the module, in seconds.
    pub(crate) now: Mutex<u64>,
    /// What a package of a source declares: `(source, package)` to the declaration its offer gets.
    pub(crate) declares: Mutex<BTreeMap<(String, String), Declared>>,
    /// Why every read fails, while set.
    pub(crate) down: Mutex<Option<Why>>,
}

impl Fake {
    pub(crate) fn serves(&self, source: &str, serial: u64, packages: &[&str]) {
        let kept = (serial, file(serial, packages));
        self.files.lock().unwrap().insert(source.to_owned(), kept);
    }
}

impl Reading for Fake {
    fn read(&self, source: &Source, _: HeldFloor) -> Result<Accepted, String> {
        let files = self.files.lock().unwrap();
        let (serial, text) = files.get(&source.id.0).ok_or("no file")?;
        let mut accepted = accepted(*serial, text);
        let declares = self.declares.lock().unwrap();
        for entry in &mut accepted.entries {
            let offer = entry.as_any().downcast_ref::<Offer>().cloned();
            let Some(mut offer) = offer else { continue };
            let key = (source.id.0.clone(), offer.name.as_str().to_owned());
            if let Some(declared) = declares.get(&key) {
                offer.declared = declared.clone();
                *entry = Box::new(offer);
            }
        }
        accepted.expires = Expiry::of(Claims {
            serial: *serial,
            expires: self.ends.lock().unwrap().get(&source.id.0).copied(),
        });
        Ok(accepted)
    }

    fn read_or_why(&self, source: &Source, floor: HeldFloor) -> Result<Accepted, ReadFailure> {
        let (why, detail) = match *self.down.lock().unwrap() {
            Some(why) => (why, "down".to_owned()),
            None => match self.read(source, floor) {
                Ok(accepted) => return Ok(accepted),
                Err(detail) => (Why::Other, detail),
            },
        };
        Err(ReadFailure { why, detail })
    }

    fn now(&self) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(*self.now.lock().unwrap())
    }

    fn kept(&self, source: &Source, floor: HeldFloor) -> Result<Accepted, String> {
        self.read(source, floor)
    }
}

pub(crate) fn me() -> PersonRef {
    PersonRef {
        id: Reference::parse("urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01").unwrap(),
        art: PersonArt::Person,
        abzug: None,
    }
}

/// One start of the module over `dir`: the owner's link and the neighbour's.
pub(crate) async fn started(dir: &Path, fake: Arc<Fake>) -> (Box<dyn Dispatch>, Reader) {
    let start = Start::new(
        fs_rpc::PrivateDataDir::prepare(dir).expect("a private folder"),
        OsUserIsPerson,
    )
    .with_owner(me());
    let options = OpenOptions::default().with_owner(me());
    let store = TursoStore::open_with(dir.join("c.db"), options)
        .await
        .unwrap();
    let core = CatalogCore::new(Records::new(Arc::new(store)), fake, me(), start.underway());
    let door = door(core, start.ports().unwrap()).await.unwrap();
    let caller = Caller::made_up(own_user_id().unwrap(), None);
    let own = door.linked(door.ports().seat(&caller, None).map(Rc::new));
    let reads = KindSet::of([KindName::parse(OFFER_KIND).unwrap()]);
    let holder = ProviderName::parse("packages").unwrap();
    let readable = Made::readable(&door).expect("the module publishes");
    (Box::new(own), readable.reader_for(&holder, &reads, &caller))
}

pub(crate) fn run(test: impl AsyncFnOnce(&Path, Arc<Fake>)) {
    let dir = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&rt, test(dir.path(), Arc::default()));
}

pub(crate) async fn send(link: &dyn Dispatch, key: &str, args: &[(&str, &str)]) {
    let mut command = Command::new(
        KindName::parse("CatalogSource").unwrap(),
        "Update",
        &CommandKey::parse(key).unwrap(),
    );
    command.what.args = args.iter().map(|(p, t)| Value::new(p, t)).collect();
    link.send(command).await.unwrap();
}

pub(crate) fn name(package: &str) -> PackageName {
    PackageName::new(package).unwrap()
}

pub(crate) fn any(package: &str) -> OfferRef {
    OfferRef::any_source(name(package))
}

pub(crate) fn of(source: &str, package: &str) -> OfferRef {
    OfferRef::from_source(SourceId(source.to_owned()), name(package))
}

pub(crate) async fn from(offers: &dyn Offers, asked: &OfferRef) -> Result<String, OfferRefusal> {
    let offered = offers.offer(asked).await?;
    Ok(offered.provenance().source().0.clone())
}

pub(crate) async fn with_two(own: &dyn Dispatch, fake: &Fake) {
    send(own, "source.add", &[("id", OTHER), ("url", OTHER_URL)]).await;
    fake.serves(REFERENCE, 5, &["app"]);
    fake.serves(OTHER, 9, &["app", "extra"]);
}
