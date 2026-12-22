//! Pattern: Repository + Template method – the catalog module: where descriptions come from ([`SourceRepository`]), what was
//! accepted from each source ([`SerialMemory`]) and the ONE flow that reads a signed catalog ([`CatalogReader`]).
//!
//! # The flow, fail closed
//! deliver, size limit, `Exchange::claims` (nobody has vouched yet), every demanded `SourceTrust` object vouches for
//! these very bytes, rollback/fork/expiry floor (`freshness` of the contract, with the memory as the floor and the same `now`), full `Exchange::read` with the `Vouched`, remember serial and digest. Any
//! failure ends the read; nothing is remembered then. No demanded trust object, or one that is not registered: refusal.
//!
//! # Deliberately not here
//! Signature code (`fs-signing-openpgp` over `fs-lib-signature`), the SHA-256 and the serial rule (contracts), file formats (`fs-catalog-<kind>`), downloading and installing packages
//! and what is installable (`fs-module-packages`), commands, forms and storage in `fs-objects` (crate `fs-catalog-service`).
#![deny(missing_docs)]

mod address;
mod atomic;
mod cache;
mod clone;
mod clone_proofs;
mod delivery;
mod file_sources;
mod floor;
mod git;
mod limits;
mod list;
mod memory;
mod reader;
mod screenshot;
mod source;
mod trust_tuf;
mod trusts;

pub use address::{Address, AddressError, AddressPolicy};
pub use atomic::StoreError;
pub use cache::{CATALOG_FRESH_FOR, CatalogCache};
pub use clone::{ORPHAN_AFTER, with_clone};
pub use delivery::{Delivered, Delivery};
pub use file_sources::FileSources;
pub use floor::{AddressKey, HeldFloor};
pub use fs_signing_openpgp::{KeyError, OPENPGP_CATALOG, OpenPgpCatalog, TrustedKeys};
pub use git::{GitDelivery, KeptDelivery, clone_catalog};
pub use limits::{Bytes, CloneLimits};
pub use list::SourceList;
pub use memory::{FileSerials, MemoryError, Remembered, SerialMemory};
pub use reader::{Accepted, CatalogReader, DEFAULT_MAX_BYTES, Expiry, ReadRefusal};
pub use screenshot::{Withheld, showable};
pub use source::{
    DefaultRepository, SourceError, SourceRepository, default_fault, default_repositories,
    default_sources, pinned_key, reference_id, reference_source, reference_url,
};
pub use trust_tuf::{TUF, Tuf};
pub use trusts::{StandardTrust, standard_trust};
