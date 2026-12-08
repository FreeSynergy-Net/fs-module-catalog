//! What the module tells the shell of every module service about its start.
//!
//! Pattern: Factory Method (`DoorStart::doors`) over the one [`build`](crate::build): the doors are the same ones a
//! linked program gets, with the ports of the start value (its clock and stop).

use std::io;

use fs_kernel_service_shell::{About, DoorStart, ModuleName, ModuleService};
use fs_rpc::handled::Handled;
use fs_rpc::{Guarded, ServerIdentity, Start};

use crate::core::CatalogCore;

/// The module catalog as a service. It has no sample and never starts without an owner.
#[derive(Clone, Copy, Debug, Default)]
pub struct CatalogModule;

impl ModuleService for CatalogModule {
    fn module(&self) -> ModuleName {
        ModuleName::new("catalog")
    }

    fn identity(&self) -> ServerIdentity {
        ServerIdentity::new("fs-catalog-service", env!("CARGO_PKG_VERSION"))
    }

    fn about(&self) -> About {
        About("Serves the catalog sources and their entries.")
    }
}

impl DoorStart for CatalogModule {
    type Doors = Guarded<Handled<CatalogCore>>;

    async fn doors(&self, start: &Start) -> io::Result<Self::Doors> {
        crate::build(start).await
    }
}
