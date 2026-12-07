//! The Git delivery against a local repository (the clone test moved from the engine).
#![cfg(unix)]
use std::fs;
use std::process::Command;

use fs_module_catalog::{AddressPolicy, Delivery, GitDelivery, reference_source};

#[test]
fn the_catalog_and_its_proof_are_delivered_from_a_local_git_repo() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    fs::create_dir(&src).unwrap();
    fs::write(src.join("catalog.xml"), "<components/>").unwrap();
    fs::write(src.join("catalog.xml.asc"), "sig").unwrap();
    std::os::unix::fs::symlink("/etc/hostname", src.join("link.xml")).unwrap();
    let git = |args: &[&str]| {
        assert!(
            Command::new("git")
                .args(args)
                .current_dir(&src)
                .status()
                .unwrap()
                .success()
        );
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "."]);
    git(&[
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@t",
        "commit",
        "-qm",
        "c",
    ]);
    let mut source = reference_source();
    source.url = format!("file://{}", src.display());
    let strict = GitDelivery::new(&tmp.path().join("strict")).with_catalog("fake", "catalog.xml");
    let delivery = GitDelivery::new(&tmp.path().join("root"))
        .with_policy(AddressPolicy::default().allowing("file"))
        .with_catalog("fake", "catalog.xml")
        .with_catalog("link", "link.xml")
        .with_catalog("none", "none.xml")
        .with_proof("one", "catalog.xml.asc")
        .with_proof("two", "absent");
    let got = delivery.deliver(&source, "fake", 1024).unwrap();
    assert_eq!(got.file, b"<components/>");
    assert_eq!(got.proofs.len(), 1);
    assert_eq!(got.proofs["one"], b"sig");
    // Without the setting nothing is cloned, however the source came to be.
    let err = strict.deliver(&source, "fake", 1024).unwrap_err();
    assert!(err.contains("not allowed"), "{err}");
    assert!(!tmp.path().join("strict").exists());
    // Never more than one byte over the limit, never through a link, and a missing catalog is an error.
    assert_eq!(delivery.deliver(&source, "fake", 3).unwrap().file.len(), 4);
    assert!(delivery.deliver(&source, "link", 1024).is_err());
    assert!(delivery.deliver(&source, "none", 1024).is_err());
    assert!(delivery.deliver(&source, "unnamed", 1024).is_err());
}
