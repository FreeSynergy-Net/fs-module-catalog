//! Pattern: Strategy – the `Verifier` object `openpgp-detached`: hash first, then the signature, both over the same bytes.

use std::fmt::Write;
use std::fs;
use std::io::Read;
use std::path::Path;

use fs_kernel_registry::Keyed;
use fs_kernel_signing::{Digest, SignatureKind, Verified, Verifier, VerifyError, VerifyRequest};
use sha2::{Digest as _, Sha256};

use crate::{SignatureOutcome, TrustedKeys};

/// The largest release file checked when nothing else is set (the download limit of today's installer).
pub const MAX_ARTIFACT_BYTES: u64 = 512 * 1024 * 1024;

/// Checks a file against its detached `OpenPGP` signature.
#[derive(Debug)]
pub struct OpenPgpDetached {
    keys: TrustedKeys,
    max_bytes: u64,
}

impl OpenPgpDetached {
    /// A verifier that trusts `keys`.
    #[must_use]
    pub fn new(keys: TrustedKeys) -> Self {
        Self {
            keys,
            max_bytes: MAX_ARTIFACT_BYTES,
        }
    }

    /// With another size limit.
    #[must_use]
    pub fn with_max_bytes(mut self, max_bytes: u64) -> Self {
        self.max_bytes = max_bytes;
        self
    }

    /// The whole of a regular file (never through a link), refused when over the limit.
    fn load(&self, path: &Path) -> Result<Vec<u8>, VerifyError> {
        let failed =
            |why: &dyn std::fmt::Display| VerifyError::Failed(format!("{}: {why}", path.display()));
        if !fs::symlink_metadata(path)
            .map_err(|e| failed(&e))?
            .is_file()
        {
            return Err(failed(&"not a regular file"));
        }
        let mut bytes = Vec::new();
        fs::File::open(path)
            .map_err(|e| failed(&e))?
            .take(self.max_bytes.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|e| failed(&e))?;
        if u64::try_from(bytes.len()).map_or(true, |n| n > self.max_bytes) {
            return Err(failed(&"larger than allowed"));
        }
        Ok(bytes)
    }
}

impl Keyed for OpenPgpDetached {
    fn key(&self) -> &'static str {
        SignatureKind::OPENPGP_DETACHED
    }
}

impl Verifier for OpenPgpDetached {
    fn verify(&self, request: &VerifyRequest<'_>) -> Result<Verified, VerifyError> {
        let bytes = self.load(request.artifact)?;
        let digest = sha256(&bytes)?;
        if &digest != request.digest {
            return Err(VerifyError::DigestMismatch);
        }
        let fingerprint = self
            .keys
            .signer_of(&bytes, request.signature)
            .map_err(|outcome| match outcome {
                SignatureOutcome::Missing => VerifyError::Missing,
                SignatureOutcome::Invalid => VerifyError::Invalid,
                SignatureOutcome::UnknownKey => VerifyError::UnknownKey(String::new()),
                SignatureOutcome::Valid { fingerprint } => VerifyError::UnknownKey(fingerprint),
            })?;
        Verified::by(self, digest, fingerprint)
            .ok_or_else(|| VerifyError::Failed("no proof for this kind".to_owned()))
    }
}

fn sha256(bytes: &[u8]) -> Result<Digest, VerifyError> {
    let hex = Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        });
    Digest::parse(&hex).map_err(|e| VerifyError::Failed(e.0))
}
