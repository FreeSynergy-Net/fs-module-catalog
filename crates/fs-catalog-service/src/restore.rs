//! At the start: the kept clone of every enabled source is read again, so the entries are there after a restart.
//!
//! Pattern: Memento (the kept clone and the floor) read back through the ONE reading flow. SECURITY: nothing is taken
//! that was not taken before - the file must be exactly the one the floor names (same serial, same hash) and pass every
//! trust check again. No floor, another file, a failed check: the source stays unread until someone refreshes it.
//! Nothing is fetched and no floor is written. A store nothing was ever written to gets the reference source marked
//! `never-read`.

use fs_kernel_catalogs::Source;
use fs_kernel_interfaces::module::Refusal;
use fs_module_catalog::{AddressKey, HeldFloor, SourceRepository};

use crate::core::Shelf;
use crate::held::Held;
use crate::source_state::NeverRead;

impl Shelf {
    /// Reads back what is kept.
    ///
    /// # Errors
    /// Only a source list that cannot be read; a source that cannot be read back is just not read.
    pub(crate) async fn restore(&self) -> Result<(), Refusal> {
        let _one = self.writing.lock().await;
        let fresh = self.records.untouched().await?;
        for source in self.records.list().await?.list() {
            if fresh && source.reference {
                let key = AddressKey::of(&source.url);
                self.records
                    .note(&self.keeper, &key, &NeverRead, "")
                    .await?;
            }
            if let Some(held) = self.kept(source).await {
                let id = held.0;
                self.accepted.write().await.insert(id, held.1);
            }
        }
        Ok(())
    }

    async fn kept(&self, source: Source) -> Option<(fs_kernel_catalogs::SourceId, Held)> {
        if !source.enabled {
            return None;
        }
        let key = AddressKey::of(&source.url);
        let seen = self.records.floor(&key).await.ok()??;
        let floor = HeldFloor::new(key, Some(seen.clone()));
        let (reading, asked) = (self.reading.clone(), source.clone());
        let accepted = tokio::task::spawn_blocking(move || reading.kept(&asked, floor))
            .await
            .ok()?
            .ok()?;
        if accepted.vouched.iter().any(|v| v.seen() != &seen) {
            return None;
        }
        let id = source.id.clone();
        Some((id, Held::of(source, accepted)?))
    }
}
