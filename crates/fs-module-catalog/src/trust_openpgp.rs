//! Pattern: Strategy – the `SourceTrust` object `openpgp-catalog`: a detached `OpenPGP` signature over the catalog file.

use fs_kernel_catalogs::{Fetched, FileName, SourceTrust, TrustRefusal, Vouched};
use fs_kernel_registry::Keyed;
use fs_signing_openpgp::{MAX_SIGNATURE_BYTES, SignatureOutcome, TrustedKeys};

use crate::fresh::freshness;
use crate::measure::measure;
use crate::memory::Remembered;

/// The key of [`OpenPgpCatalog`]; its proof is the file `<name of the catalog>.asc`.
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
        let name = FileName::parse(&format!("{}.asc", fetched.name))
            .map_err(|e| TrustRefusal::Failed(format!("no name for the signature: {e:?}")))?;
        let signature = fetched
            .proofs
            .proof(&name, MAX_SIGNATURE_BYTES)
            .map_err(|fault| TrustRefusal::Failed(format!("{name}: {fault:?}")))?;
        // The fingerprint is not carried by `Vouched`; that a trusted key signed is what counts.
        self.keys
            .signer_of(fetched.file, signature.as_deref())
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
