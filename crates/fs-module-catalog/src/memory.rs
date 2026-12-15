//! Pattern: Repository – the last catalog accepted per source address, so an older or a forked one is refused.
//! All spellings of one address share one memory, also the entries written before there was such a rule.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use fs_kernel_catalogs::{Claims, Memory, Seen, TrustRefusal, freshness};
use fs_kernel_signing::Digest;
use serde::{Deserialize, Serialize};

use crate::address::identity_of;
use crate::atomic::{self, StoreError};

/// What the memory holds for a source.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Remembered {
    /// The last accepted file, serial and SHA-256: the floor. `None`: first contact.
    pub seen: Option<Seen>,
    /// A note, never a floor: the highest serial kept without a hash (the old `serials.toml` kept none). Without the
    /// hash "same serial, other bytes" cannot be seen; such a record is not served and not rescued.
    pub unhashed: Option<u64>,
}

/// Why a file could not be remembered.
#[derive(Debug)]
pub enum MemoryError {
    /// The memory holds a newer or another file by now (a read next to this one).
    Refused(TrustRefusal),
    /// The memory could not be read or written.
    Store(StoreError),
}

/// What the contract's rules are asked with: the last accepted file, or "first contact" when nothing was accepted yet.
/// A store that cannot be read never gets here: it is a `StoreError` before.
pub(crate) fn memory_of(seen: Option<&Seen>) -> Memory<'_> {
    seen.map_or(Memory::FirstContact, Memory::from)
}

/// Pattern: Repository – the accepted serial and digest per source address.
pub trait SerialMemory: Send + Sync {
    /// What was accepted last from `url`; no [`Remembered::seen`] on first contact.
    ///
    /// # Errors
    /// [`StoreError`] when the memory is there but unreadable; never answered as "first contact".
    fn remembered(&self, url: &str) -> Result<Remembered, StoreError>;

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

/// What is known under any spelling of `identity`: the highest serial with a hash. Two different files under that
/// serial are an error, not a choice. A serial without a hash is only noted.
fn recall(all: &BTreeMap<String, Stored>, identity: &str) -> Result<Remembered, StoreError> {
    let mut found = Remembered::default();
    for (_, stored) in all.iter().filter(|(key, _)| identity_of(key) == identity) {
        let (serial, digest) = match stored {
            Stored::SerialOnly(serial) => {
                found.unhashed = found.unhashed.max(Some(*serial));
                continue;
            }
            Stored::Full { serial, digest } => (*serial, digest),
        };
        let digest = Digest::parse(digest).map_err(|e| StoreError::Format(e.0))?;
        match &found.seen {
            Some(old) if old.serial > serial => {}
            Some(old) if old.serial == serial && old.digest != digest => {
                return Err(StoreError::Format(format!(
                    "{identity}: two different files are remembered for serial {serial}"
                )));
            }
            _ => found.seen = Some(Seen { serial, digest }),
        }
    }
    Ok(found)
}

impl SerialMemory for FileSerials {
    fn remembered(&self, url: &str) -> Result<Remembered, StoreError> {
        recall(&self.load()?, &identity_of(url))
    }

    fn remember(&self, url: &str, seen: &Seen) -> Result<(), MemoryError> {
        let _held = self.lock().map_err(MemoryError::Store)?;
        let mut all = self.load().map_err(MemoryError::Store)?;
        let identity = identity_of(url);
        let old = recall(&all, &identity).map_err(MemoryError::Store)?;
        // The rule of the contract for serial and fork; the memory knows no expiry, so no time is asked.
        let claims = Claims {
            serial: seen.serial,
            // The expiry was judged when the file was read; 0.7.0 refuses "no expiry", so the memory says "never".
            expires: Some(u64::MAX),
        };
        let floor = memory_of(old.seen.as_ref());
        freshness(claims, &seen.digest, floor, 0).map_err(MemoryError::Refused)?;
        all.retain(|key, _| identity_of(key) != identity);
        all.insert(
            identity,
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
