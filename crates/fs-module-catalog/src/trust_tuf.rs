//! Pattern: Strategy (today a Null object that refuses) – the `SourceTrust` object `tuf`. It never vouches yet: TUF needs
//! a set of named metadata files, and `Fetched::proof` of the contract is one blob (card INST-S3). The check itself will
//! be `fs-lib-tuf`, once the contract can hand it those files. Until then: no root, `NoRoot`; a root, `Failed`.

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
                "tuf: the metadata files cannot be handed in yet (INST-S3); refused".to_owned(),
            ),
        })
    }
}
