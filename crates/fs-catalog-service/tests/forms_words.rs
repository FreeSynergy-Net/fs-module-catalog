//! Every field type word of the installed `catalog/forms.json` is a word the starter reads (`Basic::name()`). A word outside the
//! list makes the host refuse the whole file and report the module as down (0.2.0 shipped `flag`; the word is `bool`).
//!
//! Pattern: Contract test - the file is the declaration, the closed word list of the contract is the truth it has to repeat.

const KNOWN: [&str; 12] = [
    "text",
    "email",
    "phone",
    "number",
    "bool",
    "date",
    "datetime",
    "choice",
    "reference",
    "keywords",
    "link",
    "image",
];

#[test]
fn every_field_type_word_of_the_forms_is_known() {
    let forms: serde_json::Value =
        serde_json::from_str(include_str!("../../../catalog/forms.json")).unwrap();
    let mut seen = 0;
    for form in forms.as_array().expect("forms.json is a list of forms") {
        for (field, word) in form["fields"].as_object().expect("a form names its fields") {
            let word = word.as_str().expect("a field type is a word");
            assert!(
                KNOWN.contains(&word),
                "field `{field}` has the unknown type word `{word}`"
            );
            seen += 1;
        }
    }
    assert!(
        seen > 0,
        "no field read: the test would pass on an empty file"
    );
}

/// The tiles fill the shared form of the contract (`forms.txt`): only its channels, all the required ones, arts that fit.
#[test]
fn the_tiles_fill_the_shared_form() {
    let forms: serde_json::Value =
        serde_json::from_str(include_str!("../../../catalog/forms.json")).unwrap();
    let all = forms.as_array().expect("a list");
    let tiles = all.iter().find(|f| f["name"] == "tiles").expect("tiles");
    let key = format!("tiles@{}", tiles["version"].as_str().unwrap());
    let contract = fs_interfaces::forms::find_key(&key).expect("a form of the contract");
    let map = tiles["map"].as_object().unwrap();
    for channel in contract.required() {
        assert!(map.contains_key(&channel.name), "{}", channel.name);
    }
    for (name, mapped) in map {
        let channel = contract.channel(name).expect("a channel of the contract");
        if name == "items" {
            continue;
        }
        let fields: Vec<&str> = mapped.as_array().map_or_else(
            || vec![mapped.as_str().unwrap()],
            |list| list.iter().map(|f| f.as_str().unwrap()).collect(),
        );
        assert!(channel.count.allows(fields.len()), "{name}");
        for field in fields {
            let word = tiles["fields"][field].as_str().expect("a named field");
            // The arts name the basic types as the types crate writes them; a form file writes them small.
            let mut basics = channel.arts.iter().flat_map(|a| a.allowed_basics());
            assert!(
                basics.any(|b| b.eq_ignore_ascii_case(word)),
                "{name}: {word}"
            );
        }
    }
}
