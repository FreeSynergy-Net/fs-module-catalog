//! Pattern: Strategy – one way of getting the files of a source (Git today; a peer or a server later).

use fs_kernel_catalogs::{FileName, Proofs, Source};

/// What came from a source; nothing of it is believed yet. It lives only as long as the hand-over of [`Delivery`].
#[derive(Debug)]
pub struct Delivered<'a> {
    /// The name of the catalog file in its source.
    pub name: &'a FileName,
    /// The catalog file.
    pub file: Vec<u8>,
    /// What the source has beside it, asked for by name. One object for this fetch of this source.
    pub proofs: &'a dyn Proofs,
}

/// Pattern: Strategy – fetches the catalog file of a source and answers for its proof files.
pub trait Delivery: Send + Sync {
    /// Fetches the catalog file of the format `format` (the key of its `Exchange`) of `source`, reading at most
    /// `max_bytes + 1` of it, and hands it to `take`. The state of the source does not change while `take` runs, so a
    /// proof chain is read from ONE state.
    ///
    /// # Errors
    /// Text: the source could not be fetched or the catalog file is not there. `take` was not called then.
    fn deliver(
        &self,
        source: &Source,
        format: &str,
        max_bytes: usize,
        take: &mut dyn FnMut(Delivered<'_>),
    ) -> Result<(), String>;
}
