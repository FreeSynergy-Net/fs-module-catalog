//! The read flow with a fake trust, a fake format and a fake delivery: fail closed everywhere.

mod fakes;

use std::path::Path;
use std::sync::atomic::Ordering;

use fakes::{Fake, Files, Fixed, Trust};
use fs_kernel_catalogs::{Exchange, Source, SourceTrust, TrustRefusal};
use fs_kernel_registry::Registry;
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
        .seen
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
    // The expiry of the file travels with it: over at its second, not before.
    let at = |second| std::time::UNIX_EPOCH + std::time::Duration::from_secs(second);
    assert!(!accepted.expires.passed(at(99)) && accepted.expires.passed(at(100)));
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
fn a_serial_without_a_hash_is_first_contact_and_the_caller_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("serials.toml");
    std::fs::write(&path, format!("\"{}\" = 5\n", reference_source().url)).unwrap();
    let read = || {
        reader(dir.path(), FOUR, GOOD, &["first"], &Fake::default())
            .read(&reference_source(), "fake", 50)
            .unwrap()
            .unhashed
    };
    assert_eq!(read(), Some(5));
    assert_eq!(serial(dir.path()), Some(4));
    assert_eq!(read(), None);
}

#[test]
fn a_broken_memory_refuses() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("serials.toml"), "[[[").unwrap();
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
