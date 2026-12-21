//! `fs-catalog-service`: the module catalog behind the module kit. Its ONE responsibility: the sources and the entries
//! of the catalogs as forms, the offers of the accepted catalogs for a neighbour module, the commands `source.add`, `source.enable`, `source.remove`, `source.refresh`,
//! and the person's choice to have the sources read by itself (`schedule.set`, `schedule.off`, off until answered).
//!
//! Every command is for a person only (`human_only` in `catalog/commands.json`, enforced by the door) and only for the
//! owner (`OwnerOnly`). Reading a catalog is the ONE flow of `fs-module-catalog`; nothing here believes a file.
//!
//! Not here: trust and fetching (`fs-module-catalog`), the file format (`fs-catalog-appstream`), installing.
//!
//! Pattern: Facade - this file only declares modules and re-exports.
#![deny(missing_docs)]
#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

mod answering;
mod auto_read;
mod build;
mod core;
mod declared;
mod description;
mod handlers;
mod held;
mod ids;
mod listing;
#[cfg(feature = "maker")]
mod maker;
mod offers;
mod once;
mod pages;
mod readers;
mod reading;
mod records;
mod refresh;
mod restore;
mod schedule;
mod schedule_commands;
mod schedule_view;
mod search;
mod source_state;
mod start;
mod states;
mod types;
mod version;

pub use auto_read::AutoRead;
pub use build::{build, door};
pub use core::CatalogCore;
pub use ids::CatalogKinds;
#[cfg(feature = "maker")]
pub use maker::{CatalogMaker, maker};
pub use reading::{ReadFailure, Reading, SignedReading};
pub use records::Records;
pub use source_state::Why;
pub use start::CatalogModule;
pub use types::type_registry;
