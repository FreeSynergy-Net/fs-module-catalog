//! Pattern: Adapter – the folder of one clone behind the `Proofs` port: names in, bounded unvouched bytes out.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use fs_kernel_catalogs::{FileName, ProofFault, Proofs};

/// How many questions one fetch answers.
const MAX_ANSWERS: usize = 256;
/// How many bytes one fetch reads for its answers.
const MAX_BYTES: usize = 32 * 1024 * 1024;

/// The proof files of one fetch: only files directly in `place`, never through a link.
#[derive(Debug)]
pub(crate) struct CloneProofs {
    place: PathBuf,
    spent: RefCell<Spent>,
}

#[derive(Debug)]
struct Spent {
    answers: usize,
    bytes: usize,
    /// What was answered already: the same name gives the same bytes.
    known: BTreeMap<FileName, Option<Vec<u8>>>,
}

impl CloneProofs {
    pub(crate) fn new(place: &Path) -> Self {
        Self::with_budget(place, MAX_ANSWERS, MAX_BYTES)
    }

    fn with_budget(place: &Path, answers: usize, bytes: usize) -> Self {
        Self {
            place: place.to_owned(),
            spent: RefCell::new(Spent {
                answers,
                bytes,
                known: BTreeMap::new(),
            }),
        }
    }
}

fn used_up() -> ProofFault {
    ProofFault::Failed("the budget of this fetch is used up".to_owned())
}

impl Proofs for CloneProofs {
    fn proof(&self, name: &FileName, limit: usize) -> Result<Option<Vec<u8>>, ProofFault> {
        let mut spent = self.spent.borrow_mut();
        spent.answers = spent.answers.checked_sub(1).ok_or_else(used_up)?;
        if let Some(known) = spent.known.get(name) {
            return match known {
                Some(bytes) if bytes.len() > limit => Err(ProofFault::TooLarge),
                known => Ok(known.clone()),
            };
        }
        let cap = limit.min(spent.bytes);
        let got = read_plain(&self.place, name, cap).map_err(ProofFault::Failed)?;
        if let Some(bytes) = &got {
            if bytes.len() > spent.bytes {
                spent.bytes = 0;
                return Err(used_up());
            }
            spent.bytes -= bytes.len();
            if bytes.len() > limit {
                return Err(ProofFault::TooLarge);
            }
        }
        spent.known.insert(name.clone(), got.clone());
        Ok(got)
    }
}

/// The regular file `name` directly in `place`, at most `max_bytes + 1` of it; `None` when it is not there. The name
/// is matched byte for byte against the listing (a folding file system would open `Catalog.XML` for `catalog.xml`).
/// A link or anything else that is not a regular file is an error, wherever it points.
pub(crate) fn read_plain(
    place: &Path,
    name: &FileName,
    max_bytes: usize,
) -> Result<Option<Vec<u8>>, String> {
    let text = |e: std::io::Error| format!("{name}: {e}");
    let mut found = None;
    for entry in std::fs::read_dir(place).map_err(text)? {
        let entry = entry.map_err(text)?;
        if entry.file_name() == name.as_str() {
            found = Some(entry.path());
            break;
        }
    }
    let Some(path) = found else {
        return Ok(None);
    };
    match std::fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_file() => {}
        Ok(_) => return Err(format!("{name}: not a regular file")),
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(text(e)),
    }
    let cap = u64::try_from(max_bytes).map_or(u64::MAX, |m| m.saturating_add(1));
    let mut out = Vec::new();
    std::fs::File::open(&path)
        .map_err(text)?
        .take(cap)
        .read_to_end(&mut out)
        .map_err(text)?;
    Ok(Some(out))
}

#[cfg(test)]
mod tests;
