//! Who may read what the catalog publishes: the list the catalog keeps, as data.
//!
//! Pattern: Allow List (`fs_rpc::ReaderList`) read from a named data default (`data/readers.toml`); the logic only
//! parses it. Nothing here names a reader.

use std::io;

use fs_rpc::ReaderList;

/// The default list, shipped as data.
const DEFAULT: &str = include_str!("../data/readers.toml");

/// The readers of the default list.
///
/// # Errors
/// The data is no list of provider names (a bad name refuses the whole list, never a silently smaller one).
pub(crate) fn default_readers() -> io::Result<ReaderList> {
    readers_of(DEFAULT)
}

/// The list in `text` (TOML: `readers = ["name", ...]`).
pub(crate) fn readers_of(text: &str) -> io::Result<ReaderList> {
    let bad =
        |why: &str| io::Error::new(io::ErrorKind::InvalidData, format!("readers list: {why}"));
    let table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| bad(&e.to_string()))?;
    if let Some(key) = table.keys().find(|k| k.as_str() != "readers") {
        return Err(bad(&format!("unknown key `{key}`")));
    }
    let names = table
        .get("readers")
        .and_then(toml::Value::as_array)
        .ok_or_else(|| bad("no `readers` array"))?;
    let names = names
        .iter()
        .map(|n| n.as_str().ok_or_else(|| bad("a reader is no text")))
        .collect::<io::Result<Vec<_>>>()?;
    ReaderList::parse(names).map_err(|e| bad(&format!("{e:?}")))
}

#[cfg(test)]
mod tests {
    use fs_kernel_types::{CheckedName as _, ProviderName};

    use super::*;

    fn name(text: &str) -> ProviderName {
        ProviderName::parse(text).expect("a provider name")
    }

    #[test]
    fn the_default_lists_the_packages_module_and_nobody_else() {
        let list = default_readers().unwrap();
        assert!(list.allows(&name("packages")));
        assert!(!list.allows(&name("group")));
        assert_eq!(list.iter().count(), 1);
    }

    #[test]
    fn an_empty_list_is_nobody() {
        let list = readers_of("readers = []").unwrap();
        assert!(list.is_empty());
        assert!(!list.allows(&name("packages")));
    }

    #[test]
    fn a_bad_list_is_refused_whole() {
        for text in [
            "",
            "readers = 3",
            "readers = [\"packages\", \"not a name\"]",
            "readers = []\nextra = 1",
            "reader = [\"packages\"]",
            "readers = [1]",
            "x =",
        ] {
            assert!(readers_of(text).is_err(), "{text}");
        }
    }
}
