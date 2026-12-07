//! Pattern: Specification – may a screenshot of a catalog entry be shown? A pure check on what the file says; nothing
//! is fetched here. The one who fetches the picture compares it with the hash.

use fs_kernel_catalogs::software::Screenshot;
use fs_kernel_signing::Digest;

/// Why a screenshot is not shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Withheld {
    /// The address does not start with `https://`.
    NotHttps,
    /// The file names no (usable) SHA-256 of the picture.
    NoHash,
    /// The file names no licence of the picture.
    NoLicence,
}

/// The hash the fetched picture must have, or the first reason to withhold it.
///
/// # Errors
/// [`Withheld`] when one of the three conditions fails.
pub fn showable(shot: &Screenshot) -> Result<&Digest, Withheld> {
    if !shot.url.starts_with("https://") {
        return Err(Withheld::NotHttps);
    }
    let digest = shot.digest.as_ref().ok_or(Withheld::NoHash)?;
    if shot.licence.as_deref().is_none_or(|l| l.trim().is_empty()) {
        return Err(Withheld::NoLicence);
    }
    Ok(digest)
}
