//! The installed `catalog/commands.json` says the version of the package: the packager copies the file as it is and the host
//! compares `at_least` against it.
//!
//! Pattern: Contract test - the file is the declaration, the package version of cargo is the truth it has to repeat.

#[test]
fn the_catalog_says_the_package_version() {
    let file: serde_json::Value =
        serde_json::from_str(include_str!("../../../catalog/commands.json")).unwrap();
    assert_eq!(file["version"], env!("CARGO_PKG_VERSION"));
}
