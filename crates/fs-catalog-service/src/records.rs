//! Pattern: Repository – the sources and the rollback floors of the module as `ActivityStreams` 2 objects in `fs-objects`.
//! The rules of the list are `SourceList`; this only loads into it and keeps its answer. A floor is kept per address,
//! apart from the list: removing a source never forgets what was accepted from its address.

use std::sync::Arc;

use fs_interfaces::module::Refusal;
use fs_kernel_catalogs::{Seen, Source, SourceId};
use fs_kernel_signing::Digest;
use fs_module_catalog::{
    AddressKey, AddressPolicy, REFERENCE_ID, SourceError, SourceList, SourceRepository,
};
use fs_objects::{By, Envelope, Outcome, Query, Store, StoredObject, TursoStore, Write};
use fs_types::{BasicValue as _, PersonRef};
use serde_json::json;

const SOURCE: &str = "fs:CatalogSource";
const FLOOR: &str = "fs:CatalogFloor";
const MEDIA_TYPE: &str = "application/activity+json";
/// More sources than a person keeps; a list that reaches it is refused, never cut.
const MOST: usize = 1000;

fn broken(why: impl std::fmt::Display) -> Refusal {
    Refusal::of("internal", 500, &why.to_string())
}

/// What a refused source change is to the caller.
pub(crate) fn refused(why: &SourceError) -> Refusal {
    match why {
        SourceError::NotFound => Refusal::of("unknown-record", 404, "no such source"),
        SourceError::Duplicate => Refusal::of("rejected", 422, "this id or address exists"),
        SourceError::ReferenceSource => {
            Refusal::of("rejected", 422, "the reference source is never removed")
        }
        SourceError::Address(e) => Refusal::of("bad-arguments", 400, &e.to_string()),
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
        let mut stored = self.of_type(SOURCE).await?;
        stored.sort_by(|a, b| a.envelope.name.cmp(&b.envelope.name));
        for object in stored {
            let text = |key: &str| object.content[key].as_str().unwrap_or_default().to_owned();
            let id = SourceId(text("name"));
            let enabled = object.content["fs:enabled"].as_bool() == Some(true);
            if id.0 != REFERENCE_ID {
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

    async fn write(&self, by: &PersonRef, write: Write) -> Result<(), Refusal> {
        let by = By::new(by.id.canonical(), by.clone());
        match Store::write_by(&*self.store, &by, vec![write])
            .await
            .map_err(broken)?
        {
            Outcome::Done(_) => Ok(()),
            _ => Err(Refusal::of("conflict", 409, "changed meanwhile")),
        }
    }

    async fn put(
        &self,
        by: &PersonRef,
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
    pub(crate) async fn keep(&self, by: &PersonRef, source: &Source) -> Result<(), Refusal> {
        let content = json!({
            "type": SOURCE,
            "name": source.id.0,
            "url": source.url,
            "fs:enabled": source.enabled,
        });
        self.put(by, SOURCE, &source.id.0, content).await
    }

    /// Takes the record of a source away; its floor stays.
    pub(crate) async fn forget(&self, by: &PersonRef, id: &SourceId) -> Result<(), Refusal> {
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
        by: &PersonRef,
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
}

#[cfg(test)]
mod tests;
