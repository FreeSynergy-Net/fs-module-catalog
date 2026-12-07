//! Pattern: Template method – the ONE way a signed catalog is read; delivery, format, trust and memory are the objects in it.

use fs_kernel_catalogs::{
    CatalogError, Claims, Entry, Exchange, Fetched, Floor, Seen, Skipped, Source, SourceTrust,
    TrustRefusal, Vouched, freshness,
};
use fs_kernel_registry::Registry;
use fs_kernel_signing::Digest;

use crate::atomic::StoreError;
use crate::delivery::{Delivered, Delivery};
use crate::memory::{MemoryError, SerialMemory};

/// The largest catalog file read when nothing else is set.
pub const DEFAULT_MAX_BYTES: usize = 8 * 1024 * 1024;

/// A catalog that was believed and read.
pub struct Accepted {
    /// Its entries.
    pub entries: Vec<Box<dyn Entry>>,
    /// What the file held and the format left out, with the reason.
    pub skipped: Vec<Skipped>,
    /// Who vouched, one per demanded trust object, in the order of the demand. Never empty.
    pub vouched: Vec<Vouched>,
    /// A note: the memory held this serial for the source without a hash. Such a record is no floor, so the source
    /// counted as first contact (or only its records with a hash counted). The record is replaced by this read.
    pub unhashed: Option<u64>,
}

/// Why a catalog was not read. Nothing was remembered.
#[derive(Debug)]
pub enum ReadRefusal {
    /// The source is switched off.
    Disabled,
    /// No trust object is demanded (`None`), or the demanded one is not registered.
    NoTrust(Option<String>),
    /// No `Exchange` object under this key.
    NoFormat(String),
    /// The source could not be fetched; first error line.
    Delivery(String),
    /// The catalog file is over the size limit.
    TooLarge,
    /// The format refused the file (not the format, or not the vouched bytes).
    Catalog(CatalogError),
    /// The memory of serials could not be read or written.
    Memory(StoreError),
    /// The file is not believed.
    Trust(TrustRefusal),
}

/// Reads signed catalogs.
pub struct CatalogReader {
    trusts: Registry<dyn SourceTrust>,
    formats: Registry<dyn Exchange>,
    delivery: Box<dyn Delivery>,
    memory: Box<dyn SerialMemory>,
    demand: Vec<String>,
    max_bytes: usize,
}

impl CatalogReader {
    /// A reader that demands nothing yet and therefore refuses everything until [`Self::demanding`].
    #[must_use]
    pub fn new(
        trusts: Registry<dyn SourceTrust>,
        formats: Registry<dyn Exchange>,
        delivery: Box<dyn Delivery>,
        memory: Box<dyn SerialMemory>,
    ) -> Self {
        Self {
            trusts,
            formats,
            delivery,
            memory,
            demand: Vec::new(),
            max_bytes: DEFAULT_MAX_BYTES,
        }
    }

    /// The trust objects that must ALL vouch, by key.
    #[must_use]
    pub fn demanding(mut self, keys: &[&str]) -> Self {
        self.demand = keys.iter().map(|k| (*k).to_owned()).collect();
        self
    }

    /// With another size limit.
    #[must_use]
    pub fn with_max_bytes(mut self, max_bytes: usize) -> Self {
        self.max_bytes = max_bytes;
        self
    }

    /// Reads the catalog of `source` in the format `format`; `now` in Unix seconds.
    ///
    /// # Errors
    /// [`ReadRefusal`]; the remembered serial is untouched then.
    pub fn read(&self, source: &Source, format: &str, now: u64) -> Result<Accepted, ReadRefusal> {
        if !source.enabled {
            return Err(ReadRefusal::Disabled);
        }
        let trusts = self.demanded()?;
        let format = self
            .formats
            .get(format)
            .ok_or_else(|| ReadRefusal::NoFormat(format.to_owned()))?;
        // Nothing handed over is a refusal, never an empty catalog.
        let mut outcome = Err(ReadRefusal::Delivery("nothing was delivered".to_owned()));
        self.delivery
            .deliver(source, format.key(), self.max_bytes, &mut |delivered| {
                outcome = self.accept(source, format, &trusts, &delivered, now);
            })
            .map_err(ReadRefusal::Delivery)?;
        outcome
    }

    /// The flow from the delivered bytes to the remembered serial.
    fn accept(
        &self,
        source: &Source,
        format: &dyn Exchange,
        trusts: &[&dyn SourceTrust],
        delivered: &Delivered<'_>,
        now: u64,
    ) -> Result<Accepted, ReadRefusal> {
        if delivered.file.len() > self.max_bytes {
            return Err(ReadRefusal::TooLarge);
        }
        let claims = format
            .claims(&delivered.file)
            .map_err(ReadRefusal::Catalog)?;
        let remembered = self
            .memory
            .remembered(&source.url)
            .map_err(ReadRefusal::Memory)?;
        let digest = Digest::of(&delivered.file);
        let vouched = ask(
            trusts,
            source,
            delivered,
            claims,
            &digest,
            remembered.seen.as_ref(),
            now,
        )?;
        let floor = remembered.seen.as_ref().map(Floor::from);
        freshness(claims, &digest, floor, now).map_err(ReadRefusal::Trust)?;
        // `demanded` is never empty, and every proof in `vouched` is for these bytes.
        let proof = vouched.first().ok_or(ReadRefusal::NoTrust(None))?;
        let reading = format
            .read(&delivered.file, proof)
            .map_err(ReadRefusal::Catalog)?;
        let seen = Seen {
            serial: claims.serial,
            digest,
        };
        self.memory
            .remember(&source.url, &seen)
            .map_err(|e| match e {
                MemoryError::Refused(refusal) => ReadRefusal::Trust(refusal),
                MemoryError::Store(e) => ReadRefusal::Memory(e),
            })?;
        Ok(Accepted {
            entries: reading.entries,
            skipped: reading.skipped,
            vouched,
            unhashed: remembered.unhashed,
        })
    }

    /// The demanded objects; all of them or a refusal, before anything is fetched.
    fn demanded(&self) -> Result<Vec<&dyn SourceTrust>, ReadRefusal> {
        if self.demand.is_empty() {
            return Err(ReadRefusal::NoTrust(None));
        }
        self.demand
            .iter()
            .map(|key| {
                self.trusts
                    .get(key)
                    .ok_or_else(|| ReadRefusal::NoTrust(Some(key.clone())))
            })
            .collect()
    }
}

/// Every object vouches, and for exactly these bytes and this serial.
fn ask(
    trusts: &[&dyn SourceTrust],
    source: &Source,
    delivered: &Delivered<'_>,
    claims: Claims,
    digest: &Digest,
    seen: Option<&Seen>,
    now: u64,
) -> Result<Vec<Vouched>, ReadRefusal> {
    trusts
        .iter()
        .map(|trust| {
            let mut fetched = Fetched::new(source, delivered.name, &delivered.file, claims, now)
                .with_proofs(delivered.proofs);
            if let Some(seen) = seen {
                fetched = fetched.with_seen(seen);
            }
            let vouched = trust.check(&fetched).map_err(ReadRefusal::Trust)?;
            let fits = vouched.by_key() == trust.key()
                && vouched.seen().serial == claims.serial
                && &vouched.seen().digest == digest;
            if fits {
                Ok(vouched)
            } else {
                Err(ReadRefusal::Trust(TrustRefusal::Failed(format!(
                    "{}: vouched for something else than the file",
                    trust.key()
                ))))
            }
        })
        .collect()
}
