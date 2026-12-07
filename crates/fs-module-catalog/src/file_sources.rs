//! Pattern: Repository (file-backed implementation of `SourceRepository`).

use std::path::{Path, PathBuf};

use fs_kernel_catalogs::{Source, SourceId};
use serde::{Deserialize, Serialize};

use crate::address::{AddressPolicy, identity_of};
use crate::atomic::{self, StoreError};
use crate::source::{REFERENCE_ID, SourceError, SourceRepository, reference_source};

/// The source list kept in a small TOML file.
#[derive(Debug)]
pub struct FileSources {
    path: PathBuf,
    sources: Vec<Source>,
    policy: AddressPolicy,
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
        let mut reference = reference_source();
        reference.enabled = !off(REFERENCE_ID);
        let mut list = Self {
            path: path.to_owned(),
            sources: vec![reference],
            policy,
        };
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
        let doc = Document {
            disabled: self
                .sources
                .iter()
                .filter(|s| !s.enabled)
                .map(|s| s.id.0.clone())
                .collect(),
            source: self
                .sources
                .iter()
                .filter(|s| !s.reference)
                .map(|s| Entry {
                    id: s.id.0.clone(),
                    url: s.url.clone(),
                })
                .collect(),
        };
        let text = toml::to_string(&doc).map_err(|e| StoreError::Format(e.to_string()))?;
        atomic::write(&self.path, &text)
    }

    fn position(&self, id: &SourceId) -> Result<usize, SourceError> {
        self.sources
            .iter()
            .position(|s| &s.id == id)
            .ok_or(SourceError::NotFound)
    }
}

impl SourceRepository for FileSources {
    fn list(&self) -> Vec<Source> {
        self.sources.clone()
    }
    fn add(&mut self, url: &str, id: SourceId) -> Result<(), SourceError> {
        if self.sources.iter().any(|s| s.id == id) {
            return Err(SourceError::Duplicate);
        }
        let address = self.policy.admit(url).map_err(SourceError::Address)?;
        if self
            .sources
            .iter()
            .any(|s| identity_of(&s.url) == address.identity())
        {
            return Err(SourceError::Duplicate);
        }
        self.sources.push(Source {
            id,
            url: url.to_owned(),
            enabled: true,
            reference: false,
        });
        Ok(())
    }
    fn set_enabled(&mut self, id: &SourceId, enabled: bool) -> Result<(), SourceError> {
        let i = self.position(id)?;
        self.sources[i].enabled = enabled;
        Ok(())
    }
    fn remove(&mut self, id: &SourceId) -> Result<(), SourceError> {
        let i = self.position(id)?;
        if self.sources[i].reference {
            return Err(SourceError::ReferenceSource);
        }
        self.sources.remove(i);
        Ok(())
    }
}
