//! The module through its door, as a program that links it in holds it; and the packed catalog files.
//!
//! Pattern: Test double (the reading is a Fake; the store is the real one in a folder of the test).

use fs_catalog_service::type_registry;
use fs_kernel_module::{CommandKind, ModuleCatalog, declaration};

const COMMANDS: &str = include_str!("../../../catalog/commands.json");

#[test]
fn every_command_is_for_a_person_only_and_declared_completely() {
    let commands = ModuleCatalog::parse(COMMANDS)
        .expect("reads")
        .declared_commands(|_| CommandKind::Set);
    let declared = declaration(&commands).expect("complete");
    let mut keys: Vec<&str> = declared.keys().collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "schedule.off",
            "schedule.set",
            "source.add",
            "source.enable",
            "source.refresh",
            "source.remove"
        ]
    );
    let file: serde_json::Value = serde_json::from_str(COMMANDS).expect("json");
    for one in file["commands"].as_array().expect("a list") {
        assert_eq!(one["human_only"], true, "{}", one["capability"]);
    }
}

#[test]
fn the_packed_types_are_those_of_the_registry() {
    let packed = include_bytes!("../../../catalog/types.bin");
    let written = type_registry().catalog_file();
    if std::env::var_os("FS_WRITE_TYPES").is_some() {
        std::fs::write(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../catalog/types.bin"),
            &written,
        )
        .expect("written");
        return;
    }
    assert_eq!(packed.as_slice(), written.as_slice());
}
