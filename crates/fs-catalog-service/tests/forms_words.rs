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
