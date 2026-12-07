//! The read flow with a fake trust, a fake format and a fake delivery: fail closed everywhere.

use std::any::Any;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use fs_kernel_catalogs::{
    CatalogError, Claims, Entry, EntryId, Exchange, Fetched, FileName, ProofFault, Proofs, Reading,
    Skipped, Source, SourceTrust, TrustRefusal, Vouched,
};
use fs_kernel_registry::{Keyed, Registry};
use fs_kernel_signing::Digest;
use fs_module_catalog::{
    CatalogReader, Delivered, Delivery, FileSerials, ReadRefusal, SerialMemory, reference_source,
};

// The files of these tests are `serial|expires|body`; their hashes are fixed text made with sha256sum.
const FIVE: (&str, &str) = (
    "5|100|a",
    "c836c921e5a20b0bd66658b31a07e04bee2164a7c50ee3954a4a9a287eb92d95",
);
const FIVE_FORK: (&str, &str) = (
    "5|100|b",
    "29b6cce0578be2ccd74aa0aa2dca73e470561947d4f2c3f03cf65f2733630355",
);
const FOUR: (&str, &str) = (
    "4|100|a",
    "f950bffa61b745fbc34a66397886587d6c325dda85e4835e5c3607bfe7d523ff",
);
const BROKEN: (&str, &str) = (
    "6|100|broken",
    "e2c7f60f7d59ef20a74cd3a8e05235eab5a49b57a4842a9421482f15a227c267",
);

struct One;
impl Entry for One {
    fn id(&self) -> EntryId {
        EntryId("one".into())
    }
    fn title(&self) -> String {
        String::new()
    }
    fn summary(&self) -> String {
        String::new()
    }
    fn revision(&self) -> String {
        String::new()
    }
    fn property(&self, _: &str) -> Option<String> {
        None
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Counts its full reads.
#[derive(Clone, Default)]
struct Fake(Arc<AtomicUsize>);
impl Keyed for Fake {
    fn key(&self) -> &'static str {
        "fake"
    }
}
impl Exchange for Fake {
    fn kind(&self) -> &'static str {
        "software"
    }
    fn writes(&self) -> bool {
        false
    }
    fn claims(&self, bytes: &[u8]) -> Result<Claims, CatalogError> {
        let mut parts = std::str::from_utf8(bytes).unwrap().split('|');
        let mut number = || parts.next().and_then(|p| p.parse().ok());
        let serial = number().ok_or_else(|| CatalogError::Format("no serial".into()))?;
        Ok(Claims {
            serial,
            expires: number(),
        })
    }
    fn read(&self, bytes: &[u8], _: &Vouched) -> Result<Reading, CatalogError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        if bytes.ends_with(b"broken") {
            return Err(CatalogError::Format("broken".into()));
        }
        let mut reading = Reading::new();
        reading.entries.push(Box::new(One));
        reading.skipped.push(Skipped {
            what: None,
            reason: "no name".into(),
        });
        Ok(reading)
    }
    fn write(&self, _: &[&dyn Entry]) -> Result<Vec<u8>, CatalogError> {
        Err(CatalogError::NotWritable("fake".into()))
    }
}
/// Vouches with the hash it is told when the file under its own key says `good`; it forgets rollback and expiry on purpose.
struct Trust(&'static str, String);
impl Keyed for Trust {
    fn key(&self) -> &str {
        self.0
    }
}
impl SourceTrust for Trust {
    fn check(&self, fetched: &Fetched<'_>) -> Result<Vouched, TrustRefusal> {
        let name = FileName::parse(self.0).unwrap();
        match fetched.proofs.proof(&name, 64).unwrap().as_deref() {
            None => Err(TrustRefusal::Unsigned),
            Some(b"good") => Ok(Vouched::by(
                self,
                fetched.claims.serial,
                Digest::parse(&self.1).unwrap(),
            )),
            Some(_) => Err(TrustRefusal::Invalid),
        }
    }
}

/// The proof files of a fake source, by name.
#[derive(Debug, Clone, Default)]
struct Files(BTreeMap<String, Vec<u8>>);
impl Proofs for Files {
    fn proof(&self, name: &FileName, limit: usize) -> Result<Option<Vec<u8>>, ProofFault> {
        match self.0.get(name.as_str()) {
            Some(bytes) if bytes.len() > limit => Err(ProofFault::TooLarge),
            bytes => Ok(bytes.cloned()),
        }
    }
}

struct Fixed(Vec<u8>, Files);
impl Delivery for Fixed {
    fn deliver(
        &self,
        _: &Source,
        _: &str,
        _: usize,
        take: &mut dyn FnMut(Delivered<'_>),
    ) -> Result<(), String> {
        take(Delivered {
            name: &FileName::parse("catalog.xml").unwrap(),
            file: self.0.clone(),
            proofs: &self.1,
        });
        Ok(())
    }
}

fn reader(
    dir: &Path,
    file: (&str, &str),
    proofs: &[(&str, &str)],
    demand: &[&str],
    reads: &Fake,
) -> CatalogReader {
    let mut trusts: Registry<dyn SourceTrust> = Registry::new();
    for key in ["first", "second"] {
        trusts
            .register(Box::new(Trust(key, file.1.to_owned())))
            .unwrap();
    }
    let mut formats: Registry<dyn Exchange> = Registry::new();
    formats.register(Box::new(reads.clone())).unwrap();
    let proofs = Files(
        proofs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.as_bytes().to_vec()))
            .collect(),
    );
    CatalogReader::new(
        trusts,
        formats,
        Box::new(Fixed(file.0.as_bytes().to_vec(), proofs)),
        Box::new(FileSerials::new(&dir.join("serials.toml"))),
    )
    .demanding(demand)
}

