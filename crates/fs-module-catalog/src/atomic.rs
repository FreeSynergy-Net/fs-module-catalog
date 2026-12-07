//! Pattern: Unit of Work – a file of the module is replaced whole or not at all.

use std::io::Write;
use std::path::Path;

use crate::source::SourceError;

/// Why loading or saving failed.
#[derive(Debug)]
pub enum StoreError {
    /// The file could not be read or written.
    Io(std::io::Error),
    /// The file is not valid TOML of the expected shape.
    Format(String),
    /// An entry of the source list is not accepted; the list is not loaded at all until the file is mended.
    Entry {
        /// The id of the entry.
        id: String,
        /// Why.
        why: SourceError,
    },
}

/// Writes a temporary file, flushes it to the disk and renames it over `path`.
pub(crate) fn write(path: &Path, text: &str) -> Result<(), StoreError> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(StoreError::Io)?;
    }
    let tmp = path.with_extension(format!("toml.new.{}", std::process::id()));
    let written = (|| {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written.map_err(StoreError::Io)
}
