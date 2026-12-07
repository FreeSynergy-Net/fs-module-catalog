//! The rule "may it be shown".

use fs_kernel_catalogs::software::Screenshot;
use fs_kernel_signing::Digest;
use fs_module_catalog::{Withheld, showable};

#[test]
fn a_screenshot_needs_https_a_hash_and_a_licence() {
    let hash = Digest::parse(&"a".repeat(64)).unwrap();
    let mut shot = Screenshot::new("http://example.org/a.png");
    shot.digest = Some(hash.clone());
    shot.licence = Some("CC0-1.0".to_owned());
    assert_eq!(showable(&shot), Err(Withheld::NotHttps));
    shot.url = "https://example.org/a.png".to_owned();
    assert_eq!(showable(&shot), Ok(&hash));
    shot.licence = Some(" ".to_owned());
    assert_eq!(showable(&shot), Err(Withheld::NoLicence));
    shot.licence = None;
    assert_eq!(showable(&shot), Err(Withheld::NoLicence));
    shot.digest = None;
    assert_eq!(showable(&shot), Err(Withheld::NoHash));
}
