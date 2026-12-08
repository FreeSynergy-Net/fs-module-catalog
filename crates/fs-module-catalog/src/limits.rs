//! Pattern: Value object + Guard – how long a clone may take and how much it may put on the disk. The clone runs on a
//! thread of its own and is told to stop (the `stop` flag of `gix`) as soon as either is passed; a server that does not
//! let `gix` look at the flag is left behind after a short grace, so the caller always gets its answer.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// How often the limits are looked at.
const LOOK_EVERY: Duration = Duration::from_millis(50);
/// How long a stopped clone gets to end and tidy up.
const GRACE: Duration = Duration::from_secs(2);

/// A size in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Bytes(pub u64);

/// The limits of one clone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloneLimits {
    /// The longest a clone may take.
    pub deadline: Duration,
    /// The most a clone may put on the disk: what was transferred and what was checked out, together.
    pub cap: Bytes,
}

impl Default for CloneLimits {
    fn default() -> Self {
        Self {
            deadline: Duration::from_secs(2 * 60),
            cap: Bytes(64 * 1024 * 1024),
        }
    }
}

impl CloneLimits {
    /// Runs `clone`, which fills `dest` and looks at the flag it is given.
    ///
    /// # Errors
    /// What `clone` said, or which limit was passed. A clone that passed a limit is never a success.
    pub(crate) fn hold(
        self,
        dest: &Path,
        clone: impl FnOnce(&AtomicBool) -> Result<(), String> + Send + 'static,
    ) -> Result<(), String> {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let (say, said) = channel();
        std::thread::Builder::new()
            .name("catalog-clone".to_owned())
            .spawn(move || {
                // Nobody listens any more when the clone was left behind.
                let _ = say.send(clone(&flag));
            })
            .map_err(|e| format!("clone: {e}"))?;
        let start = Instant::now();
        loop {
            let ended = said.recv_timeout(LOOK_EVERY);
            // Looked at after an end too: a fast clone can pass the cap between two looks.
            if let Some(over) = self.passed(start, dest) {
                stop.store(true, Ordering::SeqCst);
                if matches!(ended, Err(RecvTimeoutError::Timeout)) {
                    let _ = said.recv_timeout(GRACE);
                }
                return Err(over);
            }
            match ended {
                Ok(result) => return result,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err("the clone broke off".to_owned()),
            }
        }
    }

    fn passed(self, start: Instant, dest: &Path) -> Option<String> {
        if start.elapsed() >= self.deadline {
            Some(format!("the clone took longer than {:?}", self.deadline))
        } else if size_of(dest) > self.cap {
            Some(format!("the clone is larger than {} bytes", self.cap.0))
        } else {
            None
        }
    }
}

/// The bytes of the files below `dir`; links are not followed.
fn size_of(dir: &Path) -> Bytes {
    let Ok(entries) = fs::read_dir(dir) else {
        return Bytes(0);
    };
    Bytes(
        entries
            .flatten()
            .map(|entry| match entry.metadata() {
                Ok(m) if m.is_dir() => size_of(&entry.path()).0,
                Ok(m) => m.len(),
                Err(_) => 0,
            })
            .fold(0, u64::saturating_add),
    )
}
