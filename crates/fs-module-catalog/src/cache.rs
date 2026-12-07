//! Pattern: Cache (in memory, per source address). A catalog that was fetched and verified is kept for `fresh_for`; every caller in the
//! time gets the same one, so a batch of installs or a window session fetches each source once.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long a fetched catalog is reused in memory before it is fetched again (unless "refresh" was asked).
pub const CATALOG_FRESH_FOR: Duration = Duration::from_secs(10 * 60);

/// An in-memory cache of read catalogs, per source address.
#[derive(Debug)]
pub struct CatalogCache<T> {
    fresh_for: Duration,
    entries: Mutex<HashMap<String, (Instant, Arc<T>)>>,
}

impl<T> CatalogCache<T> {
    /// An empty cache that reuses an entry for `fresh_for`.
    #[must_use]
    pub fn new(fresh_for: Duration) -> Self {
        Self {
            fresh_for,
            entries: Mutex::new(HashMap::new()),
        }
    }

    /// The cached entry of `url`, or the result of `fetch` (which is then kept). Callers at the same time wait for one fetch.
    ///
    /// # Errors
    /// What `fetch` said; nothing is kept then.
    pub fn get_or_fetch(
        &self,
        url: &str,
        fetch: impl FnOnce() -> Result<T, String>,
    ) -> Result<Arc<T>, String> {
        self.get_or_fetch_at(url, Instant::now(), fetch)
    }

    /// [`CatalogCache::get_or_fetch`] with the time given (tests).
    ///
    /// # Errors
    /// What `fetch` said.
    pub fn get_or_fetch_at(
        &self,
        url: &str,
        now: Instant,
        fetch: impl FnOnce() -> Result<T, String>,
    ) -> Result<Arc<T>, String> {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((at, value)) = entries.get(url)
            && now.saturating_duration_since(*at) < self.fresh_for
        {
            return Ok(Arc::clone(value));
        }
        let value = Arc::new(fetch()?);
        entries.insert(url.to_owned(), (now, Arc::clone(&value)));
        Ok(value)
    }

    /// "Refresh": forgets everything, the next read fetches again.
    pub fn forget_all(&self) {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}

impl<T> Default for CatalogCache<T> {
    fn default() -> Self {
        Self::new(CATALOG_FRESH_FOR)
    }
}
