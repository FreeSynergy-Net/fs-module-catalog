//! The one build of the module, for the service binary and for a program that links it in.
//!
//! Pattern: Factory Method over the shell's start value (`fs_rpc::Start`).

use std::io;
use std::sync::Arc;

use fs_objects::{OpenOptions, TursoStore};
use fs_rpc::handled::Handled;
use fs_rpc::{Guarded, Start};
use fs_types::PersonRef;

use crate::core::CatalogCore;
use crate::reading::SignedReading;
use crate::records::Records;

/// The parts over the store in `data` (a checked folder).
pub(crate) async fn parts(
    data: &std::path::Path,
    owner: &PersonRef,
    underway: fs_rpc::Underway,
) -> io::Result<CatalogCore> {
    let options = OpenOptions::default().with_owner(owner.clone());
    let store = TursoStore::open_with(data.join("catalog.db"), options)
        .await
        .map_err(|e| io::Error::other(e.to_string()))?;
    Ok(CatalogCore::new(
        Records::new(Arc::new(store)),
        Arc::new(SignedReading::new(data)),
        owner.clone(),
        underway,
    ))
}

/// The module behind its door. Without an owner there is none.
///
/// # Errors
/// No owner, an unsafe data folder, or a store that does not open.
pub async fn build(start: &Start) -> io::Result<Guarded<Handled<CatalogCore>>> {
    let door_ports = start.ports()?;
    let owner = start
        .owner()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no owner"))?;
    let data = fs_rpc::prepare_data_dir(start.data())?;
    let parts = parts(&data, owner, start.underway()).await?;
    let core = Handled::new(parts).map_err(|r| io::Error::other(r.detail))?;
    Ok(Guarded::new(core, door_ports))
}