const GOOD: &[(&str, &str)] = &[("first", "good")];

fn run(
    dir: &Path,
    file: (&str, &str),
    proofs: &[(&str, &str)],
    demand: &[&str],
    now: u64,
) -> (Result<usize, ReadRefusal>, usize) {
    let reads = Fake::default();
    let result = reader(dir, file, proofs, demand, &reads)
        .read(&reference_source(), "fake", now)
        .map(|a| a.entries.len());
    (result, reads.0.load(Ordering::SeqCst))
}

fn serial(dir: &Path) -> Option<u64> {
    FileSerials::new(&dir.join("serials.toml"))
        .remembered(&reference_source().url)
        .unwrap()
        .map(|r| r.serial)
}

#[test]
fn a_vouched_file_is_read_and_remembered_and_may_come_again() {
    let dir = tempfile::tempdir().unwrap();
    for _ in 0..2 {
        let (result, reads) = run(dir.path(), FIVE, GOOD, &["first"], 50);
        assert_eq!((result.unwrap(), reads), (1, 1));
        assert_eq!(serial(dir.path()), Some(5));
    }
}

#[test]
fn what_the_format_left_out_reaches_the_caller() {
    let dir = tempfile::tempdir().unwrap();
    let accepted = reader(dir.path(), FIVE, GOOD, &["first"], &Fake::default())
        .read(&reference_source(), "fake", 50)
        .unwrap();
    assert_eq!(accepted.skipped.len(), 1);
    assert_eq!(accepted.vouched[0].by_key(), "first");
}

#[test]
fn without_a_demanded_and_registered_trust_object_nothing_is_read() {
    let dir = tempfile::tempdir().unwrap();
    for demand in [&[][..], &["absent"][..], &["first", "absent"][..]] {
        let (result, reads) = run(dir.path(), FIVE, GOOD, demand, 50);
        assert!(matches!(result, Err(ReadRefusal::NoTrust(_))));
        assert_eq!(reads, 0);
    }
    assert_eq!(serial(dir.path()), None);
}

#[test]
fn every_demanded_object_must_vouch_for_these_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let both = &["first", "second"][..];
    let cases = [
        (FIVE, &[][..], &["first"][..]),
        (FIVE, &[("first", "bad")][..], &["first"][..]),
        (FIVE, GOOD, both),
        // vouched, but for the hash of another file
        ((FIVE.0, FOUR.1), GOOD, &["first"][..]),
    ];
    for (file, proofs, demand) in cases {
        let (result, reads) = run(dir.path(), file, proofs, demand, 50);
        assert!(matches!(result, Err(ReadRefusal::Trust(_))));
        assert_eq!(reads, 0, "no full read without Vouched");
    }
    assert_eq!(serial(dir.path()), None);
}

