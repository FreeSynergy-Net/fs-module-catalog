//! Pattern: Strategy – how the service reads the catalog of one source. The real one assembles the ONE flow of
//! `fs-module-catalog` with the objects it demands; nothing here checks anything itself.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use fs_catalog_appstream::AppStreamCollection;
use fs_kernel_catalogs::software::OrderKey;
use fs_kernel_catalogs::{Exchange, Source};
use fs_kernel_registry::{Keyed, Registry};
use fs_module_catalog::{
    Accepted, CatalogReader, Delivery, GitDelivery, HeldFloor, TrustedKeys, standard_trust,
};

/// The name of the catalog file in a source.
const CATALOG_FILE: &str = "catalog.xml";
/// The name of the version order of an `AppStream` catalog.
const APPSTREAM: &str = "appstream";

/// Pattern: Strategy – reads one source over its floor. Blocking: the service calls it on a thread of its own.
pub trait Reading: Send + Sync {
    /// The accepted catalog.
    ///
    /// # Errors
    /// Text: why nothing was accepted.
    fn read(&self, source: &Source, floor: HeldFloor) -> Result<Accepted, String>;

    /// The same flow over what the last read left on this machine; nothing is fetched. The default keeps nothing.
    ///
    /// # Errors
    /// Text: why nothing was accepted.
    fn kept(&self, _source: &Source, _floor: HeldFloor) -> Result<Accepted, String> {
        Err("nothing is kept".to_owned())
    }

    /// The time a file is judged by, when it is read and when it is served.
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }

    /// The version order of the catalogs this reads.
    fn order(&self) -> OrderKey {
        OrderKey::new(APPSTREAM).expect("a constant plain name")
    }
}

/// The real reading: Git, the built-in keys, TUF as soon as a root lies in the data folder, `https` only.
pub struct SignedReading {
    data: PathBuf,
}

impl SignedReading {
    /// Clones and an optional `tuf-root.json` below `data`.
    #[must_use]
    pub fn new(data: impl Into<PathBuf>) -> Self {
        Self { data: data.into() }
    }

    fn tuf_root(&self) -> Result<Option<Vec<u8>>, String> {
        match std::fs::read(self.data.join("tuf-root.json")) {
            Ok(root) => Ok(Some(root)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("tuf-root.json: {e}")),
        }
    }
}

impl SignedReading {
    /// The one flow, over the delivery `made` from the Git delivery of this data folder.
    fn over(
        &self,
        source: &Source,
        floor: HeldFloor,
        made: impl FnOnce(GitDelivery) -> Box<dyn Delivery>,
    ) -> Result<Accepted, String> {
        let trust = standard_trust(TrustedKeys::builtin(), self.tuf_root()?)
            .map_err(|e| format!("{e:?}"))?;
        let format = AppStreamCollection::new();
        let key = format.key().to_owned();
        let mut formats: Registry<dyn Exchange> = Registry::new();
        formats
            .register(Box::new(format))
            .map_err(|e| format!("{e:?}"))?;
        let delivery = made(GitDelivery::new(&self.data).with_catalog(&key, CATALOG_FILE));
        let now = self
            .now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_secs();
        CatalogReader::new(trust.objects, formats, delivery, Box::new(floor))
            .demanding(&trust.demand)
            .read(source, &key, now)
            .map_err(|e| format!("{e:?}"))
    }
}

impl Reading for SignedReading {
    fn read(&self, source: &Source, floor: HeldFloor) -> Result<Accepted, String> {
        self.over(source, floor, |git| Box::new(git))
    }

    fn kept(&self, source: &Source, floor: HeldFloor) -> Result<Accepted, String> {
        self.over(source, floor, |git| Box::new(git.kept()))
    }
}
