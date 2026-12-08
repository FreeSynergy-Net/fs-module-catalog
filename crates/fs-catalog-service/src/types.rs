//! The types of the module.
//!
//! Pattern: Registry (`TypeRegistry`), written to `data/types.bin` by its own `catalog_file`.

use fs_types::{BasicType, FieldDescription, TypeDescription, TypeRegistry};

fn described(name: &str, standard: &str, fields: &[(&str, BasicType)]) -> TypeDescription {
    fields.iter().fold(
        TypeDescription::new(name, "catalog", standard, "catalog"),
        |t, (field, basic)| {
            t.field(
                FieldDescription::new(field, *basic)
                    .label(&format!("catalog.{field}"))
                    .read_only(),
            )
        },
    )
}

/// The types `CatalogSource` and `CatalogEntry`.
///
/// # Panics
/// Never: the names are constants and different.
#[must_use]
pub fn type_registry() -> TypeRegistry {
    let mut all = TypeRegistry::new();
    for one in [
        described(
            "CatalogSource",
            "ActivityStreams 2.0",
            &[("label", BasicType::Text), ("url", BasicType::Text)],
        ),
        described(
            "CatalogEntry",
            "AppStream",
            &[
                ("label", BasicType::Text),
                ("summary", BasicType::Text),
                ("version", BasicType::Text),
                ("source", BasicType::Text),
            ],
        ),
    ] {
        all.add(one).expect("two different types");
    }
    all
}
