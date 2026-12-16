//! The commands on the sources, one object each.
//!
//! Pattern: Command (handler) in a Registry. A new command is a new object and one line of [`handlers`] (plus its entry
//! in `catalog/commands.json`). The rules of the list stay in `SourceList`; the trust rules in the reading.

use std::collections::BTreeMap;

use fs_interfaces::module::{Applied, Refusal};
use fs_interfaces::object::{Handler, Handlers, Keyed, Reply, Stamped};
use fs_kernel_catalogs::{Source, SourceId};
use fs_kernel_service_kit::args::{ArgRules, pairs, take};
use fs_kernel_service_kit::refusal::{Failure, refusal_of};
use fs_module_catalog::SourceRepository;

use crate::core::Unit;
use crate::ids::{source_of_record, source_record};
use crate::once::Once;
use crate::records::refused;
use crate::refresh::{refresh_all, refresh_one};

const ARGS: ArgRules<'static> = ArgRules {
    refused: &[],
    uid_max: 64,
};

#[allow(clippy::needless_pass_by_value)] // used as `map_err(bad)`
pub(crate) fn bad(why: Failure) -> Refusal {
    refusal_of(&why)
}

/// The id of a source as a person names it: 1 to 64 of `a-z`, `0-9` and `-`.
fn source_id(text: &str) -> Result<SourceId, Refusal> {
    let fits = (1..=64).contains(&text.len())
        && text
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'));
    if fits {
        Ok(SourceId(text.to_owned()))
    } else {
        Err(Refusal::from_wire(
            "bad-arguments",
            400,
            "an id is a-z, 0-9 and -",
            None,
        ))
    }
}

/// The arguments of a command, strictly; the source is the record or the argument `id`.
fn given(sent: &Stamped, allowed: &[&str]) -> Result<BTreeMap<String, String>, Refusal> {
    let asked = &sent.command().what;
    let mut got = ARGS.text_args(&pairs(&asked.args), allowed).map_err(bad)?;
    if let Some(record) = &asked.record {
        let id = source_of_record(record).ok_or_else(|| {
            Refusal::from_wire("bad-arguments", 400, "the record is no source", None)
        })?;
        if got.insert("id".to_owned(), id.to_owned()).is_some() {
            return Err(Refusal::from_wire(
                "bad-arguments",
                400,
                "the source is named twice",
                None,
            ));
        }
    }
    // No compare-and-set in this module: refused, never ignored. The step is [`Once`]'s.
    if asked.expect.is_some() {
        return Err(Refusal::from_wire(
            "unsupported",
            501,
            "no expect here",
            None,
        ));
    }
    Ok(got)
}

pub(crate) fn done(id: &SourceId, word: &str) -> Applied {
    let mut applied = Applied::default();
    applied.record = source_record(id);
    word.clone_into(&mut applied.text);
    applied
}

/// Run a write to its end also when the caller goes away.
async fn to_end(
    unit: &Unit,
    write: impl Future<Output = Result<Applied, Refusal>> + 'static,
) -> Result<Applied, Refusal> {
    unit.underway.run_to_end(write).await.unwrap_or_else(|e| {
        Err(Refusal::from_wire(
            "internal",
            500,
            &format!("the write: {e}"),
            None,
        ))
    })
}

/// `source.add`: a new source at an `https` address.
struct Add;
/// `source.enable`: switch a source on or off.
struct Enable;
/// `source.remove`: take a source away (never the reference source).
struct Remove;
/// `source.refresh`: read the catalog of a source again, or of every enabled one.
pub(crate) struct Refresh;

/// Pattern: Command - one command on the sources, and where it is offered. An offer is a hint for the menus, never a
/// right: the door asks the rules again for every call.
pub(crate) trait SourceCommand: Handler<Unit> {
    /// Offered on the list as a whole.
    fn offered_on_list(&self) -> bool {
        false
    }
    /// Offered on this source.
    fn offered_on(&self, _: &Source) -> bool {
        false
    }
}

impl SourceCommand for Add {
    fn offered_on_list(&self) -> bool {
        true
    }
}

impl SourceCommand for Enable {
    fn offered_on(&self, _: &Source) -> bool {
        true
    }
}

impl SourceCommand for Remove {
    fn offered_on(&self, source: &Source) -> bool {
        !source.reference
    }
}

impl SourceCommand for Refresh {
    fn offered_on_list(&self) -> bool {
        true
    }
    fn offered_on(&self, source: &Source) -> bool {
        source.enabled
    }
}

