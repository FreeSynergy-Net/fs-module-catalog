//! What `source.refresh` does once the command is accepted.
//!
//! Pattern: Template Method - fetch, then check again under the write lock, then keep; deviation: one flow, no variants.

use fs_interfaces::module::{Applied, Refusal};
use fs_kernel_catalogs::{Source, SourceId};
use fs_module_catalog::{AddressKey, HeldFloor, SerialMemory, SourceRepository};

use crate::core::Unit;
use crate::handlers::{Refresh, SourceCommand, done};
use crate::held::Held;
use crate::source_state::{Failed, Read, Why};

/// The source `id` as the list holds it now.
async fn current(at: &Unit, id: &SourceId) -> Result<Source, Refusal> {
    let list = at.shelf.records.list().await?.list();
    list.into_iter()
        .find(|s| &s.id == id)
        .ok_or_else(|| Refusal::from_wire("unknown-record", 404, "no such source", None))
}

/// The failed read is written down, if the source is still the one that was read.
async fn note_failure(
    at: &Unit,
    source: &Source,
    key: &AddressKey,
    why: Why,
) -> Result<(), Refusal> {
    let _one = at.shelf.writing.lock().await;
    let now = at.shelf.records.list().await?.list();
    if !now.contains(source) {
        return Ok(());
    }
    let state = Failed(why);
    at.shelf.records.note(&at.shelf.keeper, key, &state).await
}

/// Fetch without the write lock (a slow or hostile server must not keep the person from switching it off), then keep
/// the result only if the source is still the same one and the floor of NOW lets the file pass.
pub(crate) async fn fetch_and_keep(at: Unit, id: SourceId) -> Result<Applied, Refusal> {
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
            note_failure(&at, &source, &key, failure.why).await?;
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
    let state = Read(count);
    at.shelf
        .records
        .note(&at.shelf.keeper, &key, &state)
        .await?;
    at.shelf.accepted.write().await.insert(id.clone(), held);
    // Said at once, not only when an installer is refused.
    let large = at.shelf.offers().await?.and_then(|o| o.too_large());
    let text = large.map_or_else(|| count.to_string(), |why| format!("{count}; {why}"));
    Ok(done(&id, &text))
}
