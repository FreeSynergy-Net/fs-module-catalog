//! Pattern: Repository (in memory) – the rules of the source list, written once; every storage of it loads into this
//! object and keeps what it holds afterwards (`FileSources`, the records of the service).

use fs_kernel_catalogs::{Source, SourceId};

use crate::address::{AddressPolicy, identity_of};
use crate::source::{SourceError, SourceRepository, default_sources};

/// The sources with their rules: reference first and never removed, one id and one address each.
#[derive(Debug, Clone)]
pub struct SourceList {
    sources: Vec<Source>,
    policy: AddressPolicy,
}

impl SourceList {
    /// The default sources (data, reference first), with the address setting `policy`.
    #[must_use]
    pub fn new(policy: AddressPolicy) -> Self {
        Self {
            sources: default_sources(),
            policy,
        }
    }

    fn position(&self, id: &SourceId) -> Result<usize, SourceError> {
        self.sources
            .iter()
            .position(|s| &s.id == id)
            .ok_or(SourceError::NotFound)
    }
}

impl SourceRepository for SourceList {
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
