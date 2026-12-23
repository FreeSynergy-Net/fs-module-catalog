//! The one build of the module, for the service binary and for a program that links it in.
//!
//! Pattern: Factory Method over the shell's start value (`fs_rpc::Start`).

use std::io;
use std::sync::Arc;

use fs_kernel_types::PersonRef;
use fs_objects::{OpenOptions, TursoStore};
use fs_rpc::handled::Handled;
use fs_rpc::{Guarded, NeighbourRead, NoPermits, Ports, Start};

use crate::core::CatalogCore;
use crate::ids::CatalogKinds;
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
    let auto = parts.auto_read();
    let door = door(parts, door_ports).await?;
    // After the door: what was kept is read back first. The door and this loop share the `LocalSet`.
    tokio::task::spawn_local(auto.run(start.stop()));
    Ok(door)
}

/// The door over `core`: what is kept is read back first, and the published kinds are offered to the neighbours a
/// composition root links to it (`Made::readable`), to the readers the data names (`data/readers.toml`, `Made::readers`).
///
/// # Errors
/// A source list that cannot be read, or a declaration the door does not take.
pub async fn door(core: CatalogCore, ports: Ports) -> io::Result<Guarded<Handled<CatalogCore>>> {
    core.shelf
        .restore()
        .await
        .map_err(|r| io::Error::other(r.detail().to_owned()))?;
    let core = Handled::new(core).map_err(|r| io::Error::other(r.detail().to_owned()))?;
    let ports = ports.with_permits(NeighbourRead(NoPermits));
    // The list comes AFTER `publishes`: in fs-rpc 0.6.6 `publishes` starts a fresh list (nobody).
    let readers = crate::readers::default_readers()?;
    Ok(Guarded::new(core, ports)
        .publishes(crate::core::published(), CatalogKinds)
        .readable_by(readers))
}
