//! The trust object `tuf`, and `openpgp-catalog` inside the read flow, with generated test keys. The `OpenPGP` objects
//! themselves are tested in `fs-signing-openpgp`.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use fs_kernel_catalogs::{
    CatalogError, Claims, Entry, Exchange, Fetched, FileName, Memory, ProofFault, Proofs, Reading,
    Source, SourceTrust, TrustRefusal, Vouched,
};
use fs_kernel_registry::{Keyed, Registry};
use fs_module_catalog::{
    CatalogReader, Delivered, Delivery, FileSerials, OPENPGP_CATALOG, ReadRefusal, TrustedKeys,
    Tuf, reference_source, standard_trust,
};
use fs_signing_openpgp::testkeys::{self as keys, SignedSecretKey};

// A catalog of serial 5. The signature is made now and judged at the time of the read, so the tests read today.
const FIVE: &[u8] = b"5|100|a";

fn trusted(key: &SignedSecretKey) -> TrustedKeys {
    TrustedKeys::only(&[&keys::public(key)]).unwrap()
}

fn today() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn claims() -> Claims {
    Claims {
        serial: 5,
        expires: Some(today() + 3600),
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

fn ask(trust: &dyn SourceTrust, proof: Option<&[u8]>) -> Result<Vouched, TrustRefusal> {
    let source = reference_source();
    let (name, files) = (catalog(), beside(proof));
    trust.check(
        &Fetched::new(
            &source,
            &name,
            FIVE,
            claims(),
            today(),
            Memory::FirstContact,
        )
        .with_proofs(&files),
    )
}

#[test]
fn tuf_never_vouches_without_a_root_and_not_yet_with_one() {
    for root in [None, Some(Vec::new())] {
        assert_eq!(
            ask(&Tuf::new(root), Some(b"x")).unwrap_err(),
            TrustRefusal::NoRoot
        );
    }
    let rooted = Tuf::new(Some(b"{}".to_vec()));
    for proof in [None, Some(&b"x"[..])] {
        let r = ask(&rooted, proof);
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
        Box::new(Fixed(keys::sign(key, FIVE, &["catalog"]))),
        Box::new(FileSerials::new(&dir.join("serials.toml"))),
    )
    .demanding(&trust.demand)
    .read(&reference_source(), "fake", today())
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
