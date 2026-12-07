//! Pattern: Adapter – the SHA-256 of bytes (measured by `fs-signing-openpgp`) with the refusal of the read flow.

use fs_kernel_catalogs::TrustRefusal;
use fs_kernel_signing::Digest;

pub(crate) fn measure(bytes: &[u8]) -> Result<Digest, TrustRefusal> {
    fs_signing_openpgp::digest_of(bytes).map_err(|e| TrustRefusal::Failed(e.0))
}
