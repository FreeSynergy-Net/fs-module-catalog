//! The field `source` of the entry rows, and who may be a reference source.
//!
//! Pattern: Test double (the Fake `Reading` of the fixtures) over the real module and door.

use fs_kernel_interfaces::module::{Page, PageQuery, RecordView, Refusal, Value};
use fs_kernel_interfaces::object::{Command, Dispatch};
use fs_kernel_types::contract_name::CommandKey;
use fs_kernel_types::{CheckedName as _, KindName};

use crate::fixtures::*;

#[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
async fn rows(link: &dyn Dispatch, form: &str, scope: &str) -> Result<Page, Refusal> {
    let mut query = PageQuery::default();
    form.clone_into(&mut query.form);
    scope.clone_into(&mut query.scope);
    link.page(&KindName::parse("CatalogSource").unwrap(), query)
        .await
}

fn value<'a>(record: &'a RecordView, path: &str) -> &'a str {
    let found = record.values.iter().find(|v| v.path == path);
    found.map_or("", |v| v.text.as_str())
}

#[test]
fn every_entry_row_names_its_source() {
    run(async |dir, fake| {
        let (own, _) = started(dir, fake.clone()).await;
        let own = own.as_ref();
        with_two(own, &fake).await;
        send(own, "source.refresh", &[]).await;
        for form in ["rows@1.0.0", "tiles@1.1.0"] {
            let all = rows(own, form, "").await.unwrap();
            let seen: Vec<(&str, &str)> = all
                .records
                .iter()
                .map(|r| (r.id.as_str(), value(r, "source")))
                .collect();
            assert_eq!(
                seen,
                [
                    ("entry:freesynergy/app", REFERENCE),
                    ("entry:other/app", OTHER),
                    ("entry:other/extra", OTHER)
                ],
                "{form}"
            );
        }
    });
}

#[test]
fn only_the_shipped_data_makes_a_reference_source() {
    run(async |dir, fake| {
        let (own, _) = started(dir, fake.clone()).await;
        let own = own.as_ref();
        // A person adds sources, also one that names itself like the reference: none becomes one.
        send(own, "source.add", &[("id", OTHER), ("url", OTHER_URL)]).await;
        send(
            own,
            "source.add",
            &[
                ("id", "freesynergy-official"),
                ("url", "https://example.org/Other"),
            ],
        )
        .await;
        let list = rows(own, "rows@1.0.0", "source").await.unwrap();
        let reference: Vec<(&str, &str)> = list
            .records
            .iter()
            .map(|r| (r.id.as_str(), value(r, "reference")))
            .collect();
        assert_eq!(
            reference,
            [
                ("source:freesynergy", "true"),
                ("source:freesynergy-official", "false"),
                ("source:other", "false")
            ]
        );
        // The shipped id cannot be taken a second time to be made over, whatever else is said.
        let mut again = Command::new(
            KindName::parse("CatalogSource").unwrap(),
            "Update",
            &CommandKey::parse("source.add").unwrap(),
        );
        again.what.args = vec![
            Value::new("id", REFERENCE),
            Value::new("url", "https://example.org/Third"),
            Value::new("reference", "true"),
        ];
        assert!(own.send(again).await.is_err());
    });
}
