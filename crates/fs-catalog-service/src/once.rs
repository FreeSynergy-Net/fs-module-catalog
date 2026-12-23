//! A command that acts once per step.
//!
//! Pattern: Decorator (Idempotent Receiver) over the source commands.

use fs_kernel_catalogs::SourceId;
use fs_kernel_interfaces::module::Applied;
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_kernel_service_kit::args::parse_step;

use crate::core::Unit;
use crate::handlers::{SourceCommand, bad};
use crate::ids::source_record;

/// Pattern: Decorator (Idempotent Receiver) - a command with a step acts once. The step is written with the command's
/// own write (`By::step_for`, in one transaction), so it holds across a restart; a step the log has is answered and
/// nothing runs. The same step with another request is refused.
pub(crate) struct Once(pub(crate) Box<dyn SourceCommand>);

/// The answer to a step that already acted.
fn repeated(sent: &Stamped) -> Applied {
    let asked = &sent.command().what;
    let by_id = || asked.args.iter().find(|a| a.path == "id");
    let mut applied = Applied::default();
    applied.record = asked.record.clone().unwrap_or_else(|| {
        by_id().map_or_else(String::new, |a| source_record(&SourceId(a.text.clone())))
    });
    "repeated".clone_into(&mut applied.text);
    applied
}

impl Keyed for Once {
    fn key(&self) -> &str {
        self.0.key()
    }
}

impl Handler<Unit> for Once {
    fn run<'a>(&'a self, unit: &'a Unit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let asked = &sent.command().what;
            let step = match &asked.step {
                Some(s) => parse_step(&s.run, &s.step).map_err(bad)?,
                None => None,
            };
            let Some((run, step)) = step else {
                return self.0.run(unit, sent).await;
            };
            let mut unit = unit.clone();
            unit.by = unit.by.step_for(&run, &step, &asked.canonical());
            if unit.shelf.records.done_before(&unit.by).await? {
                return Ok(repeated(sent));
            }
            self.0.run(&unit, sent).await
        })
    }
}
