//! Pattern: Adapter – `gix` behind [`Delivery`]: a shallow clone of a source, then its catalog file and proof files.

use std::collections::BTreeMap;
use std::io::{ErrorKind, Read};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use fs_kernel_catalogs::Source;

use crate::address::{Address, AddressPolicy};
use crate::clone::with_clone;
use crate::delivery::{Delivered, Delivery};

/// Delivery from Git sources, with the clones kept below `<root>/sources/`.
#[derive(Debug, Clone)]
pub struct GitDelivery {
    root: PathBuf,
    catalogs: BTreeMap<String, String>,
    proofs: BTreeMap<String, String>,
    policy: AddressPolicy,
}

impl GitDelivery {
    /// Clones below `root`; no file names yet, `https` addresses only.
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            catalogs: BTreeMap::new(),
            proofs: BTreeMap::new(),
            policy: AddressPolicy::default(),
        }
    }

    /// With another address setting.
    #[must_use]
    pub fn with_policy(mut self, policy: AddressPolicy) -> Self {
        self.policy = policy;
        self
    }

    /// The catalog file of the format `format` at a source (`catalog.xml`).
    #[must_use]
    pub fn with_catalog(mut self, format: &str, file_name: &str) -> Self {
        self.catalogs
            .insert(format.to_owned(), file_name.to_owned());
        self
    }

    /// The file beside the catalog that the trust object `trust_key` reads (`catalog.xml.asc`).
    #[must_use]
    pub fn with_proof(mut self, trust_key: &str, file_name: &str) -> Self {
        self.proofs
            .insert(trust_key.to_owned(), file_name.to_owned());
        self
    }
}

/// A regular file of the clone (never a link out of it), at most `max_bytes + 1` of it; `None` when it is not there.
fn read_plain(path: &Path, max_bytes: usize) -> Result<Option<Vec<u8>>, String> {
    let text = |e: std::io::Error| format!("{}: {e}", path.display());
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => {}
        Ok(_) => return Err(format!("{}: not a regular file", path.display())),
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(text(e)),
    }
    let limit = u64::try_from(max_bytes).map_or(u64::MAX, |m| m.saturating_add(1));
    let mut out = Vec::new();
    std::fs::File::open(path)
        .map_err(text)?
        .take(limit)
        .read_to_end(&mut out)
        .map_err(text)?;
    Ok(Some(out))
}

impl Delivery for GitDelivery {
    fn deliver(
        &self,
        source: &Source,
        format: &str,
        max_bytes: usize,
    ) -> Result<Delivered, String> {
        let file_name = self
            .catalogs
            .get(format)
            .ok_or_else(|| format!("no catalog file is named for the format {format}"))?;
        // Checked again here: a source may not have come through the list.
        let address = self
            .policy
            .admit(&source.url)
            .map_err(|e| format!("{}: {e}", source.id.0))?;
        with_clone(&self.root, &address, |work| {
            let file = read_plain(&work.join(file_name), max_bytes)?
                .ok_or_else(|| format!("{}: no {file_name}", source.url))?;
            let mut proofs = BTreeMap::new();
            for (key, name) in &self.proofs {
                if let Some(bytes) = read_plain(&work.join(name), max_bytes)? {
                    proofs.insert(key.clone(), bytes);
                }
            }
            Ok(Delivered { file, proofs })
        })
    }
}

/// Clones the newest state of a source (depth 1) into `dest` with `gix`; `dest` must not exist or be empty.
///
/// The Git settings of this machine may rewrite an address (`url.<base>.insteadOf`); a rewrite to another scheme is refused.
///
/// # Errors
/// Text describing the failure.
pub fn clone_catalog(address: &Address, dest: &Path) -> Result<(), String> {
    let scheme = address.scheme().to_owned();
    let stop = AtomicBool::new(false);
    let mut prep = gix::prepare_clone(address.location(), dest).map_err(|e| e.to_string())?;
    prep = prep.with_shallow(gix::remote::fetch::Shallow::DepthAtRemote(NonZeroU32::MIN));
    prep = prep.configure_remote(move |remote| {
        let used = remote.url(gix::remote::Direction::Fetch);
        if used.is_some_and(|u| u.scheme.as_str() == scheme) {
            Ok(remote.with_fetch_tags(gix::remote::fetch::Tags::All))
        } else {
            Err("the Git settings turn this address into another scheme".into())
        }
    });
    let (mut checkout, _) = prep
        .fetch_then_checkout(gix::progress::Discard, &stop)
        .map_err(|e| with_causes(&e))?;
    checkout
        .main_worktree(gix::progress::Discard, &stop)
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// An error with what caused it; `gix` says the reason only there.
fn with_causes(error: &dyn std::error::Error) -> String {
    let causes = std::iter::successors(Some(error), |e| e.source());
    causes
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(": ")
}
