//! The program `fs-catalog-service`. All of it is in the library and in the shell of every module service.
//!
//! Pattern: Facade - one call, with the owner source of the module person.

use std::process::ExitCode;

use fs_catalog_service::CatalogModule;
use fs_kernel_service_shell::{Words, serve};
use fs_person_service::installation_owner;

fn main() -> ExitCode {
    let running = std::env::current_exe().unwrap_or_default();
    serve(
        &CatalogModule,
        Words::from_env(),
        &installation_owner(&running),
        &mut std::io::stderr(),
    )
}
