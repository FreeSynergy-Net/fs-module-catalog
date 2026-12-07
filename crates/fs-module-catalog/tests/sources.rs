//! Tests of the file-backed source list.
use fs_kernel_catalogs::SourceId;
use fs_module_catalog::{
    AddressError, AddressPolicy, FileSources, REFERENCE_ID, SourceError, SourceRepository,
    StoreError,
};

fn reference() -> SourceId {
    SourceId(REFERENCE_ID.into())
}

#[test]
fn missing_file_gives_the_reference_source() {
    let dir = tempfile::tempdir().unwrap();
    let s = FileSources::load(&dir.path().join("sources.toml")).unwrap();
    assert_eq!(s.list().len(), 1);
    assert!(s.list()[0].reference && s.list()[0].enabled);
    assert_eq!(
        s.list()[0].url,
        "https://github.com/FreeSynergy-Net/Catalog"
    );
}

#[test]
fn changes_survive_save_and_load() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sources.toml");
    let mut s = FileSources::load(&path).unwrap();
    s.add("https://example.org/p.git", SourceId("mine".into()))
        .unwrap();
    s.set_enabled(&reference(), false).unwrap();
    s.save().unwrap();
    let again = FileSources::load(&path).unwrap();
    assert_eq!(again.list(), s.list());
    assert!(!again.list()[0].enabled);
}

#[test]
fn reference_deleted_from_the_file_comes_back_with_its_switch() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sources.toml");
    let mut s = FileSources::load(&path).unwrap();
    s.set_enabled(&reference(), false).unwrap();
    s.save().unwrap();
    // Someone removes the reference entry but leaves its disabled mark in place.
    std::fs::write(
        &path,
        "disabled = [\"freesynergy\"]\n\n[[source]]\nid = \"mine\"\nurl = \"https://example.org/u\"\n",
    )
    .unwrap();
    let again = FileSources::load(&path).unwrap();
    assert_eq!(again.list()[0].id, reference());
    assert!(!again.list()[0].enabled);
    // Someone empties the file: the reference is back, enabled.
    std::fs::write(&path, "").unwrap();
    let empty = FileSources::load(&path).unwrap();
    assert!(empty.list()[0].reference && empty.list()[0].enabled);
}

#[test]
fn reference_cannot_be_removed_and_cannot_be_faked() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sources.toml");
    let mut s = FileSources::load(&path).unwrap();
    assert_eq!(s.remove(&reference()), Err(SourceError::ReferenceSource));
    assert_eq!(s.add("evil", reference()), Err(SourceError::Duplicate));
    // A file entry with the reference id cannot change the built-in URL or become a second one: the file is refused.
    std::fs::write(
        &path,
        "[[source]]\nid = \"freesynergy\"\nurl = \"https://evil.example\"\n",
    )
    .unwrap();
    assert_eq!(
        refused(&path),
        ("freesynergy".into(), SourceError::Duplicate)
    );
}

fn refused(path: &std::path::Path) -> (String, SourceError) {
    match FileSources::load(path) {
        Err(StoreError::Entry { id, why }) => (id, why),
        other => panic!("not refused: {other:?}"),
    }
}

fn scheme(name: &str) -> SourceError {
    SourceError::Address(AddressError::Scheme(name.into()))
}

#[test]
fn add_takes_neither_other_schemes_nor_a_second_spelling() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sources.toml");
    let mut s = FileSources::load(&path).unwrap();
    let other = || SourceId("other".into());
    for (url, name) in [
        ("file:///srv/c", "file"),
        ("ssh://git@example.org/c", "ssh"),
        ("http://example.org/c", "http"),
        ("ext::sh -c id", "ext"),
    ] {
        assert_eq!(s.add(url, other()), Err(scheme(name)));
    }
    assert_eq!(
        s.add("/srv/c", other()),
        Err(SourceError::Address(AddressError::NotAnAddress))
    );
    for url in [
        "https://github.com/FreeSynergy-Net/Catalog.git",
        "https://GITHUB.com/freesynergy-net/catalog/",
    ] {
        assert_eq!(s.add(url, other()), Err(SourceError::Duplicate), "{url}");
    }
    assert_eq!(s.list().len(), 1);
}

#[test]
fn a_file_with_a_forbidden_or_repeated_entry_is_refused_by_name() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sources.toml");
    let entry = |id: &str, url: &str| format!("[[source]]\nid = \"{id}\"\nurl = \"{url}\"\n");
    let good = entry("a", "https://example.org/c");
    // A switched off entry is no exception.
    let off = format!("disabled = [\"b\"]\n{good}{}", entry("b", "file:///srv/c"));
    std::fs::write(&path, &off).unwrap();
    assert_eq!(refused(&path), ("b".into(), scheme("file")));
    // The setting allows it, and keeps the switch.
    let allowed = FileSources::load_with(&path, AddressPolicy::default().allowing("file")).unwrap();
    assert_eq!(allowed.list().len(), 3);
    assert!(!allowed.list()[2].enabled);
    for second in [
        entry("a", "https://example.org/d"),
        entry("b", "https://EXAMPLE.org/c.git/"),
    ] {
        std::fs::write(&path, format!("{good}{second}")).unwrap();
        assert_eq!(refused(&path).1, SourceError::Duplicate);
    }
    // The file is left as it was.
    assert!(std::fs::read_to_string(&path).unwrap().starts_with(&good));
}

#[test]
fn broken_file_is_an_error_not_a_silent_reset() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sources.toml");
    std::fs::write(&path, "[[source]\n").unwrap();
    assert!(FileSources::load(&path).is_err());
}
