//! Pattern: Specification – "is this file not older than what we accepted, and still valid?", as `SourceTrust::check` words it.

use fs_kernel_catalogs::{Claims, TrustRefusal};
use fs_kernel_signing::Digest;

use crate::memory::Remembered;

/// Serial against the memory, then expiry against `now` (Unix seconds). Trust objects use it as their claims check;
/// the read flow applies it again as a floor, so an object that forgets it cannot let an old file through.
///
/// # Errors
/// [`TrustRefusal::Rollback`], [`TrustRefusal::Forked`] or [`TrustRefusal::Expired`].
pub fn freshness(
    claims: Claims,
    digest: &Digest,
    remembered: Option<&Remembered>,
    now: u64,
) -> Result<(), TrustRefusal> {
    if let Some(old) = remembered {
        if claims.serial < old.serial {
            return Err(TrustRefusal::Rollback {
                seen: old.serial,
                got: claims.serial,
            });
        }
        if claims.serial == old.serial && old.digest.as_ref().is_some_and(|d| d != digest) {
            return Err(TrustRefusal::Forked {
                serial: claims.serial,
            });
        }
    }
    if claims.expires.is_some_and(|end| end <= now) {
        return Err(TrustRefusal::Expired);
    }
    Ok(())
}
