//! Pattern: Adapter – the memory of this module in front of the one freshness rule (`fs-signing-openpgp`).

use fs_kernel_catalogs::{Claims, TrustRefusal};
use fs_kernel_signing::Digest;
use fs_signing_openpgp::Floor;

use crate::memory::Remembered;

/// Serial against the memory, then expiry against `now` (Unix seconds). The read flow applies it as a floor, so a
/// trust object that forgets it cannot let an old file through.
///
/// # Errors
/// [`TrustRefusal::Rollback`], [`TrustRefusal::Forked`] or [`TrustRefusal::Expired`].
pub fn freshness(
    claims: Claims,
    digest: &Digest,
    remembered: Option<&Remembered>,
    now: u64,
) -> Result<(), TrustRefusal> {
    let floor = remembered.map(|r| Floor {
        serial: r.serial,
        digest: r.digest.as_ref(),
    });
    fs_signing_openpgp::freshness(claims, digest, floor, now)
}
