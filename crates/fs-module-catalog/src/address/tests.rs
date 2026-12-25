//! Pattern: none (hostile and equal spellings of source addresses).

use super::*;

fn id(text: &str) -> String {
    AddressPolicy::default()
        .allowing("ssh")
        .admit(text)
        .unwrap()
        .identity()
        .to_owned()
}

#[test]
fn by_default_only_https_is_admitted() {
    let policy = AddressPolicy::default();
    for bad in [
        "http://example.org/c",
        "file:///etc",
        "ssh://git@example.org/c",
        "git://example.org/c",
        "ext::sh -c id",
        "ftp://example.org/c",
        "c:\\catalog",
        "host:org/repo",
    ] {
        assert!(
            matches!(policy.admit(bad), Err(AddressError::Scheme(_))),
            "{bad}"
        );
    }
    for bad in [
        "",
        "u",
        "/srv/catalog",
        "../catalog",
        "-oProxyCommand=id",
        "git@github.com:org/repo",
        "https://",
        "https://user:secret@example.org/c",
        "https://example.org/c?x=1",
        "https://example.org/c#x",
        "https://example.org/a%2F..%2Fb",
        "https://example.org/a%252e",
    ] {
        assert_eq!(policy.admit(bad), Err(AddressError::NotAnAddress), "{bad}");
    }
    assert!(policy.admit("HTTPS://example.org/c").is_ok());
    assert!(policy.allowing("FILE").admit("file:///srv/c").is_ok());
}

#[test]
fn spellings_of_one_repository_have_one_identity() {
    let one = id("https://github.com/FreeSynergy-Net/Catalog");
    for same in [
        "https://github.com/FreeSynergy-Net/Catalog.git",
        "https://github.com/FreeSynergy-Net/Catalog/",
        "https://github.com/FreeSynergy-Net/Catalog.git/",
        "https://github.com/FreeSynergy-Net/Catalog/.git",
        "https://GitHub.COM/freesynergy-net/CATALOG.GIT",
        "https://github.com./FreeSynergy-Net/Catalog",
        "https://www.github.com/FreeSynergy-Net/Catalog",
        "https://github.com:443//FreeSynergy-Net//Catalog",
        "https://github.com/FreeSynergy-Net/%43atalog",
        "https://github.com/x/../FreeSynergy-Net/Catalog",
        "https://someone@github.com/FreeSynergy-Net/Catalog",
        "ssh://git@GitHub.com:22/FreeSynergy-Net/Catalog.git",
        "git@github.com:FreeSynergy-Net/Catalog.git",
    ] {
        assert_eq!(identity_of(same), one, "{same}");
    }
    // The identity of an identity is itself: it is what the memory stores.
    for text in [
        one.as_str(),
        "https://example.org/a%20b.git.git",
        "file:///a/b",
    ] {
        assert_eq!(identity_of(&identity_of(text)), identity_of(text));
    }
    assert_eq!(identity_of("/srv/c.git"), identity_of("file:///srv/c"));
}

#[test]
fn different_repositories_stay_apart() {
    // Unknown servers may well tell names apart by case.
    assert_ne!(id("https://example.org/Cat"), id("https://example.org/cat"));
    assert_ne!(
        id("https://example.org/a"),
        id("https://example.org:8443/a")
    );
    assert_ne!(id("https://example.org/a"), id("https://example.net/a"));
    assert_ne!(id("https://example.org/a"), id("https://www.example.org/a"));
    assert_ne!(identity_of("file:///a"), identity_of("https://localhost/a"));
}

#[test]
fn a_backslash_in_the_path_is_a_slash_in_every_spelling_and_never_stays() {
    // `Url` reads a backslash as a separator in an `https` path (WHATWG), so what a client would fetch and what the floor remembers
    // are the same text; the address that is kept has no backslash left and cannot name a second repository.
    let policy = AddressPolicy::default();
    let plain = policy.admit("https://example.org/a/b").unwrap();
    for spelled in [
        "https://example.org/a\\b",
        "https://example.org/a%5Cb",
        "https://example.org/a%5cb",
    ] {
        let admitted = policy.admit(spelled).unwrap();
        assert_eq!(admitted.identity(), plain.identity(), "{spelled}");
        assert!(!admitted.location().contains('\\'), "{spelled}");
        assert!(!admitted.identity().contains('\\'), "{spelled}");
    }
    // The memory of an older version may hold the backslash in a file path; its identity has none either.
    assert!(!identity_of("file:///a\\b").contains('\\'));
}
