//! The read by schedule: looks now and then whether one is due, and reads as `source.refresh` without a record does.
//!
//! Pattern: Active Object (one loop, its own actor) over the ONE reading flow of `refresh.rs`: the same built-in keys,
//! trust demand, floor and lock, only switched-on sources. SECURITY: it acts only on the choice a person stored; its
//! writes name the module, never the person. It exists only in a started module, so never before there is "me".

use std::sync::Arc;

use fs_rpc::{Stop, Underway};

use crate::core::{ReadBy, Shelf, Unit};
use crate::refresh::refresh_all;
use crate::schedule::{Schedule, instant};

/// The automatic read of one module.
#[derive(Clone)]
pub struct AutoRead {
    pub(crate) shelf: Arc<Shelf>,
    pub(crate) underway: Underway,
}

impl AutoRead {
    /// Reads if the stored choice says one is due now; `true` if it did. The time is noted BEFORE the read, so a
    /// failed or interrupted one is tried again after the interval and not sooner. Without that note nothing is read.
    pub async fn read_if_due(&self) -> bool {
        let by = self.shelf.scheduler.clone();
        {
            let _one = self.shelf.writing.lock().await;
            let Ok(Some(now)) = self.due().await else {
                return false;
            };
            if let Err(why) = self.shelf.records.keep_schedule(&by, &now).await {
                eprintln!("fs-catalog-service: schedule-not-written {}", why.detail());
                return false;
            }
        }
        let unit = Unit {
            shelf: self.shelf.clone(),
            by: by.clone(),
            plain: by,
            read_by: ReadBy::Schedule,
            underway: self.underway.clone(),
        };
        if let Err(why) = refresh_all(unit).await {
            eprintln!("fs-catalog-service: automatic-read-failed {}", why.detail());
        }
        true
    }

    async fn due(&self) -> Result<Option<Schedule>, fs_kernel_interfaces::module::Refusal> {
        let Some(now) = instant(self.shelf.reading.now()) else {
            return Ok(None);
        };
        let kept = self.shelf.records.schedule(&self.shelf.limits).await?;
        Ok(kept.started(now))
    }

    /// Looks at once (what was due while the machine was off is read after the start) and then every so often, until
    /// `stop` is asked. Runs on the `LocalSet` of the door.
    pub async fn run(self, stop: Stop) {
        loop {
            let me = self.clone();
            let looked = async move { me.read_if_due().await };
            // A read under way ends even when the module stops; a stopping module begins none.
            if self.underway.run_to_end(looked).await.is_err() {
                return;
            }
            let pause = self.shelf.limits.look_every;
            if tokio::time::timeout(pause, stop.requested()).await.is_ok() {
                return;
            }
        }
    }
}
