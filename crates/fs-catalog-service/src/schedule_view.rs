//! The person's choice of the automatic read as a record of the type `CatalogSchedule`.
//!
//! Pattern: Adapter (values of the module as `RecordView`).

use fs_kernel_interfaces::module::{RecordView, Refusal, Value};

use crate::core::Shelf;
use crate::ids::SCHEDULE_RECORD;
use crate::schedule::Schedule;
use crate::schedule_commands::offered_on_schedule;

/// The one record: the state, the rule when it is on, and when the next read is.
pub(crate) async fn schedule_view(shelf: &Shelf) -> Result<RecordView, Refusal> {
    let choice = shelf.records.schedule(&shelf.limits).await?;
    let mut values = vec![Value::new("state", choice.word())];
    if let Schedule::On { every, .. } = &choice {
        values.push(Value::new("frequency", every.frequency()));
        values.push(Value::new("interval", &every.interval().to_string()));
    }
    let next = choice.next().map(|at| at.to_string());
    values.extend(next.map(|at| Value::new("next", &at)));
    let mut record = RecordView::default();
    SCHEDULE_RECORD.clone_into(&mut record.id);
    record.values = values;
    record.may = offered_on_schedule();
    Ok(record)
}
