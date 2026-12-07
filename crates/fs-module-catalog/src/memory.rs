//! Pattern: Repository – the last catalog accepted per source address, so an older or a forked one is refused.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use fs_kernel_catalogs::{Seen, TrustRefusal};
use fs_kernel_signing::Digest;
use serde::{Deserialize, Serialize};

use crate::atomic::{self, StoreError};

/// What is known about the last accepted file of a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remembered {
    /// Its serial.
    pub serial: u64,
    /// Its SHA-256; `None` for a serial taken over from the old `serials.toml`, which kept no hash.
    pub digest: Option<Digest>,
}

/// Why a file could not be remembered.
#[derive(Debug)]
pub enum MemoryError {
    /// The memory holds a newer or another file by now (a read next to this one).
    Refused(TrustRefusal),
    /// The memory could not be read or written.
    Store(StoreError),
}

/// Pattern: Repository – the accepted serial and digest per source address.
pub trait SerialMemory: Send + Sync {
    /// What was accepted last from `url`; `None` on first contact.
    ///
    /// # Errors
    /// [`StoreError`] when the memory is there but unreadable; never answered as "first contact".
    fn remembered(&self, url: &str) -> Result<Option<Remembered>, StoreError>;

    /// Notes an accepted file. The memory only moves forward.
    ///
    /// # Errors
    /// [`MemoryError`]; nothing changed then.
    fn remember(&self, url: &str, seen: &Seen) -> Result<(), MemoryError>;
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
enum Stored {
    SerialOnly(u64),
    Full { serial: u64, digest: String },
}

/// The memory in `serials.toml`.
#[derive(Debug, Clone)]
pub struct FileSerials {
    path: PathBuf,
}

impl FileSerials {
    /// The memory kept at `path`; a missing file is an empty memory.
    #[must_use]
    pub fn new(path: &Path) -> Self {
        Self {
            path: path.to_owned(),
        }
    }

    fn load(&self) -> Result<BTreeMap<String, Stored>, StoreError> {
        match fs::read_to_string(&self.path) {
            Ok(text) => toml::from_str(&text).map_err(|e| StoreError::Format(e.to_string())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(e) => Err(StoreError::Io(e)),
        }
    }

    /// The lock for "read, compare, write"; let go when the file is dropped.
    fn lock(&self) -> Result<fs::File, StoreError> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir).map_err(StoreError::Io)?;
        }
        let file = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.path.with_extension("lock"))
            .map_err(StoreError::Io)?;
        file.lock().map_err(StoreError::Io)?;
        Ok(file)
    }
}

fn open(stored: &Stored) -> Result<Remembered, StoreError> {
    match stored {
        Stored::SerialOnly(serial) => Ok(Remembered {
            serial: *serial,
            digest: None,
        }),
        Stored::Full { serial, digest } => Ok(Remembered {
            serial: *serial,
            digest: Some(Digest::parse(digest).map_err(|e| StoreError::Format(e.0))?),
        }),
    }
}

impl SerialMemory for FileSerials {
    fn remembered(&self, url: &str) -> Result<Option<Remembered>, StoreError> {
        self.load()?.get(url).map(open).transpose()
    }

    fn remember(&self, url: &str, seen: &Seen) -> Result<(), MemoryError> {
        let _held = self.lock().map_err(MemoryError::Store)?;
        let mut all = self.load().map_err(MemoryError::Store)?;
        if let Some(old) = all
            .get(url)
            .map(open)
            .transpose()
            .map_err(MemoryError::Store)?
        {
            if seen.serial < old.serial {
                return Err(MemoryError::Refused(TrustRefusal::Rollback {
                    seen: old.serial,
                    got: seen.serial,
                }));
            }
            if seen.serial == old.serial && old.digest.is_some_and(|d| d != seen.digest) {
                return Err(MemoryError::Refused(TrustRefusal::Forked {
                    serial: seen.serial,
                }));
            }
        }
        all.insert(
            url.to_owned(),
            Stored::Full {
                serial: seen.serial,
                digest: seen.digest.as_str().to_owned(),
            },
        );
        let text = toml::to_string(&all)
            .map_err(|e| MemoryError::Store(StoreError::Format(e.to_string())))?;
        atomic::write(&self.path, &text).map_err(MemoryError::Store)
    }
}
