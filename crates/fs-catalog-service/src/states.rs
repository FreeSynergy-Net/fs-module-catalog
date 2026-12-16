//! The read state of the sources of the shelf.
//!
//! Pattern: Facade over the records, the accepted catalogs and [`crate::source_state`].

use fs_interfaces::module::{Notice, Refusal};
use fs_kernel_catalogs::Source;
use fs_module_catalog::{AddressKey, SourceRepository};

use crate::core::Shelf;
use crate::source_state::{SourceState, resolve};

impl Shelf {
    /// The state of one source now.
    pub(crate) async fn state_of(&self, source: &Source) -> Result<Box<dyn SourceState>, Refusal> {
        let written = self.records.written(&AddressKey::of(&source.url)).await?;
        let accepted = self.accepted.read().await;
        let now = self.reading.now();
        let held = accepted
            .get(&source.id)
            .filter(|h| h.vouches_for(source, now).is_some())
            .map(|h| h.entries().len());
        Ok(resolve(written.as_ref(), held))
    }

    /// Why a page over the enabled sources is empty; `None` while no source is enabled.
    pub(crate) async fn empty_notice(&self) -> Result<Option<Notice>, Refusal> {
        let mut speaks: Option<Box<dyn SourceState>> = None;
        for source in self.records.list().await?.list() {
            if !source.enabled {
                continue;
            }
            let state = self.state_of(&source).await?;
            if speaks
                .as_ref()
                .is_none_or(|s| s.urgency() < state.urgency())
            {
                speaks = Some(state);
            }
        }
        Ok(speaks.map(|s| s.notice()))
    }
}
