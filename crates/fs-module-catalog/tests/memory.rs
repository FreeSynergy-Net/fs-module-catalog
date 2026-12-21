//! The memory of serials under many spellings of one address, and what an older memory holds.
use fs_kernel_catalogs::{Seen, TrustRefusal};
use fs_kernel_signing::Digest;
use fs_module_catalog::{FileSerials, MemoryError, SerialMemory, reference_url};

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
    memory.remember(&reference_url(), &seen(7, 'a')).unwrap();
    for url in [
        "https://github.com/FreeSynergy-Net/Catalog.git",
        "https://GitHub.com/freesynergy-net/catalog/",
    ] {
        assert_eq!(
            memory.remembered(url).unwrap().seen.unwrap().serial,
            7,
            "{url}"
        );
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
fn a_serial_without_a_hash_is_a_note_and_never_a_floor() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("serials.toml");
    // The old file: raw texts as keys, serials without a hash.
    std::fs::write(
        &path,
        "\"https://github.com/FreeSynergy-Net/Catalog\" = 4\n\
         \"https://github.com/FreeSynergy-Net/Catalog.git\" = 9\n\
         \"git@example.org:org/repo.git\" = 3\n",
    )
    .unwrap();
    let memory = FileSerials::new(&path);
    let old = memory.remembered(&reference_url()).unwrap();
    assert_eq!((old.seen, old.unhashed), (None, Some(9)));
    // First contact: an older serial is taken, and the old records of this source are gone.
    memory.remember(&reference_url(), &seen(2, 'a')).unwrap();
    let now = memory.remembered(&reference_url()).unwrap();
    assert_eq!((now.seen, now.unhashed), (Some(seen(2, 'a')), None));
    // Another source keeps its record; it is written back as it was.
    let other = memory.remembered("ssh://git@example.org/org/repo").unwrap();
    assert_eq!((other.seen, other.unhashed), (None, Some(3)));
}

#[test]
fn a_record_with_a_hash_holds_next_to_one_without() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("serials.toml");
    let text = format!(
        "\"https://example.org/c.git\" = 9\n\
         [\"https://example.org/c\"]\nserial = 5\ndigest = \"{}\"\n",
        digest('a').as_str()
    );
    std::fs::write(&path, text).unwrap();
    let memory = FileSerials::new(&path);
    let found = memory.remembered("https://example.org/c").unwrap();
    assert_eq!((found.seen, found.unhashed), (Some(seen(5, 'a')), Some(9)));
    assert!(matches!(
        memory.remember("https://example.org/c", &seen(4, 'a')),
        Err(MemoryError::Refused(TrustRefusal::Rollback {
            seen: 5,
            got: 4
        }))
    ));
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
