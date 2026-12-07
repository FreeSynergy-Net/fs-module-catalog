//! The trust objects `openpgp-catalog` and `tuf`, alone and inside the read flow, with generated test keys.

#[path = "../../fs-signing-openpgp/tests/keys/mod.rs"]
mod keys;

use std::collections::BTreeMap;

use fs_kernel_catalogs::{
    CatalogError, Claims, Entry, Exchange, Fetched, FileName, ProofFault, Proofs, Reading, Seen,
    Source, SourceTrust, TrustRefusal, Vouched,
};
use fs_kernel_registry::{Keyed, Registry};
use fs_kernel_signing::Digest;
use fs_module_catalog::{
    CatalogReader, Delivered, Delivery, FileSerials, OPENPGP_CATALOG, OpenPgpCatalog, ReadRefusal,
    TrustedKeys, Tuf, reference_source, standard_trust,
};
use pgp::composed::SignedSecretKey;

// `5|100|a`: serial 5, valid before second 100; hash made with sha256sum.
const FIVE: &[u8] = b"5|100|a";
const FIVE_HASH: &str = "c836c921e5a20b0bd66658b31a07e04bee2164a7c50ee3954a4a9a287eb92d95";

fn trusted(key: &SignedSecretKey) -> TrustedKeys {
    TrustedKeys::only(&[&keys::public(key)]).unwrap()
}

