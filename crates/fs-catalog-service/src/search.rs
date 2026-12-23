//! The search leaf of the rows: the door builds it and asks it about every record it shows.
//!
//! Pattern: Specification built by a Factory Method in a Registry (`ConditionMaker`). It sees only the fields the door
//! shows to this asker (`about.value.*`), so a search never finds by what is hidden.

use fs_kernel_interfaces::module::Refusal;
use fs_kernel_interfaces::object::{
    Answer, Answering, Bound, Condition, ConditionMaker, Dispatch, Keyed, Makers, Registry,
};
use fs_kernel_types::Utc;

/// The filter kind.
const SEARCH: &str = "catalog.search";
const LOOKED_AT: [&str; 3] = [
    "about.value.label",
    "about.value.summary",
    "about.value.url",
];

struct Search;

struct Found(Answer);

impl Condition for Found {
    fn fulfilled<'a>(&'a self, _: &'a dyn Dispatch, _: Utc) -> Answering<'a> {
        Box::pin(std::future::ready(self.0))
    }
}

impl Keyed for Search {
    fn key(&self) -> &'static str {
        SEARCH
    }
}

impl ConditionMaker for Search {
    fn make(&self, bound: &Bound, _: &dyn Makers) -> Result<Box<dyn Condition>, Refusal> {
        let [text] = bound.args() else {
            return Err(Refusal::from_wire(
                "bad-arguments",
                400,
                "one argument `text`",
                None,
            ));
        };
        if text.path != "text" {
            return Err(Refusal::from_wire(
                "bad-arguments",
                400,
                "one argument `text`",
                None,
            ));
        }
        let wanted = text.text.to_lowercase();
        let mut said = LOOKED_AT.iter().filter_map(|n| bound.fact(n)).peekable();
        let answer = if said.peek().is_none() {
            Answer::Open
        } else if said.any(|v| v.to_lowercase().contains(&wanted)) {
            Answer::Yes
        } else {
            Answer::No
        };
        Ok(Box::new(Found(answer)))
    }
}

pub(crate) fn makers() -> Registry<dyn ConditionMaker> {
    let mut makers: Registry<dyn ConditionMaker> = Registry::new();
    makers
        .register(Box::new(Search))
        .expect("one maker in an empty registry");
    makers
}
