//! A clone is held to its limits: too large, too slow and a server that never answers.
#![cfg(unix)]
use std::fs;
use std::net::TcpListener;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use fs_kernel_catalogs::{Source, SourceId};
use fs_module_catalog::{AddressPolicy, Bytes, CloneLimits, Delivery, GitDelivery};

fn deliver(root: &Path, url: String, limits: CloneLimits) -> Result<(), String> {
    let source = Source {
        id: SourceId("t".to_owned()),
        url,
        enabled: true,
        reference: false,
    };
    GitDelivery::new(root)
        .with_policy(AddressPolicy::default().allowing("file").allowing("http"))
        .with_catalog("fake", "catalog.xml")
        .with_limits(limits)
        .deliver(&source, "fake", 1024, &mut |_| {})
}

/// A repository whose files do not compress well, 256 KiB of them.
fn repository(dir: &Path) -> String {
    fs::create_dir(dir).unwrap();
    let mut state = 1_u64;
    let noise: Vec<u8> = (0..256 * 1024)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            state.to_le_bytes()[7]
        })
        .collect();
    fs::write(dir.join("catalog.xml"), "<components/>").unwrap();
    fs::write(dir.join("noise.bin"), noise).unwrap();
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["add", "."],
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-qm",
            "c",
        ],
    ] {
        let git = Command::new("git").args(args).current_dir(dir).status();
        assert!(git.unwrap().success());
    }
    format!("file://{}", dir.display())
}

/// No clone is left in place or half in place.
fn nothing_kept(root: &Path) -> bool {
    fs::read_dir(root.join("sources"))
        .unwrap()
        .flatten()
        .all(|e| e.file_name() == ".lock")
}

#[test]
fn a_clone_over_the_cap_is_refused_and_not_kept() {
    let tmp = tempfile::tempdir().unwrap();
    let url = repository(&tmp.path().join("src"));
    let root = tmp.path().join("root");
    let small = CloneLimits {
        cap: Bytes(64 * 1024),
        ..CloneLimits::default()
    };
    let why = deliver(&root, url.clone(), small).unwrap_err();
    assert!(why.contains("larger than"), "{why}");
    assert!(nothing_kept(&root));
    deliver(&root, url, CloneLimits::default()).unwrap();
}

#[test]
fn a_server_that_never_answers_ends_at_the_deadline() {
    let tmp = tempfile::tempdir().unwrap();
    // Connections are taken by the system and never answered.
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/c.git", silent.local_addr().unwrap());
    let short = CloneLimits {
        deadline: Duration::from_secs(1),
        ..CloneLimits::default()
    };
    let start = Instant::now();
    let why = deliver(tmp.path(), url, short).unwrap_err();
    assert!(why.contains("longer than"), "{why}");
    assert!(start.elapsed() < Duration::from_secs(10));
}
