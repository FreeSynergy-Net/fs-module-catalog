//! Pattern: Repository – the sources and the rollback floors of the module as `ActivityStreams` 2 objects in `fs-objects`.
//! The rules of the list are `SourceList`; this only loads into it and keeps its answer. A floor is kept per address,
//! apart from the list: removing a source never forgets what was accepted from its address.

use std::sync::Arc;

use fs_kernel_catalogs::{Seen, Source, SourceId};
use fs_kernel_interfaces::module::Refusal;
use fs_kernel_service_kit::refusal::{refusal_of, step_reused};
use fs_kernel_signing::Digest;
use fs_module_catalog::{
    AddressKey, AddressPolicy, SourceError, SourceList, SourceRepository, default_sources,
};
use fs_objects::{
    By, ChangeFilter, Envelope, Outcome, Query, Store, StoredObject, TursoStore, Write,
};
use serde_json::json;

use crate::source_state::{SourceState, Why, Written};

const SOURCE: &str = "fs:CatalogSource";
const FLOOR: &str = "fs:CatalogFloor";
const READING: &str = "fs:CatalogReading";
const MEDIA_TYPE: &str = "application/activity+json";
/// More sources than a person keeps; a list that reaches it is refused, never cut.
const MOST: usize = 1000;

fn broken(why: impl std::fmt::Display) -> Refusal {
    Refusal::from_wire("internal", 500, &why.to_string(), None)
}

/// What a refused source change is to the caller.
pub(crate) fn refused(why: &SourceError) -> Refusal {
    match why {
        SourceError::NotFound => Refusal::from_wire("unknown-record", 404, "no such source", None),
        SourceError::Duplicate => {
            Refusal::from_wire("rejected", 422, "this id or address exists", None)
        }
        SourceError::ReferenceSource => Refusal::from_wire(
            "rejected",
            422,
            "the reference source is never removed",
            None,
        ),
        SourceError::Address(e) => Refusal::from_wire("bad-arguments", 400, &e.to_string(), None),
    }
}

/// The sources and floors over one store.
#[derive(Clone)]
pub struct Records {
    store: Arc<TursoStore>,
}

impl Records {
    /// Over an opened store.
    #[must_use]
    pub fn new(store: Arc<TursoStore>) -> Self {
        Self { store }
    }

    async fn of_type(&self, kind: &str) -> Result<Vec<StoredObject>, Refusal> {
        let mut query = Query::default();
        query.object_type = Some(kind.to_owned());
        let found = Store::query(&*self.store, &query).await.map_err(broken)?;
        if found.len() >= MOST {
            return Err(broken("too many records"));
        }
        Ok(found)
    }

    /// The list: the reference source first, then what the person added. A stored entry the rules do not take makes
    /// the whole list fail; nothing is left out silently.
    ///
    /// # Errors
    /// `internal`.
    pub(crate) async fn list(&self) -> Result<SourceList, Refusal> {
        let mut list = SourceList::new(AddressPolicy::default());
        let shipped = default_sources();
        let mut stored = self.of_type(SOURCE).await?;
        stored.sort_by(|a, b| a.envelope.name.cmp(&b.envelope.name));
        for object in stored {
            let text = |key: &str| object.content[key].as_str().unwrap_or_default().to_owned();
            let id = SourceId(text("name"));
            let enabled = object.content["fs:enabled"].as_bool() == Some(true);
            if !shipped.iter().any(|s| s.id == id) {
                list.add(&text("url"), id.clone())
                    .map_err(|e| broken(format!("{e:?}")))?;
            }
            list.set_enabled(&id, enabled)
                .map_err(|e| broken(format!("{e:?}")))?;
        }
        Ok(list)
    }

    async fn object_of(&self, kind: &str, name: &str) -> Result<Option<StoredObject>, Refusal> {
        Ok(self
            .of_type(kind)
            .await?
            .into_iter()
            .find(|o| o.envelope.name == name))
    }

    /// Whether the step of `by` already acted: `false` without a step. Writes nothing.
    ///
    /// # Errors
    /// The step belongs to another request; `internal`.
    pub(crate) async fn done_before(&self, by: &By) -> Result<bool, Refusal> {
        let (Some(run), Some(step)) = (&by.context, &by.step) else {
            return Ok(false);
        };
        let mut filter = ChangeFilter::default();
        filter.run = Some(run.clone());
        let units = Store::changes_by(&*self.store, &filter)
            .await
            .map_err(broken)?;
        let Some(old) = units.iter().find(|a| a.step.as_ref() == Some(step)) else {
            return Ok(false);
        };
        // The store looks at the step before it plans a write; the revision no object has keeps this a question.
        let ask = Write::Delete {
            id: old.object,
            expect: Some(u64::MAX),
        };
        match Store::write_by(&*self.store, by, vec![ask])
            .await
            .map_err(broken)?
        {
            Outcome::Done(done) if done.replayed => Ok(true),
            Outcome::StepReused { .. } => Err(refusal_of(&step_reused())),
            _ => Err(broken("the step could not be asked")),
        }
    }

