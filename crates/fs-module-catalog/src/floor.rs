//! Pattern: Memento + Value object – the rollback floor of ONE address, handed to a read by a storage that is not the
//! `serials.toml` file. The rule for serial and fork stays the one of the contract (`freshness`).

use std::sync::Mutex;
use std::sync::PoisonError;

use fs_kernel_catalogs::{Claims, Seen, freshness};

use crate::address::identity_of;
use crate::atomic::StoreError;
use crate::memory::{MemoryError, Remembered, SerialMemory, memory_of};

/// The same for every spelling of one repository: the key a floor is kept under.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct AddressKey(String);

impl AddressKey {
    /// The key of the address text `url`.
    #[must_use]
    pub fn of(url: &str) -> Self {
        Self(identity_of(url))
    }

    /// The text to store.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The floor of one address, for one read. It answers for that address only; another one is an error, never "first
/// contact".
#[derive(Debug)]
pub struct HeldFloor {
    key: AddressKey,
    seen: Mutex<Option<Seen>>,
}

impl HeldFloor {
    /// What the storage holds for `key`; `None` only when it holds nothing.
    #[must_use]
    pub fn new(key: AddressKey, seen: Option<Seen>) -> Self {
        Self {
            key,
            seen: Mutex::new(seen),
        }
    }

    fn ours(&self, url: &str) -> Result<(), StoreError> {
        if AddressKey::of(url) == self.key {
            Ok(())
        } else {
            Err(StoreError::Format("floor of another address".to_owned()))
        }
    }
}

impl SerialMemory for HeldFloor {
    fn remembered(&self, url: &str) -> Result<Remembered, StoreError> {
        self.ours(url)?;
        let seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(Remembered {
            seen: seen.clone(),
            unhashed: None,
        })
    }

    fn remember(&self, url: &str, seen: &Seen) -> Result<(), MemoryError> {
        self.ours(url).map_err(MemoryError::Store)?;
        let mut held = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        let claims = Claims {
            serial: seen.serial,
            // The expiry was judged when the file was read; 0.7.0 refuses "no expiry", so the memory says "never".
            expires: Some(u64::MAX),
        };
        let floor = memory_of(held.as_ref());
        freshness(claims, &seen.digest, floor, 0).map_err(MemoryError::Refused)?;
        *held = Some(seen.clone());
        Ok(())
    }
}
