//! The types of the module.
//!
//! Pattern: Registry (`TypeRegistry`), written to `catalog/types.bin` by its own `catalog_file`.

use fs_kernel_catalogs::software::{OFFER_KIND, OfferField};
use fs_kernel_types::{BasicType, FieldDescription, TypeDescription, TypeRegistry};

use crate::ids::{DECLARED_KIND, SCHEDULE_KIND};
use crate::schedule::{Limits, STATES as STATES_OF_CHOICE};
use crate::source_state::{STATES, Why};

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

/// The two choices of a source that say whether and why it is (not) read.
fn with_read_state(source: TypeDescription) -> TypeDescription {
    let choice = |name: &str, keys: &[&str]| {
        FieldDescription::new(name, BasicType::Choice)
            .label(&format!("catalog.{name}"))
            .choices(keys)
            .read_only()
    };
    let whys = Why::ALL.map(Why::word);
    source
        .field(choice("reading", &STATES))
        .field(choice("why", &whys))
        .field(choice("reader", &["person", "schedule"]))
        .field(next())
}

/// When the next automatic read is.
fn next() -> FieldDescription {
    FieldDescription::new("next", BasicType::DateTime)
        .label("catalog.next")
        .read_only()
}

/// The person's choice of the automatic read.
fn schedule() -> TypeDescription {
    let choice = |name: &str, keys: &[&str]| {
        FieldDescription::new(name, BasicType::Choice)
            .label(&format!("catalog.{name}"))
            .choices(keys)
            .read_only()
    };
    let limits = Limits::built_in();
    TypeDescription::new(SCHEDULE_KIND, "catalog", "JSCalendar", "catalog")
        .field(choice("state", &STATES_OF_CHOICE))
        .field(choice("frequency", &limits.frequencies()))
        .field(
            FieldDescription::new("interval", BasicType::Integer)
                .label("catalog.interval")
                .read_only(),
        )
        .field(next())
}

/// The name of a field of a type for a channel of the form: a type takes no `-` there, its label keeps it.
fn field_name(channel: &str) -> String {
    let mut words = channel.split('-');
    let mut name = words.next().unwrap_or_default().to_owned();
    for word in words {
        let mut letters = word.chars();
        name.extend(letters.next().map(|c| c.to_ascii_uppercase()));
        name.push_str(letters.as_str());
    }
    name
}

/// The field that names the package of an offer for the install command: a typed reference to the type `Package`
/// of the module that owns packages (the host joins the two; this module does not know it), value = the offer's name.
pub(crate) const PACKAGE_FIELD: &str = "package";
/// The type `PACKAGE_FIELD` points at (the contract type of the packages module).
pub(crate) const PACKAGE_TYPE: &str = "Package";

/// One record of an offer: its fields are the contract's channels, so they are named once.
fn offer() -> TypeDescription {
    let numbers = [
        OfferField::SERIAL,
        OfferField::SIZE,
        OfferField::INSTALLED_SIZE,
    ];
    let typed = OfferField::ALL.iter().fold(
        TypeDescription::new(OFFER_KIND, "catalog", "AppStream", "catalog"),
        |described, &field| {
            let basic = if field == OfferField::PARENT {
                BasicType::Reference
            } else if numbers.contains(&field) {
                BasicType::Integer
            } else {
                BasicType::Text
            };
            described.field(
                FieldDescription::new(&field_name(field.as_str()), basic)
                    .label(&format!("catalog.{}", field.as_str()))
                    .read_only(),
            )
        },
    );
    typed.field(package())
}

/// One record of what a package declares (`declared@1.0.0`): what the package CLAIMS, never a check.
fn declared() -> TypeDescription {
    let text = |name: &str, basic: BasicType| {
        FieldDescription::new(name, basic)
            .label(&format!("catalog.{name}"))
            .read_only()
    };
    TypeDescription::new(DECLARED_KIND, "catalog", "AppStream", "catalog.declared")
        .field(text("parent", BasicType::Reference))
        .field(text("part", BasicType::Text))
        .field(text("name", BasicType::Text))
        .field(text("basic", BasicType::Text))
}

/// The reference to the package, on an offer and on the entry of an offer.
fn package() -> FieldDescription {
    FieldDescription::new(PACKAGE_FIELD, BasicType::Reference)
        .target(PACKAGE_TYPE)
        .label("catalog.package")
        .read_only()
}

/// The types `CatalogSource`, `CatalogEntry`, `SoftwareOffer`, `SoftwareDeclared` and `CatalogSchedule`.
///
/// # Panics
/// Never: the names are constants and different.
#[must_use]
pub fn type_registry() -> TypeRegistry {
    let mut all = TypeRegistry::new();
    for one in [
        with_read_state(described(
            "CatalogSource",
            "ActivityStreams 2.0",
            &[
                ("label", BasicType::Text),
                ("url", BasicType::Text),
                ("state", BasicType::Flag),
                ("reference", BasicType::Flag),
            ],
        )),
        described(
            "CatalogEntry",
            "AppStream",
            &[
                ("label", BasicType::Text),
                ("summary", BasicType::Text),
                ("description", BasicType::MultilineText),
                ("version", BasicType::Text),
                ("source", BasicType::Text),
            ],
        )
        .field(package()),
        offer(),
        declared(),
        schedule(),
    ] {
        all.add(one).expect("different types");
    }
    all
}