fn claims() -> Claims {
    Claims {
        serial: 5,
        expires: Some(100),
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

fn catalog() -> FileName {
    FileName::parse("catalog.xml").unwrap()
}

/// A source with this signature beside `catalog.xml`, or with nothing.
fn beside(signature: Option<&[u8]>) -> Files {
    Files(
        signature
            .map(|s| ("catalog.xml.asc".to_owned(), s.to_vec()))
            .into_iter()
            .collect(),
    )
}

fn ask(
    trust: &dyn SourceTrust,
    file: &[u8],
    proof: Option<&[u8]>,
    seen: Option<&Seen>,
    now: u64,
) -> Result<Vouched, TrustRefusal> {
    let source = reference_source();
    let (name, files) = (catalog(), beside(proof));
    let mut fetched = Fetched::new(&source, &name, file, claims(), now).with_proofs(&files);
    if let Some(seen) = seen {
        fetched = fetched.with_seen(seen);
    }
    trust.check(&fetched)
}

#[test]
fn a_signed_and_fresh_file_is_vouched_for_with_its_measured_hash() {
    let key = keys::key("catalog");
    let trust = OpenPgpCatalog::new(trusted(&key));
    let proof = keys::sign(&key, FIVE);
    let vouched = ask(&trust, FIVE, Some(&proof), None, 99).unwrap();
    assert_eq!(vouched.by_key(), OPENPGP_CATALOG);
    assert_eq!(vouched.seen().serial, 5);
    assert_eq!(vouched.seen().digest.as_str(), FIVE_HASH);
    // the same file comes again
    assert!(ask(&trust, FIVE, Some(&proof), Some(vouched.seen()), 99).is_ok());
}

#[test]
fn wrong_key_tampered_truncated_and_missing_signatures_are_refused() {
    let (key, other) = (keys::key("catalog"), keys::key("other"));
    let trust = OpenPgpCatalog::new(trusted(&key));
    let good = keys::sign(&key, FIVE);
    let refused =
        |file: &[u8], proof: Option<&[u8]>| ask(&trust, file, proof, None, 50).unwrap_err();
    assert_eq!(refused(FIVE, None), TrustRefusal::Unsigned);
    assert_eq!(
        refused(FIVE, Some(&keys::sign(&other, FIVE))),
        TrustRefusal::Invalid
    );
    assert_eq!(refused(b"5|100|b", Some(&good)), TrustRefusal::Invalid);
    for bad in [&good[..0], &good[..good.len() / 3], &good[..good.len() / 2]] {
        assert_eq!(refused(FIVE, Some(bad)), TrustRefusal::Invalid);
    }
    let builtin = OpenPgpCatalog::new(TrustedKeys::builtin());
    assert_eq!(
        ask(&builtin, FIVE, Some(&good), None, 50).unwrap_err(),
        TrustRefusal::Invalid
    );
    let empty = OpenPgpCatalog::new(TrustedKeys::only(&[]).unwrap());
    assert_eq!(
        ask(&empty, FIVE, Some(&good), None, 50).unwrap_err(),
        TrustRefusal::NoRoot
    );
}

#[test]
fn a_signature_that_cannot_be_had_is_a_fault_and_not_unsigned() {
    let trust = OpenPgpCatalog::new(trusted(&keys::key("catalog")));
    let huge = vec![b'x'; 64 * 1024 + 1];
    let r = ask(&trust, FIVE, Some(&huge), None, 50);
    assert!(matches!(r, Err(TrustRefusal::Failed(_))), "{r:?}");
}

#[test]
fn a_good_signature_does_not_save_an_expired_old_or_forked_file() {
    let key = keys::key("catalog");
    let trust = OpenPgpCatalog::new(trusted(&key));
    let proof = keys::sign(&key, FIVE);
    let seen = |serial, hash: &str| Seen {
        serial,
        digest: Digest::parse(hash).unwrap(),
    };
    for now in [100, 101] {
        assert_eq!(
            ask(&trust, FIVE, Some(&proof), None, now).unwrap_err(),
            TrustRefusal::Expired
        );
    }
    assert_eq!(
        ask(&trust, FIVE, Some(&proof), Some(&seen(6, FIVE_HASH)), 50).unwrap_err(),
        TrustRefusal::Rollback { seen: 6, got: 5 }
    );
    let another = "0".repeat(64);
    assert_eq!(
        ask(&trust, FIVE, Some(&proof), Some(&seen(5, &another)), 50).unwrap_err(),
        TrustRefusal::Forked { serial: 5 }
    );
}

#[test]
fn tuf_never_vouches_without_a_root_and_not_yet_with_one() {
    for root in [None, Some(Vec::new())] {
        assert_eq!(
            ask(&Tuf::new(root), FIVE, Some(b"x"), None, 50).unwrap_err(),
            TrustRefusal::NoRoot
        );
    }
    let rooted = Tuf::new(Some(b"{}".to_vec()));
    for proof in [None, Some(&b"x"[..])] {
        let r = ask(&rooted, FIVE, proof, None, 50);
        assert!(matches!(r, Err(TrustRefusal::Failed(_))), "{r:?}");
    }
}

struct Fake;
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
    fn claims(&self, _: &[u8]) -> Result<Claims, CatalogError> {
        Ok(claims())
    }
    fn read(&self, _: &[u8], _: &Vouched) -> Result<Reading, CatalogError> {
        Ok(Reading::new())
    }
    fn write(&self, _: &[&dyn Entry]) -> Result<Vec<u8>, CatalogError> {
        Err(CatalogError::NotWritable("fake".into()))
    }
}

struct Fixed(Vec<u8>);
impl Delivery for Fixed {
    fn deliver(
        &self,
        _: &Source,
        _: &str,
        _: usize,
        take: &mut dyn FnMut(Delivered<'_>),
    ) -> Result<(), String> {
        take(Delivered {
            name: &catalog(),
            file: FIVE.to_vec(),
            proofs: &beside(Some(&self.0)),
        });
        Ok(())
    }
}

fn read(
    key: &SignedSecretKey,
    root: Option<Vec<u8>>,
    dir: &std::path::Path,
) -> Result<Vec<String>, ReadRefusal> {
    let trust = standard_trust(trusted(key), root).unwrap();
    let mut formats: Registry<dyn Exchange> = Registry::new();
    formats.register(Box::new(Fake)).unwrap();
    CatalogReader::new(
        trust.objects,
        formats,
        Box::new(Fixed(keys::sign(key, FIVE))),
        Box::new(FileSerials::new(&dir.join("serials.toml"))),
    )
    .demanding(&trust.demand)
    .read(&reference_source(), "fake", 50)
    .map(|a| a.vouched.iter().map(|v| v.by_key().to_owned()).collect())
}

#[test]
fn the_reader_reads_with_openpgp_and_refuses_everything_once_a_tuf_root_is_set() {
    let key = keys::key("catalog");
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(read(&key, None, dir.path()).unwrap(), [OPENPGP_CATALOG]);
    for root in [Vec::new(), b"{}".to_vec()] {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            read(&key, Some(root), dir.path()),
            Err(ReadRefusal::Trust(
                TrustRefusal::NoRoot | TrustRefusal::Failed(_)
            ))
        ));
        assert!(!dir.path().join("serials.toml").exists());
    }
}
