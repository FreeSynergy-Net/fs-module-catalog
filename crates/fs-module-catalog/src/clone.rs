//! Pattern: Guard + Unit of Work (one catalog read at a time, and a clone that is never half there).
//!
//! Every read of a source clones it. A read takes the lock of the store (a mutex for the threads of this process, `flock` on
//! `<root>/sources/.lock` for other processes; both go away with the process, also after a crash), clones into a folder of its own below
//! `<root>/sources/` and, only when the clone is whole, renames it to the place of that source. The old state is removed after that, so
//! a failed or aborted clone leaves the old state as it was. Whoever reads the folder does so inside the lock ([`with_clone`]).

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use fs_kernel_signing::Digest;

use crate::address::Address;
use crate::git::clone_catalog;

/// A clone folder left behind by a process that was killed is removed when it is older than this.
pub const ORPHAN_AFTER: Duration = Duration::from_secs(15 * 60);

const TMP_PREFIX: &str = ".clone-tmp-";
const OLD_PREFIX: &str = ".clone-old-";

static THREADS: Mutex<()> = Mutex::new(());
static COUNTER: AtomicU64 = AtomicU64::new(0);

/// The lock of the store's source reads; let go when dropped.
struct ReadLock {
    _file: File,
    _threads: MutexGuard<'static, ()>,
}

impl ReadLock {
    fn take(sources: &Path) -> io::Result<Self> {
        let threads = THREADS.lock().unwrap_or_else(PoisonError::into_inner);
        let file = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(sources.join(".lock"))?;
        file.lock()?;
        Ok(Self {
            _file: file,
            _threads: threads,
        })
    }
}

/// Clones `address` (newest state, depth 1) into a folder of its own, puts it in place atomically and runs `read` on it, all inside the
/// lock of the store. The folder stays below `<root>/sources/` as the last good state of this source.
///
/// # Errors
/// Text: the clone failed (the old state is untouched), the folder could not be put in place, or what `read` said.
pub fn with_clone<T>(
    root: &Path,
    address: &Address,
    read: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<T, String> {
    with_clone_using(root, address, &clone_catalog, true, ORPHAN_AFTER, read)
}

/// [`with_clone`] with the clone, the lock and the orphan age given (tests only; production always locks).
pub(crate) fn with_clone_using<T>(
    root: &Path,
    address: &Address,
    clone: &dyn Fn(&Address, &Path) -> Result<(), String>,
    lock: bool,
    orphan_after: Duration,
    read: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<T, String> {
    let sources = root.join("sources");
    fs::create_dir_all(&sources).map_err(|e| format!("{}: {e}", sources.display()))?;
    let _held = if lock {
        Some(ReadLock::take(&sources).map_err(|e| format!("source lock: {e}"))?)
    } else {
        None
    };
    sweep_orphans(&sources, orphan_after);
    let tmp = unique(&sources, TMP_PREFIX);
    if let Err(e) = clone(address, &tmp) {
        let _ = fs::remove_dir_all(&tmp);
        return Err(e);
    }
    let target = place_of(&sources, address.location());
    swap_in(&sources, &tmp, &target)?;
    read(&target)
}

/// Runs `read` on the folder the last whole clone of `address` left, inside the lock of the store. Nothing is fetched.
///
/// # Errors
/// Text: nothing is kept for this address, or what `read` said.
pub(crate) fn with_kept<T>(
    root: &Path,
    address: &Address,
    read: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<T, String> {
    let sources = root.join("sources");
    let kept = place_of(&sources, address.location());
    if !kept.is_dir() {
        return Err("nothing is kept for this source".to_owned());
    }
    let _held = ReadLock::take(&sources).map_err(|e| format!("source lock: {e}"))?;
    read(&kept)
}

/// The folder that holds the last clone of `url`.
fn place_of(sources: &Path, url: &str) -> PathBuf {
    let hash = Digest::of(url.as_bytes());
    sources.join(format!("work-{}", &hash.as_str()[..16]))
}

fn unique(sources: &Path, prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    sources.join(format!("{prefix}{}-{nanos}-{n}", std::process::id()))
}

/// Puts the whole clone `tmp` in the place `target`: the old state is renamed away first and removed only after the new one is there;
/// when the new one cannot be put in place the old one comes back.
fn swap_in(sources: &Path, tmp: &Path, target: &Path) -> Result<(), String> {
    let old = target.exists().then(|| unique(sources, OLD_PREFIX));
    if let Some(old) = &old {
        fs::rename(target, old).map_err(|e| format!("{}: {e}", target.display()))?;
    }
    if let Err(e) = fs::rename(tmp, target) {
        if let Some(old) = &old {
            let _ = fs::rename(old, target);
        }
        let _ = fs::remove_dir_all(tmp);
        return Err(format!("{}: {e}", target.display()));
    }
    if let Some(old) = old {
        let _ = fs::remove_dir_all(old);
    }
    Ok(())
}

/// Removes leftovers of a killed read: only folders with our own name patterns, and only older than `older_than`.
fn sweep_orphans(sources: &Path, older_than: Duration) {
    let Ok(entries) = fs::read_dir(sources) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !(name.starts_with(TMP_PREFIX) || name.starts_with(OLD_PREFIX)) {
            continue;
        }
        let age = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok());
        if age.is_some_and(|a| a >= older_than) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_process;