#[test]
fn rollback_fork_and_expiry_are_refused_even_if_the_object_forgets_them() {
    let dir = tempfile::tempdir().unwrap();
    run(dir.path(), FIVE, GOOD, &["first"], 50).0.unwrap();
    let refused = |file, now| {
        let (result, reads) = run(dir.path(), file, GOOD, &["first"], now);
        assert_eq!(reads, 0);
        match result {
            Err(ReadRefusal::Trust(r)) => r,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(
        refused(FOUR, 50),
        TrustRefusal::Rollback { seen: 5, got: 4 }
    );
    assert_eq!(refused(FIVE_FORK, 50), TrustRefusal::Forked { serial: 5 });
    assert_eq!(refused(FIVE, 100), TrustRefusal::Expired);
    assert_eq!(serial(dir.path()), Some(5));
}

#[test]
fn a_vouched_file_that_cannot_be_read_does_not_move_the_serial() {
    let dir = tempfile::tempdir().unwrap();
    run(dir.path(), FIVE, GOOD, &["first"], 50).0.unwrap();
    let (result, reads) = run(dir.path(), BROKEN, GOOD, &["first"], 50);
    assert!(matches!(result, Err(ReadRefusal::Catalog(_))));
    assert_eq!((reads, serial(dir.path())), (1, Some(5)));
}

#[test]
fn a_serial_from_the_old_file_still_holds_and_a_broken_memory_refuses() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("serials.toml");
    std::fs::write(&path, format!("\"{}\" = 5\n", reference_source().url)).unwrap();
    let (result, _) = run(dir.path(), FOUR, GOOD, &["first"], 50);
    assert!(matches!(
        result,
        Err(ReadRefusal::Trust(TrustRefusal::Rollback { .. }))
    ));
    run(dir.path(), FIVE, GOOD, &["first"], 50).0.unwrap();
    std::fs::write(&path, "[[[").unwrap();
    let (result, reads) = run(dir.path(), FIVE, GOOD, &["first"], 50);
    assert!(matches!(result, Err(ReadRefusal::Memory(_))));
    assert_eq!(reads, 0);
}

#[test]
fn disabled_source_unknown_format_and_oversize_file_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let reads = Fake::default();
    let reader = reader(dir.path(), FIVE, GOOD, &["first"], &reads);
    let mut off = reference_source();
    off.enabled = false;
    assert!(matches!(
        reader.read(&off, "fake", 50),
        Err(ReadRefusal::Disabled)
    ));
    assert!(matches!(
        reader.read(&reference_source(), "other", 50),
        Err(ReadRefusal::NoFormat(_))
    ));
    assert!(matches!(
        reader
            .with_max_bytes(3)
            .read(&reference_source(), "fake", 50),
        Err(ReadRefusal::TooLarge)
    ));
    assert_eq!(reads.0.load(Ordering::SeqCst), 0);
}

#[test]
fn a_delivery_that_hands_over_nothing_is_a_refusal() {
    struct Silent;
    impl Delivery for Silent {
        fn deliver(
            &self,
            _: &Source,
            _: &str,
            _: usize,
            _: &mut dyn FnMut(Delivered<'_>),
        ) -> Result<(), String> {
            Ok(())
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let mut trusts: Registry<dyn SourceTrust> = Registry::new();
    trusts
        .register(Box::new(Trust("first", FIVE.1.to_owned())))
        .unwrap();
    let mut formats: Registry<dyn Exchange> = Registry::new();
    formats.register(Box::new(Fake::default())).unwrap();
    let memory = FileSerials::new(&dir.path().join("serials.toml"));
    let result = CatalogReader::new(trusts, formats, Box::new(Silent), Box::new(memory))
        .demanding(&["first"])
        .read(&reference_source(), "fake", 50);
    assert!(matches!(result, Err(ReadRefusal::Delivery(_))));
}
