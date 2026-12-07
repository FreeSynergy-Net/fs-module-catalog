//! Pattern: Factory method – the trust objects of this module and which of them a source must pass.

use fs_kernel_catalogs::SourceTrust;
use fs_kernel_registry::{Refused, Registry};
use fs_signing_openpgp::TrustedKeys;

use crate::trust_openpgp::{OPENPGP_CATALOG, OpenPgpCatalog};
use crate::trust_tuf::{TUF, Tuf};

/// What [`standard_trust`] hands to a [`CatalogReader`](crate::CatalogReader).
pub struct StandardTrust {
    /// The objects, both always registered.
    pub objects: Registry<dyn SourceTrust>,
    /// The keys that must all vouch.
    pub demand: Vec<&'static str>,
}

/// `openpgp-catalog` is always demanded; `tuf` as well as soon as a TUF root is configured (also an unusable one, which
/// then refuses). `None` means the person has no root: the proof then says `openpgp-catalog` only, and is shown so.
/// A root that is configured but cannot be read is the caller's error, never `None`.
///
/// # Errors
/// [`Refused`] when the registry does not take an object.
pub fn standard_trust(
    keys: TrustedKeys,
    tuf_root: Option<Vec<u8>>,
) -> Result<StandardTrust, Refused> {
    let mut demand = vec![OPENPGP_CATALOG];
    if tuf_root.is_some() {
        demand.push(TUF);
    }
    let mut objects: Registry<dyn SourceTrust> = Registry::new();
    objects.register(Box::new(OpenPgpCatalog::new(keys)))?;
    objects.register(Box::new(Tuf::new(tuf_root)))?;
    Ok(StandardTrust { objects, demand })
}
