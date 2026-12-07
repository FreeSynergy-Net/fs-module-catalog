//! The memory of serials under many spellings of one address, and what an older memory holds.
use fs_kernel_catalogs::{Seen, TrustRefusal};
use fs_kernel_signing::Digest;
use fs_module_catalog::{FileSerials, MemoryError, REFERENCE_URL, SerialMemory};

fn digest(c: char) -> Digest {
    Digest::parse(&c.to_string().repeat(64)).unwrap()
}

fn seen(serial: u64, c: char) -> Seen {
    Seen {
        serial,
        digest: digest(c),
    }
}

#[test]
fn another_spelling_does_not_lose_the_floor() {
    let dir = tempfile::tempdir().unwrap();
    let memory = FileSerials::new(&dir.path().join("serials.toml"));
    memory.remember(REFERENCE_URL, &seen(7, 'a')).unwrap();
    for url in [
        "https://github.com/FreeSynergy-Net/Catalog.git",
        "https://GitHub.com/freesynergy-net/catalog/",
    ] {
        assert_eq!(memory.remembered(url).unwrap().unwrap().serial, 7, "{url}");
        assert!(matches!(
            memory.remember(url, &seen(6, 'a')),
            Err(MemoryError::Refused(TrustRefusal::Rollback {
                seen: 7,
                got: 6
            }))
        ));
        assert!(matches!(
            memory.remember(url, &seen(7, 'b')),
            Err(MemoryError::Refused(TrustRefusal::Forked { serial: 7 }))
        ));
    }
}

#[test]
fn entries_written_under_the_raw_text_still_hold() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("serials.toml");
    // The old file: raw texts as keys, some of one repository, some without a hash.
    std::fs::write(
        &path,
        "\"https://github.com/FreeSynergy-Net/Catalog\" = 4\n\
         \"https://github.com/FreeSynergy-Net/Catalog.git\" = 9\n\
         \"git@example.org:org/repo.git\" = 3\n\
         \"/srv/catalog\" = 2\n",
    )
    .unwrap();
    let memory = FileSerials::new(&path);
    let floor = |url: &str| memory.remembered(url).unwrap().map(|r| r.serial);
    assert_eq!(floor(REFERENCE_URL), Some(9));
    assert_eq!(floor("ssh://git@example.org/org/repo"), Some(3));
    assert_eq!(floor("file:///srv/catalog"), Some(2));
    memory.remember(REFERENCE_URL, &seen(10, 'a')).unwrap();
    // Folded into one entry; the others are untouched.
    assert_eq!(
        floor("https://github.com/FreeSynergy-Net/Catalog.git"),
        Some(10)
    );
    assert_eq!(floor("ssh://git@example.org/org/repo"), Some(3));
    assert_eq!(floor("file:///srv/catalog"), Some(2));
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(text.to_lowercase().matches("freesynergy-net").count(), 1);
}

#[test]
fn two_files_remembered_for_one_serial_are_an_error_not_a_choice() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("serials.toml");
    let entry = |url: &str, c: char| {
        format!(
            "[\"{url}\"]\nserial = 5\ndigest = \"{}\"\n",
            digest(c).as_str()
        )
    };
    let text = entry("https://example.org/c", 'a') + &entry("https://example.org/c.git", 'b');
    std::fs::write(&path, &text).unwrap();
    let memory = FileSerials::new(&path);
    assert!(memory.remembered("https://example.org/c").is_err());
    assert!(
        memory
            .remember("https://example.org/c", &seen(8, 'c'))
            .is_err()
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
}
