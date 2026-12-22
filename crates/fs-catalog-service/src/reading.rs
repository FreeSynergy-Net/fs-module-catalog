//! Pattern: Strategy – how the service reads the catalog of one source. The real one assembles the ONE flow of
//! `fs-module-catalog` with the objects it demands; nothing here checks anything itself.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use fs_catalog_appstream::AppStreamCollection;
use fs_kernel_catalogs::software::OrderKey;
use fs_kernel_catalogs::{Exchange, Source};
use fs_kernel_registry::{Keyed, Registry};
use fs_module_catalog::{
    Accepted, CatalogReader, Delivery, GitDelivery, HeldFloor, ReadRefusal, TrustedKeys,
    pinned_key, standard_trust,
};

use crate::source_state::Why;

/// The name of the catalog file in a source.
const CATALOG_FILE: &str = "catalog.xml";
/// The name of the version order of an `AppStream` catalog.
const APPSTREAM: &str = "appstream";

/// Pattern: Value Object - a read that did not work: the reason a person is told, and the text of the refusal.
#[derive(Clone, Debug)]
pub struct ReadFailure {
    /// The reason.
    pub why: Why,
    /// What the refusal says.
    pub detail: String,
}

impl ReadFailure {
    fn other(detail: String) -> Self {
        let why = Why::Other;
        Self { why, detail }
    }
}

impl From<ReadRefusal> for ReadFailure {
    fn from(refusal: ReadRefusal) -> Self {
        let why = match refusal {
            ReadRefusal::Delivery(_) => Why::Unreachable,
            ReadRefusal::Trust(_) => Why::NotTrusted,
            ReadRefusal::Catalog(_) | ReadRefusal::TooLarge | ReadRefusal::NoFormat(_) => {
                Why::Unreadable
            }
            ReadRefusal::Disabled | ReadRefusal::NoTrust(_) | ReadRefusal::Memory(_) => Why::Other,
        };
        let detail = format!("{refusal:?}");
        Self { why, detail }
    }
}

/// Pattern: Strategy – reads one source over its floor. Blocking: the service calls it on a thread of its own.
pub trait Reading: Send + Sync {
    /// The accepted catalog.
    ///
    /// # Errors
    /// Text: why nothing was accepted.
    fn read(&self, source: &Source, floor: HeldFloor) -> Result<Accepted, String>;

    /// As [`Self::read`], with the reason a person is told. The default knows no reason.
    ///
    /// # Errors
    /// [`ReadFailure`].
    fn read_or_why(&self, source: &Source, floor: HeldFloor) -> Result<Accepted, ReadFailure> {
        self.read(source, floor).map_err(ReadFailure::other)
    }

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
    ) -> Result<Accepted, ReadFailure> {
        let tuf = self.tuf_root().map_err(ReadFailure::other)?;
        let trust = standard_trust(TrustedKeys::builtin(), tuf)
            .map_err(|e| ReadFailure::other(format!("{e:?}")))?;
        let format = AppStreamCollection::new();
        let key = format.key().to_owned();
        let mut formats: Registry<dyn Exchange> = Registry::new();
        formats
            .register(Box::new(format))
            .map_err(|e| ReadFailure::other(format!("{e:?}")))?;
        let delivery = made(GitDelivery::new(&self.data).with_catalog(&key, CATALOG_FILE));
        let now = self
            .now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| ReadFailure::other(e.to_string()))?
            .as_secs();
        let accepted = CatalogReader::new(trust.objects, formats, delivery, Box::new(floor))
            .demanding(&trust.demand)
            .read(source, &key, now)
            .map_err(ReadFailure::from)?;
        held_by_pin(source, accepted)
    }
}

/// A default repository pins the trust object that must vouch for it; an accepted file that no such object vouched
/// for is not kept. Any other source passes.
fn held_by_pin(source: &Source, accepted: Accepted) -> Result<Accepted, ReadFailure> {
    match pinned_key(source) {
        Some(pin) if !accepted.vouched.iter().any(|v| v.by_key() == pin) => Err(ReadFailure {
            why: Why::NotTrusted,
            detail: format!("not vouched by the pinned key `{pin}`"),
        }),
        _ => Ok(accepted),
    }
}

impl Reading for SignedReading {
    fn read(&self, source: &Source, floor: HeldFloor) -> Result<Accepted, String> {
        self.read_or_why(source, floor).map_err(|f| f.detail)
    }

    fn read_or_why(&self, source: &Source, floor: HeldFloor) -> Result<Accepted, ReadFailure> {
        self.over(source, floor, |git| Box::new(git))
    }

    fn kept(&self, source: &Source, floor: HeldFloor) -> Result<Accepted, String> {
        self.over(source, floor, |git| Box::new(git.kept()))
            .map_err(|f| f.detail)
    }
}

#[cfg(test)]
mod pin_tests {
    use fs_kernel_catalogs::{Fetched, SourceTrust, TrustRefusal, Vouched};
    use fs_kernel_registry::Keyed;
    use fs_kernel_signing::Digest;
    use fs_module_catalog::{Accepted, Expiry, OPENPGP_CATALOG, TUF, reference_source};

    use super::held_by_pin;

    struct Trust(&'static str);

    impl Keyed for Trust {
        fn key(&self) -> &'static str {
            self.0
        }
    }

    impl SourceTrust for Trust {
        fn check(&self, _: &Fetched<'_>) -> Result<Vouched, TrustRefusal> {
            Err(TrustRefusal::Unsigned)
        }
    }

    fn accepted_by(keys: &[&'static str]) -> Accepted {
        Accepted {
            entries: Vec::new(),
            skipped: Vec::new(),
            vouched: keys
                .iter()
                .map(|k| Vouched::by(&Trust(k), 1, Digest::of(b"x")))
                .collect(),
            unhashed: None,
            expires: Expiry::default(),
        }
    }

    #[test]
    fn a_default_repository_is_kept_only_when_its_pinned_trust_object_vouched() {
        let reference = reference_source();
        assert!(held_by_pin(&reference, accepted_by(&[OPENPGP_CATALOG])).is_ok());
        assert!(held_by_pin(&reference, accepted_by(&[TUF, OPENPGP_CATALOG])).is_ok());
        assert!(
            held_by_pin(&reference, accepted_by(&[TUF])).is_err(),
            "vouched by the other trust object only"
        );
        assert!(
            held_by_pin(&reference, accepted_by(&[])).is_err(),
            "not vouched"
        );
    }

    #[test]
    fn a_source_the_person_added_is_not_pinned() {
        let mut own = reference_source();
        own.url = "https://example.org/Catalog".to_owned();
        assert!(held_by_pin(&own, accepted_by(&[TUF])).is_ok());
    }
}
