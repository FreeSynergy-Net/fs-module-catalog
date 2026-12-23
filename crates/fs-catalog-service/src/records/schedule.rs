//! The stored choice of the automatic read, one `ActivityStreams` 2 object.
//!
//! Pattern: Repository (a part of [`Records`]).

use fs_kernel_interfaces::module::Refusal;
use fs_objects::By;
use serde_json::json;

use super::Records;
use crate::schedule::{Every, Limits, Schedule};

const KIND: &str = "fs:CatalogSchedule";
const NAME: &str = "reading";

impl Records {
    /// The choice as it is kept. No object = never asked. An object the data does not take reads nothing
    /// (`Unreadable`).
    ///
    /// # Errors
    /// `internal`.
    pub(crate) async fn schedule(&self, limits: &Limits) -> Result<Schedule, Refusal> {
        let Some(object) = self.object_of(KIND, NAME).await? else {
            return Ok(Schedule::Undecided);
        };
        let text = |key: &str| object.content[key].as_str().unwrap_or_default();
        let on = || {
            let interval = text("fs:interval").parse().ok()?;
            let every = Every::of(limits, text("fs:frequency"), interval)?;
            Schedule::on(every, text("fs:since").parse().ok()?)
        };
        Ok(match text("fs:state") {
            "off" => Some(Schedule::Off),
            "on" => on(),
            _ => None,
        }
        .unwrap_or(Schedule::Unreadable))
    }

    /// Writes the choice down; only an answer of the person (`Off`, `On`) is ever written.
    pub(crate) async fn keep_schedule(&self, by: &By, now: &Schedule) -> Result<(), Refusal> {
        let mut content = json!({ "type": KIND, "name": NAME, "fs:state": now.word() });
        if let Schedule::On { every, since } = now {
            content["fs:frequency"] = json!(every.frequency());
            content["fs:interval"] = json!(every.interval().to_string());
            content["fs:since"] = json!(since.to_string());
        }
        self.put(by, KIND, NAME, content).await
    }
}
