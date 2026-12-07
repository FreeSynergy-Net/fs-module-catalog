//! Pattern: Strategy (today a Null object that refuses) – the `SourceTrust` object `tuf`. It never vouches yet: TUF needs
//! a chain of metadata files; the contract can hand them over now (`Fetched::proofs`), the check itself (`fs-lib-tuf`,
//! with its kept state) is not built yet (card INST-PROOFS). Until then: no root, `NoRoot`; a root, `Failed`.

use fs_kernel_catalogs::{Fetched, SourceTrust, TrustRefusal, Vouched};
use fs_kernel_registry::Keyed;

/// The key of [`Tuf`].
pub const TUF: &str = "tuf";

/// The TUF object. A source that demands it is not read.
#[derive(Debug, Default)]
pub struct Tuf {
    root: Option<Vec<u8>>,
}

impl Tuf {
    /// With the trusted `root.json`, if there is one; empty bytes are no root.
    #[must_use]
    pub fn new(root: Option<Vec<u8>>) -> Self {
        Self {
            root: root.filter(|r| !r.is_empty()),
        }
    }
}

impl Keyed for Tuf {
    fn key(&self) -> &'static str {
        TUF
    }
}

impl SourceTrust for Tuf {
    fn check(&self, _: &Fetched<'_>) -> Result<Vouched, TrustRefusal> {
        Err(match self.root {
            None => TrustRefusal::NoRoot,
            Some(_) => TrustRefusal::Failed(
                "tuf: this check is not built yet (INST-PROOFS); refused".to_owned(),
            ),
        })
    }
}
