//! The person's answer to "read automatically?": `schedule.set` and `schedule.off`.
//!
//! Pattern: Command (handler), registered beside the source commands. SECURITY: both are `human_only` in
//! `catalog/commands.json`, enforced by the door: a bot or a run can never switch network reads on.

use fs_kernel_interfaces::module::{Applied, Refusal};
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_kernel_service_kit::args::{pairs, take};

use crate::core::Unit;
use crate::handlers::{ARGS, SourceCommand, bad, to_end};
use crate::ids::SCHEDULE_RECORD;
use crate::schedule::{Every, Schedule, instant};

fn wrong(why: &str) -> Refusal {
    Refusal::from_wire("bad-arguments", 400, why, None)
}

/// The arguments, strictly; a record, if named, is the one schedule.
fn given(
    sent: &Stamped,
    allowed: &[&str],
) -> Result<std::collections::BTreeMap<String, String>, Refusal> {
    let asked = &sent.command().what;
    if asked
        .record
        .as_deref()
        .is_some_and(|r| r != SCHEDULE_RECORD)
    {
        return Err(wrong("the record is not the schedule"));
    }
    if asked.expect.is_some() {
        return Err(Refusal::from_wire(
            "unsupported",
            501,
            "no expect here",
            None,
        ));
    }
    ARGS.text_args(&pairs(&asked.args), allowed).map_err(bad)
}

async fn keep(unit: &Unit, choice: Schedule) -> Result<Applied, Refusal> {
    let at = unit.clone();
    to_end(unit, async move {
        let _one = at.shelf.writing.lock().await;
        at.shelf.records.keep_schedule(&at.by, &choice).await?;
        let mut applied = Applied::default();
        SCHEDULE_RECORD.clone_into(&mut applied.record);
        choice.word().clone_into(&mut applied.text);
        Ok(applied)
    })
    .await
}

/// The commands offered on the schedule.
pub(crate) fn offered_on_schedule() -> Vec<String> {
    vec![Set.key().to_owned(), Off.key().to_owned()]
}

/// `schedule.set`: read by itself every so often.
pub(crate) struct Set;
/// `schedule.off`: do not read by itself.
pub(crate) struct Off;

impl SourceCommand for Set {
    fn offered_on_list(&self) -> bool {
        true
    }
}

impl SourceCommand for Off {
    fn offered_on_list(&self) -> bool {
        true
    }
}

impl Keyed for Set {
    fn key(&self) -> &'static str {
        "schedule.set"
    }
}

impl Handler<Unit> for Set {
    fn run<'a>(&'a self, unit: &'a Unit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let mut got = given(sent, &["frequency", "interval"])?;
            let word = take(&mut got, "frequency").map_err(bad)?;
            let interval = take(&mut got, "interval").map_err(bad)?;
            let no = || wrong("not a frequency and interval the module offers");
            let every = interval
                .parse()
                .ok()
                .and_then(|n| Every::of(&unit.shelf.limits, &word, n))
                .ok_or_else(no)?;
            let since = instant(unit.shelf.reading.now())
                .ok_or_else(|| Refusal::from_wire("internal", 500, "no time", None))?;
            keep(unit, Schedule::on(every, since).ok_or_else(no)?).await
        })
    }
}

impl Keyed for Off {
    fn key(&self) -> &'static str {
        "schedule.off"
    }
}

impl Handler<Unit> for Off {
    fn run<'a>(&'a self, unit: &'a Unit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            given(sent, &[])?;
            keep(unit, Schedule::Off).await
        })
    }
}
