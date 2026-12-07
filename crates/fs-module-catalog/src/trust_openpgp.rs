//! Pattern: Strategy – the `SourceTrust` object `openpgp-catalog`: a detached `OpenPGP` signature over the catalog file.

use fs_kernel_catalogs::{Fetched, SourceTrust, TrustRefusal, Vouched};
use fs_kernel_registry::Keyed;
use fs_signing_openpgp::{SignatureOutcome, TrustedKeys};

use crate::fresh::freshness;
use crate::measure::measure;
use crate::memory::Remembered;

/// The key of [`OpenPgpCatalog`]; its proof is `catalog.xml.asc`.
pub const OPENPGP_CATALOG: &str = "openpgp-catalog";

/// Vouches for a catalog file that a trusted key signed and that is neither old, forked nor expired.
#[derive(Debug)]
pub struct OpenPgpCatalog {
    keys: TrustedKeys,
}

impl OpenPgpCatalog {
    /// An object that trusts `keys`.
    #[must_use]
    pub fn new(keys: TrustedKeys) -> Self {
        Self { keys }
    }
}

impl Keyed for OpenPgpCatalog {
    fn key(&self) -> &'static str {
        OPENPGP_CATALOG
    }
}

impl SourceTrust for OpenPgpCatalog {
    fn check(&self, fetched: &Fetched<'_>) -> Result<Vouched, TrustRefusal> {
        if self.keys.is_empty() {
            return Err(TrustRefusal::NoRoot);
        }
        // The fingerprint is not carried by `Vouched`; that a trusted key signed is what counts.
        self.keys
            .signer_of(fetched.file, fetched.proof)
            .map_err(|outcome| match outcome {
                SignatureOutcome::Missing => TrustRefusal::Unsigned,
                SignatureOutcome::Invalid => TrustRefusal::Invalid,
                SignatureOutcome::UnknownKey => TrustRefusal::UnknownKey(String::new()),
                SignatureOutcome::Valid { fingerprint } => TrustRefusal::UnknownKey(fingerprint),
            })?;
        let digest = measure(fetched.file)?;
        let seen = fetched.seen.map(|s| Remembered {
            serial: s.serial,
            digest: Some(s.digest.clone()),
        });
        freshness(fetched.claims, &digest, seen.as_ref(), fetched.now)?;
        Ok(Vouched::by(self, fetched.claims.serial, digest))
    }
}