    async fn write(&self, by: &By, write: Write) -> Result<(), Refusal> {
        match Store::write_by(&*self.store, by, vec![write])
            .await
            .map_err(broken)?
        {
            // The same step arrived twice at once: the second one does nothing further.
            Outcome::Done(done) if done.replayed => Err(Refusal::from_wire(
                "conflict",
                409,
                "this step already ran",
                None,
            )),
            Outcome::Done(_) => Ok(()),
            Outcome::StepReused { .. } => Err(refusal_of(&step_reused())),
            _ => Err(Refusal::from_wire(
                "conflict",
                409,
                "changed meanwhile",
                None,
            )),
        }
    }

    async fn put(
        &self,
        by: &By,
        kind: &str,
        name: &str,
        content: serde_json::Value,
    ) -> Result<(), Refusal> {
        let old = self.object_of(kind, name).await?;
        let mut envelope = Envelope::new(kind, name);
        let expect = old.as_ref().map(|o| o.rev);
        if let Some(old) = old {
            envelope.id = old.envelope.id;
        }
        let object = StoredObject::new(envelope, MEDIA_TYPE, content);
        self.write(by, Write::Put { object, expect }).await
    }

    /// Keeps one source as the list holds it now.
    pub(crate) async fn keep(&self, by: &By, source: &Source) -> Result<(), Refusal> {
        let content = json!({
            "type": SOURCE,
            "name": source.id.0,
            "url": source.url,
            "fs:enabled": source.enabled,
        });
        self.put(by, SOURCE, &source.id.0, content).await
    }

    /// Takes the record of a source away; its floor stays.
    pub(crate) async fn forget(&self, by: &By, id: &SourceId) -> Result<(), Refusal> {
        let Some(old) = self.object_of(SOURCE, &id.0).await? else {
            return Ok(());
        };
        let write = Write::Delete {
            id: old.envelope.id,
            expect: Some(old.rev),
        };
        self.write(by, write).await
    }

    /// The floor of an address. A record that cannot be read is an error, never "first contact".
    pub(crate) async fn floor(&self, key: &AddressKey) -> Result<Option<Seen>, Refusal> {
        let Some(object) = self.object_of(FLOOR, key.as_str()).await? else {
            return Ok(None);
        };
        let serial = object.content["fs:serial"]
            .as_str()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| broken("a floor without serial"))?;
        let digest = object.content["fs:digest"]
            .as_str()
            .and_then(|s| Digest::parse(s).ok())
            .ok_or_else(|| broken("a floor without digest"))?;
        Ok(Some(Seen { serial, digest }))
    }

    /// Notes the accepted floor of an address.
    pub(crate) async fn raise(
        &self,
        by: &By,
        key: &AddressKey,
        seen: &Seen,
    ) -> Result<(), Refusal> {
        let content = json!({
            "type": FLOOR,
            "url": key.as_str(),
            "fs:serial": seen.serial.to_string(),
            "fs:digest": seen.digest.as_str(),
        });
        self.put(by, FLOOR, key.as_str(), content).await
    }

    /// Whether nothing was ever written: no source, no floor, no read.
    pub(crate) async fn untouched(&self) -> Result<bool, Refusal> {
        for kind in [SOURCE, FLOOR, READING] {
            if !self.of_type(kind).await?.is_empty() {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// What is written of the last read of an address.
    pub(crate) async fn written(&self, key: &AddressKey) -> Result<Option<Written>, Refusal> {
        let object = self.object_of(READING, key.as_str()).await?;
        Ok(object.map(|o| {
            let text = |name: &str| o.content[name].as_str().unwrap_or_default().to_owned();
            Written {
                state: text("fs:state"),
                why: text("fs:why"),
                by: text("fs:by"),
            }
        }))
    }

    /// Writes down the state of the last read of an address. `by` carries no step: the step of a command belongs to
    /// the write that does what it asked.
    pub(crate) async fn note(
        &self,
        by: &By,
        key: &AddressKey,
        state: &dyn SourceState,
        reader: &str,
    ) -> Result<(), Refusal> {
        let content = json!({
            "type": READING,
            "url": key.as_str(),
            "fs:state": state.word(),
            "fs:why": state.why().map_or("", Why::word),
            "fs:by": reader,
        });
        self.put(by, READING, key.as_str(), content).await
    }
}

mod schedule;
#[cfg(test)]
mod tests;
