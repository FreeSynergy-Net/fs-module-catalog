//! The entries as tiles, one command that reads every enabled source, and requirements that reach the installer.
//!
//! Pattern: Test double (the Fake `Reading` of the fixtures) over the real module and door.

use fs_kernel_catalogs::software::{ByLink, Offers as _};
use fs_kernel_interfaces::module::{Page, PageQuery, Refusal};
use fs_kernel_interfaces::object::{Command, Dispatch};
use fs_kernel_types::contract_name::CommandKey;
use fs_kernel_types::{CheckedName as _, KindName};

use crate::fixtures::*;

async fn page(link: &dyn Dispatch, form: &str, scope: &str) -> Page {
    let mut query = PageQuery::default();
    form.clone_into(&mut query.form);
    scope.clone_into(&mut query.scope);
    let kind = KindName::parse("CatalogSource").unwrap();
    link.page(&kind, query).await.unwrap()
}

#[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
async fn read_all(link: &dyn Dispatch) -> Result<String, Refusal> {
    let kind = KindName::parse("CatalogSource").unwrap();
    let key = CommandKey::parse("source.refresh").unwrap();
    let applied = link.send(Command::new(kind, "Update", &key)).await;
    applied.map(|a| a.text)
}

#[test]
fn the_tiles_are_the_listed_entries_with_the_notice_of_the_rows() {
    run(async |dir, fake| {
        let (own, _) = started(dir, fake.clone()).await;
        let empty = page(own.as_ref(), "tiles@1.1.0", "").await;
        let rows = page(own.as_ref(), "rows@1.0.0", "").await;
        assert!(empty.records.is_empty() && empty.notice.is_some());
        assert_eq!(empty.notice, rows.notice);
        // The empty page of offers has no record: the read is offered on the page, so its button is drawn.
        assert_eq!(empty.may, ["source.refresh"]);

        fake.serves(REFERENCE, 5, &["app", "app-simple"]);
        read_all(own.as_ref()).await.unwrap();
        let tiles = page(own.as_ref(), "tiles@1.1.0", "").await;
        let ids: Vec<&str> = tiles.records.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["entry:freesynergy/app"], "a component is not listed");
        let paths: Vec<&str> = tiles.records[0]
            .values
            .iter()
            .map(|v| v.path.as_str())
            .collect();
        assert_eq!(paths, ["label", "summary", "version", "source"]);
        assert!(tiles.notice.is_none());
    });
}

#[test]
fn refresh_without_a_record_reads_every_enabled_source() {
    run(async |dir, fake| {
        let (own, _) = started(dir, fake.clone()).await;
        let own = own.as_ref();
        with_two(own, &fake).await;
        assert_eq!(read_all(own).await.unwrap(), "3");

        // One source fails: the other is read, the failed one says so on its record.
        fake.files.lock().unwrap().remove(OTHER);
        assert_eq!(read_all(own).await.unwrap(), "1");
        let sources = page(own, "rows@1.0.0", "source").await.records;
        let reading = |id: &str| {
            let one = sources.iter().find(|r| r.id == id).unwrap();
            let value = one.values.iter().find(|v| v.path == "reading");
            value.unwrap().text.clone()
        };
        assert_eq!(reading("source:freesynergy"), "read");
        assert_eq!(reading("source:other"), "read-failed");

        // A switched off source is not asked.
        send(own, "source.enable", &[("id", OTHER), ("enabled", "false")]).await;
        assert_eq!(read_all(own).await.unwrap(), "1");

        // None could be read: refused; none is switched on: refused, with the name of the text.
        fake.files.lock().unwrap().clear();
        assert_eq!(read_all(own).await.unwrap_err().status().code(), 422);
        send(
            own,
            "source.enable",
            &[("id", REFERENCE), ("enabled", "false")],
        )
        .await;
        let no = read_all(own).await.unwrap_err();
        let said = (no.status().code(), no.detail());
        assert_eq!(said, (422, "catalog.notice.no-source"));
    });
}

#[test]
fn requirements_reach_the_installer_and_an_offer_that_requires_itself_has_no_file() {
    run(async |dir, fake| {
        let (own, reader) = started(dir, fake.clone()).await;
        let with = |id: &str, needs: &str| {
            let one = file(5, &[id]);
            let tag = format!("<id>{id}</id>");
            let added = format!("{tag}<requires><id>{needs}</id></requires>");
            one.replace(&tag, &added)
        };
        let first = with("app", "part");
        let second = with("loop", "loop");
        let start = second.find("<component ").unwrap();
        let other = &second[start..second.find("</components>").unwrap()];
        let both = first.replace("</components>", &format!("{other}</components>"));
        fake.files
            .lock()
            .unwrap()
            .insert(REFERENCE.to_owned(), (5, both));
        read_all(own.as_ref()).await.unwrap();

        let offers = ByLink::new(reader);
        let app = offers.offer(&any("app")).await.unwrap();
        let needed: Vec<&str> = app
            .offer()
            .requires
            .iter()
            .map(|r| r.name.as_str())
            .collect();
        assert_eq!(needed, ["part"]);
        let itself = offers.offer(&any("loop")).await.unwrap();
        assert!(
            itself
                .offer()
                .releases
                .iter()
                .all(|r| r.artifacts.is_empty())
        );
    });
}
