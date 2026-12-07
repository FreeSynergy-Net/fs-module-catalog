//! The Git settings of the machine must not turn an admitted address into another transport.
#![cfg(unix)]
use std::process::Command;

use fs_module_catalog::{AddressPolicy, clone_catalog};

/// The child of the test below: does nothing unless the parent asked.
#[test]
fn child_clone() {
    let Some(dest) = std::env::var_os("FS_CAT_REWRITE_DEST") else {
        return;
    };
    let address = AddressPolicy::default()
        .admit("https://example.invalid/c")
        .unwrap();
    let err = clone_catalog(&address, dest.as_ref()).unwrap_err();
    assert!(err.contains("another scheme"), "{err}");
}

#[test]
fn a_rewrite_to_another_scheme_is_refused() {
    let home = tempfile::tempdir().unwrap();
    std::fs::write(
        home.path().join(".gitconfig"),
        "[url \"ssh://elsewhere.invalid/\"]\n\tinsteadOf = https://example.invalid/\n",
    )
    .unwrap();
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child_clone", "--nocapture"])
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join("xdg"))
        .env_remove("GIT_CONFIG_GLOBAL")
        .env("FS_CAT_REWRITE_DEST", home.path().join("clone"))
        .status()
        .unwrap();
    assert!(status.success());
}
