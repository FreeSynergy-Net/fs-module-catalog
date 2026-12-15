//! The Git delivery against a local repository (the clone test moved from the engine).
#![cfg(unix)]
use std::fs;
use std::process::Command;

use fs_kernel_catalogs::conformance::run_proofs;
use fs_kernel_catalogs::{FileName, ProofFault, Source};
use fs_module_catalog::{AddressPolicy, Delivery, GitDelivery, reference_source};

/// The catalog bytes a delivery hands over.
fn file_of(
    delivery: &GitDelivery,
    source: &Source,
    format: &str,
    max: usize,
) -> Result<Vec<u8>, String> {
    let mut file = None;
    delivery.deliver(source, format, max, &mut |d| file = Some(d.file))?;
    Ok(file.expect("handed over"))
}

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
        .with_catalog("path", "../catalog.xml");
    // Nothing is kept before the first read.
    let kept = delivery.clone().kept();
    assert!(kept.deliver(&source, "fake", 1024, &mut |_| {}).is_err());
    let name = |text: &str| FileName::parse(text).unwrap();
    let mut handed = false;
    delivery
        .deliver(&source, "fake", 1024, &mut |got| {
            handed = true;
            assert_eq!(got.file, b"<components/>");
            assert_eq!(got.name.as_str(), "catalog.xml");
            let report = run_proofs(
                got.proofs,
                (&name("catalog.xml.asc"), b"sig"),
                &name("absent"),
            );
            assert!(report.failures().is_empty(), "{:?}", report.failures());
            // A link of the source that points out of the clone is a fault, never the file behind it.
            let link = got.proofs.proof(&name("link.xml"), 1024);
            assert!(matches!(link, Err(ProofFault::Failed(_))), "{link:?}");
        })
        .unwrap();
    assert!(handed);
    // Without the setting nothing is cloned, however the source came to be.
    let err = file_of(&strict, &source, "fake", 1024).unwrap_err();
    assert!(err.contains("not allowed"), "{err}");
    assert!(!tmp.path().join("strict").exists());
    // Never more than one byte over the limit, never through a link, and a missing catalog is an error.
    assert_eq!(file_of(&delivery, &source, "fake", 3).unwrap().len(), 4);
    for format in ["link", "none", "path", "unnamed"] {
        assert!(
            file_of(&delivery, &source, format, 1024).is_err(),
            "{format}"
        );
    }
    // The kept clone answers without the origin.
    fs::remove_dir_all(&src).unwrap();
    let mut file = None;
    kept.deliver(&source, "fake", 1024, &mut |d| file = Some(d.file))
        .unwrap();
    assert_eq!(file.as_deref(), Some(&b"<components/>"[..]));
}
