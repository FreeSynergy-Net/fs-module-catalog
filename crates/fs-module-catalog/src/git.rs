//! Pattern: Adapter – `gix` behind [`Delivery`]: a shallow clone of a source, then its catalog file; the clone answers for the proofs.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use fs_kernel_catalogs::{FileName, Source};

use crate::address::{Address, AddressPolicy};
use crate::clone::{ORPHAN_AFTER, with_clone_using, with_kept};
use crate::clone_proofs::{CloneProofs, read_plain};
use crate::delivery::{Delivered, Delivery};
use crate::limits::CloneLimits;

/// Delivery from Git sources, with the clones kept below `<root>/sources/`.
#[derive(Debug, Clone)]
pub struct GitDelivery {
    root: PathBuf,
    catalogs: BTreeMap<String, String>,
    policy: AddressPolicy,
    limits: CloneLimits,
}

impl GitDelivery {
    /// Clones below `root`; no file names yet, `https` addresses only.
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            catalogs: BTreeMap::new(),
            policy: AddressPolicy::default(),
            limits: CloneLimits::default(),
        }
    }

    /// With another address setting.
    #[must_use]
    pub fn with_policy(mut self, policy: AddressPolicy) -> Self {
        self.policy = policy;
        self
    }

    /// With other limits for a clone.
    #[must_use]
    pub fn with_limits(mut self, limits: CloneLimits) -> Self {
        self.limits = limits;
        self
    }

    /// The catalog file of the format `format` at a source (`catalog.xml`).
    #[must_use]
    pub fn with_catalog(mut self, format: &str, file_name: &str) -> Self {
        self.catalogs
            .insert(format.to_owned(), file_name.to_owned());
        self
    }
}

impl GitDelivery {
    /// The delivery of what the last clone of a source left on this machine: the same files, no network.
    #[must_use]
    pub fn kept(self) -> KeptDelivery {
        KeptDelivery(self)
    }

    /// The name of the catalog file of `format` and the address of `source`.
    fn asked(&self, source: &Source, format: &str) -> Result<(FileName, Address), String> {
        let file_name = self
            .catalogs
            .get(format)
            .ok_or_else(|| format!("no catalog file is named for the format {format}"))?;
        let name = FileName::parse(file_name)
            .map_err(|e| format!("{file_name}: not a file name ({e:?})"))?;
        // Checked again here: a source may not have come through the list.
        let address = self
            .policy
            .admit(&source.url)
            .map_err(|e| format!("{}: {e}", source.id.0))?;
        Ok((name, address))
    }
}

/// Hands the catalog file of the clone `work` to `take`.
fn hand_over(
    work: &Path,
    source: &Source,
    name: &FileName,
    max_bytes: usize,
    take: &mut dyn FnMut(Delivered<'_>),
) -> Result<(), String> {
    let file =
        read_plain(work, name, max_bytes)?.ok_or_else(|| format!("{}: no {name}", source.url))?;
    take(Delivered {
        name,
        file,
        proofs: &CloneProofs::new(work),
    });
    Ok(())
}

impl Delivery for GitDelivery {
    fn deliver(
        &self,
        source: &Source,
        format: &str,
        max_bytes: usize,
        take: &mut dyn FnMut(Delivered<'_>),
    ) -> Result<(), String> {
        let (name, address) = self.asked(source, format)?;
        // The hand-over happens inside the lock of the store: the proofs are read from the same state as the file.
        let limits = self.limits;
        let clone = move |address: &Address, dest: &Path| clone_within(address, dest, limits);
        with_clone_using(&self.root, &address, &clone, true, ORPHAN_AFTER, |work| {
            hand_over(work, source, &name, max_bytes, take)
        })
    }
}

/// Pattern: Strategy – the kept clone of a source behind [`Delivery`]; made by [`GitDelivery::kept`]. Nothing of it is
/// believed more than what comes over the network: the same reader checks it.
#[derive(Debug, Clone)]
pub struct KeptDelivery(GitDelivery);

impl Delivery for KeptDelivery {
    fn deliver(
        &self,
        source: &Source,
        format: &str,
        max_bytes: usize,
        take: &mut dyn FnMut(Delivered<'_>),
    ) -> Result<(), String> {
        let (name, address) = self.0.asked(source, format)?;
        with_kept(&self.0.root, &address, |work| {
            hand_over(work, source, &name, max_bytes, take)
        })
    }
}

/// Clones the newest state of a source (depth 1) into `dest` with `gix`; `dest` must not exist or be empty.
///
/// The Git settings of this machine may rewrite an address (`url.<base>.insteadOf`); a rewrite to another scheme is refused.
///
/// The clone is held to the default [`CloneLimits`].
///
/// # Errors
/// Text describing the failure.
pub fn clone_catalog(address: &Address, dest: &Path) -> Result<(), String> {
    clone_within(address, dest, CloneLimits::default())
}

fn clone_within(address: &Address, dest: &Path, limits: CloneLimits) -> Result<(), String> {
    let (from, into) = (address.clone(), dest.to_owned());
    limits.hold(dest, move |stop| fetch(&from, &into, stop))
}

fn fetch(address: &Address, dest: &Path, stop: &AtomicBool) -> Result<(), String> {
    let scheme = address.scheme().to_owned();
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
        .fetch_then_checkout(gix::progress::Discard, stop)
        .map_err(|e| with_causes(&e))?;
    checkout
        .main_worktree(gix::progress::Discard, stop)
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
