//! The program `fs-catalog-service`. All of it is in the library and in the shell of every module service.
//!
//! Pattern: Facade - one call, with the owner source of the module person. The service stays up while it waits for its owner.

use std::process::ExitCode;

use fs_catalog_service::CatalogModule;
use fs_kernel_service_shell::{Words, serve_late};
use fs_person_service::installation_owner_late;

fn main() -> ExitCode {
    let running = std::env::current_exe().unwrap_or_default();
    serve_late(
        CatalogModule,
        Words::from_env(),
        installation_owner_late(&running),
        std::io::stderr(),
    )
}
