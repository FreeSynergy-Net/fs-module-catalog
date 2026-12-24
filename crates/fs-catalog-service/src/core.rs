//! The catalog module behind `fs_rpc::Guarded`: the forms of `pages.rs`, the commands of `catalog/commands.json`.
//!
//! Pattern: Strategy (the `Parts` of one module for `fs_rpc::handled::Handled`). Rights are the answer of
//! `OwnerOnly`, asked and enforced by the door. Deviation: nothing can be taken back (a revert would add or enable a
//! source past its command), so `command_of` names nothing; no change feed.

#![allow(clippy::unused_async_trait_impl)] // the trait is async, some methods have nothing to await

use std::collections::BTreeMap;
use std::sync::Arc;

use fs_kernel_catalogs::SourceId;
use fs_kernel_interfaces::module::{
    Applied, Blob, ChangeFeed, ChangePage, ChangesQuery, ClearedRevert, Context, Declaration,
    ModuleRead, Page, PageQuery, Refusal, RightsRules, StepRef,
};
use fs_kernel_interfaces::object::{ConditionMaker, Handlers, Registry};
use fs_kernel_module::{CommandKind, ModuleCatalog, declaration};
use fs_kernel_rights::{KindSet, OwnerOnly, PublishedRead};
use fs_kernel_service_kit::forms::FormTable;
use fs_kernel_service_kit::refusal::refusal_of;
use fs_kernel_types::{BasicValue as _, CheckedName, KindName, PersonRef, Utc};
use fs_objects::By;
use fs_rpc::Underway;
use fs_rpc::handled::Parts;
use tokio::sync::{Mutex, RwLock};

use crate::auto_read::AutoRead;
use crate::handlers::handlers;
use crate::held::Held;
use crate::ids::CatalogKinds;
use crate::listing::Listing;
use crate::pages::Drawn;
use crate::reading::Reading;
use crate::records::Records;
use crate::schedule::Limits;

/// The actor of the writes of an automatic read.
const SCHEDULER: &str = "urn:freesynergy:module:catalog";

/// The declaration file of the module.
pub(crate) const COMMANDS: &str = include_str!("../../../catalog/commands.json");

/// The kinds a neighbour module may read: what `catalog/commands.json` declares with `"sees": {"published": true}` (by the name of its object).
///
/// # Panics
/// Only if the compiled-in declaration is broken, which a test holds.
pub(crate) fn published() -> KindSet {
    let file: serde_json::Value =
        serde_json::from_str(COMMANDS).expect("the embedded commands.json reads");
    let kinds = file["kinds"].as_array().into_iter().flatten();
    KindSet::of(
        kinds
            .filter(|k| k["sees"]["published"] == true)
            .filter_map(|k| KindName::parse(k["object"].as_str()?).ok()),
    )
}

/// What the commands and the pages share.
pub(crate) struct Shelf {
    pub(crate) records: Records,
    /// The owner without a step: who writes the mark of a new store.
    pub(crate) keeper: By,
    /// The module reading by schedule: its writes never name the person.
    pub(crate) scheduler: By,
    /// What the automatic read may be set to.
    pub(crate) limits: Limits,
    pub(crate) reading: Arc<dyn Reading>,
    /// What of the entries a person is shown.
    pub(crate) listing: Listing,
    /// One change of sources or floors at a time.
    pub(crate) writing: Mutex<()>,
    /// The catalog accepted per source: since the start, or read back from what is kept.
    pub(crate) accepted: RwLock<BTreeMap<SourceId, Held>>,
}

/// Who reads: the person with `source.refresh`, or the module by the person's stored choice.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ReadBy {
    Person,
    Schedule,
}

impl ReadBy {
    /// The word of the field `reader`.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Schedule => "schedule",
        }
    }

    /// Whether a further read still starts: a schedule switched off meanwhile starts none.
    pub(crate) async fn goes_on(self, at: &Shelf) -> bool {
        match self {
            Self::Person => true,
            Self::Schedule => {
                let choice = at.records.schedule(&at.limits).await;
                choice.is_ok_and(|c| c.next().is_some())
            }
        }
    }
}