impl Keyed for Add {
    fn key(&self) -> &'static str {
        "source.add"
    }
}

impl Handler<Unit> for Add {
    fn run<'a>(&'a self, unit: &'a Unit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let mut got = given(sent, &["id", "url"])?;
            let id = source_id(&take(&mut got, "id").map_err(bad)?)?;
            let url = take(&mut got, "url").map_err(bad)?;
            let at = unit.clone();
            to_end(unit, async move {
                let _one = at.shelf.writing.lock().await;
                let mut list = at.shelf.records.list().await?;
                list.add(&url, id.clone()).map_err(|e| refused(&e))?;
                let all = list.list();
                let new = all.iter().find(|s| s.id == id);
                let new =
                    new.ok_or_else(|| Refusal::from_wire("internal", 500, "not added", None))?;
                at.shelf.records.keep(&at.by, new).await?;
                Ok(done(&id, "added"))
            })
            .await
        })
    }
}

impl Keyed for Enable {
    fn key(&self) -> &'static str {
        "source.enable"
    }
}

impl Handler<Unit> for Enable {
    fn run<'a>(&'a self, unit: &'a Unit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let mut got = given(sent, &["id", "enabled"])?;
            let id = source_id(&take(&mut got, "id").map_err(bad)?)?;
            // The wire edge: exactly these two words.
            let on: bool = take(&mut got, "enabled")
                .map_err(bad)?
                .parse()
                .map_err(|_| {
                    Refusal::from_wire("bad-arguments", 400, "`enabled` is true or false", None)
                })?;
            let at = unit.clone();
            to_end(unit, async move {
                let _one = at.shelf.writing.lock().await;
                let mut list = at.shelf.records.list().await?;
                list.set_enabled(&id, on).map_err(|e| refused(&e))?;
                let all = list.list();
                let now = all.iter().find(|s| s.id == id);
                let now =
                    now.ok_or_else(|| Refusal::from_wire("internal", 500, "not found", None))?;
                at.shelf.records.keep(&at.by, now).await?;
                if !on {
                    at.shelf.accepted.write().await.remove(&id);
                }
                Ok(done(&id, "set"))
            })
            .await
        })
    }
}

impl Keyed for Remove {
    fn key(&self) -> &'static str {
        "source.remove"
    }
}

impl Handler<Unit> for Remove {
    fn run<'a>(&'a self, unit: &'a Unit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let mut got = given(sent, &["id"])?;
            let id = source_id(&take(&mut got, "id").map_err(bad)?)?;
            let at = unit.clone();
            to_end(unit, async move {
                let _one = at.shelf.writing.lock().await;
                let mut list = at.shelf.records.list().await?;
                list.remove(&id).map_err(|e| refused(&e))?;
                at.shelf.records.forget(&at.by, &id).await?;
                at.shelf.accepted.write().await.remove(&id);
                Ok(done(&id, "removed"))
            })
            .await
        })
    }
}

impl Keyed for Refresh {
    fn key(&self) -> &'static str {
        "source.refresh"
    }
}

impl Handler<Unit> for Refresh {
    fn run<'a>(&'a self, unit: &'a Unit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            // No source named (neither the record nor `id`): every enabled one.
            let named = given(sent, &["id"])?.remove("id");
            let named = named.map(|id| source_id(&id)).transpose()?;
            let at = unit.clone();
            match named {
                Some(id) => to_end(unit, refresh_one(at, id)).await,
                None => to_end(unit, refresh_all(at)).await,
            }
        })
    }
}

/// Every command of the module: the ONE place of registration.
fn commands() -> [Box<dyn SourceCommand>; 4] {
    [
        Box::new(Add),
        Box::new(Enable),
        Box::new(Remove),
        Box::new(Refresh),
    ]
}

fn keys(offered: impl Fn(&dyn SourceCommand) -> bool) -> Vec<String> {
    let all = commands().into_iter().filter(|c| offered(c.as_ref()));
    all.map(|c| c.key().to_owned()).collect()
}

/// The commands offered on the list of sources.
pub(crate) fn offered_on_list() -> Vec<String> {
    keys(|c| c.offered_on_list())
}

/// The commands offered on one source.
pub(crate) fn offered_on(source: &Source) -> Vec<String> {
    keys(|c| c.offered_on(source))
}

/// The commands as the door runs them: each acts once per step.
pub(crate) fn handlers() -> Handlers<Unit> {
    let mut handlers = Handlers::new();
    for one in commands() {
        handlers
            .register(Box::new(Once(one)))
            .expect("the command keys are different, non-empty constants");
    }
    handlers
}
