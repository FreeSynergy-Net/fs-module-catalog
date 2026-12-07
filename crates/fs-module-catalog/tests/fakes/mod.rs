//! The fakes of the read flow tests: entry, format, trust object, proof files and delivery.

use std::any::Any;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use fs_kernel_catalogs::{
    CatalogError, Claims, Entry, EntryId, Exchange, Fetched, FileName, ProofFault, Proofs, Reading,
    Skipped, Source, SourceTrust, TrustRefusal, Vouched,
};
use fs_kernel_registry::Keyed;
use fs_kernel_signing::Digest;
use fs_module_catalog::{Delivered, Delivery};

pub struct One;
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
pub struct Fake(pub Arc<AtomicUsize>);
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
pub struct Trust(pub &'static str, pub String);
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
pub struct Files(pub BTreeMap<String, Vec<u8>>);
impl Proofs for Files {
    fn proof(&self, name: &FileName, limit: usize) -> Result<Option<Vec<u8>>, ProofFault> {
        match self.0.get(name.as_str()) {
            Some(bytes) if bytes.len() > limit => Err(ProofFault::TooLarge),
            bytes => Ok(bytes.cloned()),
        }
    }
}

pub struct Fixed(pub Vec<u8>, pub Files);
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
