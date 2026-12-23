//! What `source.refresh` does once the command is accepted.
//!
//! Pattern: Template Method - fetch, then check again under the write lock, then keep; deviation: one flow, no variants.

use fs_kernel_catalogs::{Source, SourceId};
use fs_kernel_interfaces::module::{Applied, Refusal};
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_module_catalog::{AddressKey, HeldFloor, SerialMemory, SourceRepository};

use crate::core::Unit;
use crate::handlers::{SourceCommand, done, given, source_id, to_end};
use crate::held::Held;
use crate::source_state::{Failed, NO_SOURCE, Read, Why};

/// The source `id` as the list holds it now.
async fn current(at: &Unit, id: &SourceId) -> Result<Source, Refusal> {
    let list = at.shelf.records.list().await?.list();
    list.into_iter()
        .find(|s| &s.id == id)
        .ok_or_else(|| Refusal::from_wire("unknown-record", 404, "no such source", None))
}

/// The failed read is written down, if the source is still the one that was read. Best effort: the caller answers
/// with the refusal of the read, whatever happens here.
async fn note_failure(at: &Unit, source: &Source, key: &AddressKey, why: Why) {
    let _one = at.shelf.writing.lock().await;
    let list = at.shelf.records.list().await;
    if list.is_ok_and(|l| l.list().contains(source)) {
        let failed = Failed(why);
        at.shelf
            .note_read(&at.plain, at.read_by, key, &failed)
            .await;
    }
}

/// Fetch without the write lock (a slow or hostile server must not keep the person from switching it off), then keep
/// the result only if the source is still the same one and the floor of NOW lets the file pass.
async fn fetch_and_keep(at: Unit, id: SourceId) -> Result<usize, Refusal> {
    let (source, key, floor) = {
        let _one = at.shelf.writing.lock().await;
        let source = current(&at, &id).await?;
        if !Refresh.offered_on(&source) {
            return Err(Refusal::from_wire(
                "rejected",
                422,
                "the source is switched off",
                None,
            ));
        }
        let key = AddressKey::of(&source.url);
        let floor = HeldFloor::new(key.clone(), at.shelf.records.floor(&key).await?);
        (source, key, floor)
    };
    let reading = at.shelf.reading.clone();
    let asked = source.clone();
    // Network and Git block: never on the module's thread.
    let read = tokio::task::spawn_blocking(move || reading.read_or_why(&asked, floor))
        .await
        .map_err(|e| Refusal::from_wire("internal", 500, &e.to_string(), None))?;
    let accepted = match read {
        Ok(accepted) => accepted,
        Err(failure) => {
            note_failure(&at, &source, &key, failure.why).await;
            let refusal = Refusal::from_wire("rejected", 422, &failure.detail, None);
            return Err(refusal);
        }
    };
    let proof = accepted
        .vouched
        .first()
        .ok_or_else(|| Refusal::from_wire("internal", 500, "accepted without proof", None))?;
    let _one = at.shelf.writing.lock().await;
    if current(&at, &id).await? != source {
        return Err(Refusal::from_wire(
            "conflict",
            409,
            "the source changed meanwhile",
            None,
        ));
    }
    HeldFloor::new(key.clone(), at.shelf.records.floor(&key).await?)
        .remember(&source.url, proof.seen())
        .map_err(|_| {
            Refusal::from_wire("conflict", 409, "a newer catalog was read meanwhile", None)
        })?;
    // The floor first: entries are shown only when it is kept.
    at.shelf.records.raise(&at.by, &key, proof.seen()).await?;
    let count = accepted.entries.len();
    let held = Held::of(source, accepted)
        .ok_or_else(|| Refusal::from_wire("internal", 500, "accepted without proof", None))?;
    let read = Read(count);
    at.shelf.note_read(&at.plain, at.read_by, &key, &read).await;
    at.shelf.accepted.write().await.insert(id, held);
    Ok(count)
}

/// How many entries were read, and whether the offers are too large to be served whole (said at once, not only when
/// an installer is refused).
async fn counted(at: &Unit, count: usize) -> Result<String, Refusal> {
    let large = at.shelf.offers().await?.and_then(|o| o.too_large());
    Ok(large.map_or_else(|| count.to_string(), |why| format!("{count}; {why}")))
}

/// `source.refresh` on one source.
pub(crate) async fn refresh_one(at: Unit, id: SourceId) -> Result<Applied, Refusal> {
    let count = fetch_and_keep(at.clone(), id.clone()).await?;
    Ok(done(&id, &counted(&at, count).await?))
}

/// `source.refresh` without a record: every enabled source, each by the same road as alone. A source that fails does
/// not stop the next one (its record says why); only when none was read the command is refused, with the first refusal.
/// The step of the command is written by the first write of a floor; the writes after it are the same actor's without
/// one, because a step is written once.
pub(crate) async fn refresh_all(mut at: Unit) -> Result<Applied, Refusal> {
    let list = at.shelf.records.list().await?.list();
    let mut read = None;
    let mut first_refusal = None;
    for source in list.into_iter().filter(|s| Refresh.offered_on(s)) {
        if !at.read_by.goes_on(&at.shelf).await {
            break;
        }
        match fetch_and_keep(at.clone(), source.id).await {
            Ok(count) => {
                read = Some(read.unwrap_or(0) + count);
                at.by = at.plain.clone();
            }
            Err(refusal) => {
                first_refusal.get_or_insert(refusal);
            }
        }
    }
    match read {
        Some(count) => {
            let mut applied = Applied::default();
            applied.text = counted(&at, count).await?;
            Ok(applied)
        }
        None => {
            Err(first_refusal
                .unwrap_or_else(|| Refusal::from_wire("rejected", 422, NO_SOURCE, None)))
        }
    }
}

/// `source.refresh`: read the catalog of a source again, or of every enabled one.
pub(crate) struct Refresh;

impl SourceCommand for Refresh {
    fn offered_on_list(&self) -> bool {
        true
    }
    fn offered_on_entries(&self) -> bool {
        true
    }
    fn offered_on(&self, source: &Source) -> bool {
        source.enabled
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