/// What one command works on.
#[derive(Clone)]
pub struct Unit {
    pub(crate) shelf: Arc<Shelf>,
    /// Who writes, and the step of the command if it has one.
    pub(crate) by: By,
    /// The same actor without the step: a step is written once.
    pub(crate) plain: By,
    pub(crate) read_by: ReadBy,
    pub(crate) underway: Underway,
}

/// The module catalog.
pub struct CatalogCore {
    pub(crate) shelf: Arc<Shelf>,
    rules: PublishedRead<CatalogKinds, OwnerOnly>,
    declared: Declaration,
    commands: Handlers<Unit>,
    search: Registry<dyn ConditionMaker>,
    forms: FormTable<Box<dyn Drawn>>,
    underway: Underway,
}

impl CatalogCore {
    /// The module of `owner` over its records and its way of reading.
    ///
    /// # Panics
    /// Only if the compiled-in declaration is broken, which a test holds.
    #[must_use]
    pub fn new(
        records: Records,
        reading: Arc<dyn Reading>,
        owner: PersonRef,
        underway: Underway,
    ) -> Self {
        let commands = ModuleCatalog::parse(COMMANDS)
            .expect("the embedded commands.json reads")
            .declared_commands(|_| CommandKind::Set);
        Self {
            shelf: Arc::new(Shelf {
                records,
                keeper: By::new(owner.id.canonical(), owner.clone()),
                scheduler: By::new(SCHEDULER, owner.clone()),
                limits: Limits::built_in(),
                reading,
                listing: Listing::built_in(),
                writing: Mutex::new(()),
                accepted: RwLock::default(),
            }),
            rules: PublishedRead::new(published(), CatalogKinds, OwnerOnly::new(owner)),
            declared: declaration(&commands).expect("the embedded commands.json is complete"),
            commands: handlers(),
            search: crate::search::makers(),
            forms: crate::pages::forms(),
            underway,
        }
    }
}

impl CatalogCore {
    /// The read by schedule of this module; [`build`](crate::build) runs it.
    #[must_use]
    pub fn auto_read(&self) -> AutoRead {
        AutoRead {
            shelf: self.shelf.clone(),
            underway: self.underway.clone(),
        }
    }
}

impl ModuleRead for CatalogCore {
    fn level(&self) -> u32 {
        2
    }

    #[allow(clippy::unnecessary_literal_bound)] // the trait ties it to `self`
    fn provider(&self) -> &str {
        "catalog"
    }

    fn rules(&self) -> &dyn RightsRules {
        &self.rules
    }

    fn declared(&self) -> &Declaration {
        &self.declared
    }

    fn filters(&self, form: &str) -> Option<&Registry<dyn ConditionMaker>> {
        crate::pages::searchable(form).then_some(&self.search)
    }

    async fn page(&self, _cx: &Context, query: PageQuery) -> Result<Page, Refusal> {
        let drawn = self.forms.served(&query.form).map_err(|p| refusal_of(&p))?;
        drawn.page(&self.shelf, &query).await
    }

    async fn blob(&self, _: &Context, _: &str, _: &str) -> Result<Blob, Refusal> {
        Err(Refusal::from_wire(
            "unsupported",
            501,
            "no file field",
            None,
        ))
    }

    async fn changes(&self, _: &Context, _: ChangesQuery) -> Result<ChangePage, Refusal> {
        Ok(ChangePage::default())
    }

    fn feed(&self, _: ChangeFeed) {}
}

impl Parts for CatalogCore {
    type Unit = Unit;

    fn handlers(&self) -> &Handlers<Unit> {
        &self.commands
    }

    fn unit(&self, cx: &Context) -> Unit {
        let by = By::new(cx.person().id.canonical(), cx.person().clone());
        Unit {
            shelf: self.shelf.clone(),
            by: by.clone(),
            plain: by,
            read_by: ReadBy::Person,
            underway: self.underway.clone(),
        }
    }

    async fn revert(&self, _: ClearedRevert<'_>, _: StepRef, _: Utc) -> Result<Applied, Refusal> {
        Err(Refusal::from_wire(
            "not-revertible",
            422,
            "run the command again",
            None,
        ))
    }

    async fn command_of(&self, _: &Context, _: &str) -> Result<Option<String>, Refusal> {
        Ok(None)
    }
}
