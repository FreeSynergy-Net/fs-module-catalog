//! The read state of the sources of the shelf.
//!
//! Pattern: Facade over the records, the accepted catalogs and [`crate::source_state`].

use fs_kernel_catalogs::Source;
use fs_kernel_catalogs::software::REFUSED_NOT_READ;
use fs_kernel_interfaces::module::{Notice, Refusal};
use fs_module_catalog::{AddressKey, SourceRepository, default_fault};
use fs_objects::By;

use crate::core::{ReadBy, Shelf};
use crate::schedule::Schedule;
use crate::source_state::{NO_SOURCE, SourceState, no_default, resolve};

/// Conflict: the state has to change (a read) before the question has an answer.
const NOT_READ_YET: u16 = 409;

impl Shelf {
    /// The state of one source now.
    pub(crate) async fn state_of(&self, source: &Source) -> Result<Box<dyn SourceState>, Refusal> {
        let key = AddressKey::of(&source.url);
        let written = self.records.written(&key).await?;
        // A floor that cannot be read is still a floor: never "never read".
        let floor = !matches!(self.records.floor(&key).await, Ok(None));
        let accepted = self.accepted.read().await;
        let now = self.reading.now();
        let held = accepted
            .get(&source.id)
            .filter(|h| h.vouches_for(source, now).is_some())
            .map(|h| h.listed(&self.listing).count());
        Ok(resolve(written.as_ref(), held, floor))
    }

    /// Writes the state of the last read down, best effort: it is what a person is told and never fails a read or
    /// takes the place of its refusal.
    pub(crate) async fn note_read(
        &self,
        by: &By,
        read_by: ReadBy,
        key: &AddressKey,
        state: &dyn SourceState,
    ) {
        if let Err(why) = self.records.note(by, key, state, read_by.word()).await {
            eprintln!("fs-catalog-service: read-note-not-written {}", why.detail());
        }
    }

    /// The refusal of the offer form while no source is read. The word stays `not-ready` (the neighbour that installs
    /// reads it); the detail is the name of the text of the case (never read, or why the read failed). Status 409, not
    /// 503: the door drops the detail of every refusal from 500 up.
    pub(crate) async fn not_read(&self) -> Refusal {
        let notice = self.empty_notice().await.ok().flatten();
        let detail = notice.as_ref().map_or(NO_SOURCE, |n| n.text().as_str());
        Refusal::from_wire(REFUSED_NOT_READ, NOT_READ_YET, detail, None)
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
        let Some(speaks) = speaks else {
            // Nothing is switched on: if that is because the shipped default repositories are not taken, say so.
            let none = self.records.list().await?.list().is_empty();
            return Ok((none && default_fault().is_some()).then(no_default));
        };
        let choice = self.records.schedule(&self.limits).await?;
        Ok(Some(match choice {
            Schedule::Undecided => speaks.notice_before_choice(),
            _ => speaks.notice(),
        }))
    }
}
