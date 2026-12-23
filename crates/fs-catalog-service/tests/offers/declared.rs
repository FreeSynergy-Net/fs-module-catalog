//! What a package declares, through the door as the form `declared@1.0.0`: the real mapper, door and rules.
//!
//! Pattern: Test double (Fake `Reading` that gives chosen offers a declaration) over the real module. A missing row
//! means "not declared": every refusal of a row is a missing row.
#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_catalog_service::CatalogKinds;
use fs_kernel_catalogs::software::{Declared, DeclaredKind, Uses};
use fs_kernel_interfaces::module::{Page, PageQuery, Refusal};
use fs_kernel_interfaces::object::Dispatch;
use fs_kernel_rights::RecordKinds as _;
use fs_kernel_types::{BasicType, CheckedName, FieldDescription, KindName, ProviderName};

use crate::fixtures::*;

const FORM: &str = "declared@1.0.0";

fn kind(text: &str) -> KindName {
    KindName::parse(text).unwrap()
}

/// A mail kind with a secret `password` and a plain `host`, used of the module `vault`.
fn claims(secret: BasicType) -> Declared {
    let mut declared = Declared::default();
    let fields = vec![
        FieldDescription::new("host", BasicType::Text),
        FieldDescription::new("password", secret),
    ];
    declared
        .kinds
        .push(DeclaredKind::new(kind("MailAccount"), fields));
    let vault = ProviderName::parse("vault").unwrap();
    declared.uses.push(Uses::new(vault, vec![kind("Mail")]));
    declared
}

async fn read(link: &dyn Dispatch, scope: &str) -> Result<Page, Refusal> {
    let mut query = PageQuery::default();
    FORM.clone_into(&mut query.form);
    scope.clone_into(&mut query.scope);
    link.page(&kind("SoftwareDeclared"), query).await
}

/// `(part, name, basic, parent)` of every record, in order.
fn shown(page: &Page) -> Vec<(String, String, String, String)> {
    let value = |record: &fs_kernel_interfaces::module::RecordView, path: &str| {
        let found = record.values.iter().find(|v| v.path == path);
        found.map(|v| v.text.clone()).unwrap_or_default()
    };
    let rows = page.records.iter();
    rows.map(|r| {
        (
            value(r, "part"),
            value(r, "name"),
            value(r, "basic"),
            value(r, "parent"),
        )
    })
    .collect()
}

fn declares(fake: &Fake, source: &str, package: &str, declared: Declared) {
    let key = (source.to_owned(), package.to_owned());
    fake.declares.lock().unwrap().insert(key, declared);
}

async fn read_both(own: &dyn Dispatch, fake: &Fake) {
    send(own, "source.refresh", &[("id", OTHER)]).await;
    send(own, "source.refresh", &[("id", REFERENCE)]).await;
    let _ = fake;
}

#[test]
fn a_declared_package_is_a_tree_with_its_secret_field_and_the_vault_use() {
    run(async |dir, fake| {
        let (own, _) = started(dir, fake.clone()).await;
        with_two(own.as_ref(), &fake).await;
        declares(&fake, REFERENCE, "app", claims(BasicType::Secret));
        read_both(own.as_ref(), &fake).await;

        let page = read(own.as_ref(), "app").await.unwrap();
        let rows = shown(&page);
        let text = |a: &str, b: &str, c: &str| (a.to_owned(), b.to_owned(), c.to_owned());
        let flat: Vec<_> = rows.iter().map(|r| text(&r.0, &r.1, &r.2)).collect();
        // The package once for the bare name and once for its source, the first source answering for the bare name.
        let one = [
            text("package", "app", ""),
            text("kind", "MailAccount", ""),
            text("field", "host", "text"),
            text("field", "password", "secret"),
            text("uses", "vault", ""),
            text("kind", "Mail", ""),
        ];
        assert_eq!(&flat[..6], &one);
        assert_eq!(&flat[6..], &one);
        assert_eq!(page.records[0].id, "declared:app/freesynergy");
        assert_eq!(rows[1].3, "declared:app/freesynergy");
        assert_eq!(page.records[3].id, "declared:app/freesynergy#1#2");
        assert_eq!(page.records[6].id, "declared:app");
        for record in &page.records {
            let found = CatalogKinds.kind_of(&record.id);
            assert_eq!(found, Some(kind("SoftwareDeclared")), "{}", record.id);
        }
    });
}

#[test]
fn a_package_without_a_declaration_has_no_row() {
    run(async |dir, fake| {
        let (own, _) = started(dir, fake.clone()).await;
        with_two(own.as_ref(), &fake).await;
        declares(&fake, REFERENCE, "app", claims(BasicType::Secret));
        read_both(own.as_ref(), &fake).await;

        // `extra` is held by an accepted source and declares nothing; `nothing` is held by none.
        for package in ["extra", "nothing"] {
            let page = read(own.as_ref(), package).await.unwrap();
            assert!(page.records.is_empty(), "{package}");
        }
        let all = read(own.as_ref(), "").await.unwrap();
        assert!(shown(&all).iter().all(|r| r.1 != "extra"));
        let bad = read(own.as_ref(), "../x").await;
        assert!(bad.is_err());
    });
}

#[test]
fn a_package_of_a_source_that_is_not_accepted_has_no_row() {
    run(async |dir, fake| {
        let (own, _) = started(dir, fake.clone()).await;
        with_two(own.as_ref(), &fake).await;
        declares(&fake, OTHER, "extra", claims(BasicType::Secret));
        // Only the reference is read; `other` (which holds `extra`) is not.
        send(own.as_ref(), "source.refresh", &[("id", REFERENCE)]).await;
        let page = read(own.as_ref(), "extra").await.unwrap();
        assert_eq!(page.records.len(), 0);
        send(own.as_ref(), "source.refresh", &[("id", OTHER)]).await;
        let page = read(own.as_ref(), "extra").await.unwrap();
        assert_eq!(shown(&page).len(), 12);
    });
}

#[test]
fn one_value_that_cannot_be_said_leaves_the_whole_package_out() {
    run(async |dir, fake| {
        let (own, _) = started(dir, fake.clone()).await;
        with_two(own.as_ref(), &fake).await;
        declares(&fake, REFERENCE, "app", claims(BasicType::Unknown));
        read_both(own.as_ref(), &fake).await;
        let page = read(own.as_ref(), "app").await.unwrap();
        assert_eq!(page.records.len(), 0);
    });
}
