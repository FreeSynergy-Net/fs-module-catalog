//! The module stays up while it waits for its owner ("me") and is its own door after it (the rows NS1-NS11).
//!
//! Pattern: Template Method (`fs_kernel_service_shell::kit::late_rows` runs the rows against the module's real start).

use fs_catalog_service::CatalogModule;
use fs_kernel_service_shell::kit::{OwnHello, late_rows};

#[test]
fn the_module_waits_for_its_owner_and_opens_after_it() {
    late_rows(
        CatalogModule,
        &["offer@1.0.0", "rows@1.0.0", "single-record@1.2.0"],
        &[
            "source.add",
            "source.enable",
            "source.remove",
            "source.refresh",
        ],
        OwnHello {
            level: 2,
            provider: "catalog",
        },
    );
}
