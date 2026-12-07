//! Pattern: Repository + Template method – the catalog module: where descriptions come from ([`SourceRepository`]), what was
//! accepted from each source ([`SerialMemory`]) and the ONE flow that reads a signed catalog ([`CatalogReader`]).
//!
//! # The flow, fail closed
//! deliver, size limit, `Exchange::claims` (nobody has vouched yet), every demanded `SourceTrust` object vouches for
//! these very bytes, rollback/fork/expiry floor ([`freshness`]), full `Exchange::read` with the `Vouched`, remember serial and digest. Any
//! failure ends the read; nothing is remembered then. No demanded trust object, or one that is not registered: refusal.
//!
//! # Deliberately not here
//! Trust objects and signature code (order I-6), file formats (`fs-catalog-<kind>`), downloading and installing packages
//! and what is installable (`fs-module-packages`), commands, forms and storage in `fs-objects` (PK-6).
#![deny(missing_docs)]

mod atomic;
mod cache;
mod clone;
mod delivery;
mod file_sources;
mod fresh;
mod git;
mod memory;
mod reader;
mod source;

pub use atomic::StoreError;
pub use cache::{CATALOG_FRESH_FOR, CatalogCache};
pub use clone::{ORPHAN_AFTER, with_clone};
pub use delivery::{Delivered, Delivery};
pub use file_sources::FileSources;
pub use fresh::freshness;
pub use git::{GitDelivery, clone_catalog};
pub use memory::{FileSerials, MemoryError, Remembered, SerialMemory};
pub use reader::{Accepted, CatalogReader, DEFAULT_MAX_BYTES, ReadRefusal};
pub use source::{REFERENCE_ID, REFERENCE_URL, SourceError, SourceRepository, reference_source};
