//! Pattern: Repository (file-backed implementation of `SourceRepository`).

use std::path::{Path, PathBuf};

use fs_kernel_catalogs::{Source, SourceId};
use serde::{Deserialize, Serialize};

use crate::address::AddressPolicy;
use crate::atomic::{self, StoreError};
use crate::list::SourceList;
use crate::source::{SourceError, SourceRepository, default_sources};

/// The source list kept in a small TOML file.
#[derive(Debug)]
pub struct FileSources {
    path: PathBuf,
    sources: SourceList,
}

/// What the file holds: the ids switched off, and the user's own sources.
/// The reference source is never stored as an entry, only its switch.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Document {
    #[serde(default)]
    disabled: Vec<String>,
    #[serde(default)]
    source: Vec<Entry>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Entry {
    id: String,
    url: String,
}

impl FileSources {
    /// Loads the list with `https` addresses only; a missing file gives just the reference source.
    ///
    /// # Errors
    /// As [`Self::load_with`].
    pub fn load(path: &Path) -> Result<Self, StoreError> {
        Self::load_with(path, AddressPolicy::default())
    }

    /// Loads the list under the address setting `policy`.
    ///
    /// # Errors
    /// `StoreError` when the file exists but cannot be read or parsed, and `StoreError::Entry` for an entry whose address is not
    /// allowed or that repeats an id or an address; nothing is left out silently.
    pub fn load_with(path: &Path, policy: AddressPolicy) -> Result<Self, StoreError> {
        let doc: Document = match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).map_err(|e| StoreError::Format(e.to_string()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Document::default(),
            Err(e) => return Err(StoreError::Io(e)),
        };
        let off = |id: &str| doc.disabled.iter().any(|d| d == id);
        let mut list = Self {
            path: path.to_owned(),
            sources: SourceList::new(policy),
        };
        // A default source has the data's state until the file says it was switched off.
        for shipped in default_sources() {
            let on = shipped.enabled && !off(&shipped.id.0);
            list.sources
                .set_enabled(&shipped.id, on)
                .map_err(|why| StoreError::Entry {
                    id: shipped.id.0.clone(),
                    why,
                })?;
        }
        for e in &doc.source {
            list.add(&e.url, SourceId(e.id.clone()))
                .and_then(|()| list.set_enabled(&SourceId(e.id.clone()), !off(&e.id)))
                .map_err(|why| StoreError::Entry {
                    id: e.id.clone(),
                    why,
                })?;
        }
        Ok(list)
    }

    /// Writes the list to the file.
    ///
    /// # Errors
    /// `StoreError::Io` when writing fails.
    pub fn save(&self) -> Result<(), StoreError> {
        let all = self.sources.list();
        let shipped = default_sources();
        let doc = Document {
            disabled: all
                .iter()
                .filter(|s| !s.enabled)
                .map(|s| s.id.0.clone())
                .collect(),
            source: all
                .iter()
                .filter(|s| !shipped.iter().any(|d| d.id == s.id))
                .map(|s| Entry {
                    id: s.id.0.clone(),
                    url: s.url.clone(),
                })
                .collect(),
        };
        let text = toml::to_string(&doc).map_err(|e| StoreError::Format(e.to_string()))?;
        atomic::write(&self.path, &text)
    }
}

impl SourceRepository for FileSources {
    fn list(&self) -> Vec<Source> {
        self.sources.list()
    }
    fn add(&mut self, url: &str, id: SourceId) -> Result<(), SourceError> {
        self.sources.add(url, id)
    }
    fn set_enabled(&mut self, id: &SourceId, enabled: bool) -> Result<(), SourceError> {
        self.sources.set_enabled(id, enabled)
    }
    fn remove(&mut self, id: &SourceId) -> Result<(), SourceError> {
        self.sources.remove(id)
    }
}
