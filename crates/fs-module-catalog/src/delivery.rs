//! Pattern: Strategy – one way of getting the files of a source (Git today; a peer or a server later).

use std::collections::BTreeMap;

use fs_kernel_catalogs::Source;

/// What came from a source; nothing of it is believed yet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Delivered {
    /// The catalog file.
    pub file: Vec<u8>,
    /// What came beside it, under the key of the trust object it is for. A missing proof is simply not in here.
    pub proofs: BTreeMap<String, Vec<u8>>,
}

/// Pattern: Strategy – fetches the catalog file of a source with its proofs.
pub trait Delivery: Send + Sync {
    /// Fetches the catalog file of the format `format` (the key of its `Exchange`) of `source`, reading at most `max_bytes + 1` of any file.
    ///
    /// # Errors
    /// Text: the source could not be fetched or the catalog file is not there.
    fn deliver(&self, source: &Source, format: &str, max_bytes: usize)
    -> Result<Delivered, String>;
}
