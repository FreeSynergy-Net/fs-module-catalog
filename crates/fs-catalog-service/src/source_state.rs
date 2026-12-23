//! Whether a source was read: never, failed (and why), or read (with something in it or really empty), so a form never
//! guesses it from zero rows.
//!
//! Pattern: State - one object per case; a page tells it what it shows and takes its word or its [`Notice`].
//! SECURITY: this is what a person is told, never a rule of trust: the floor alone decides what is believed.

use fs_kernel_interfaces::module::{NamedKind, Notice};
use fs_kernel_types::ObjectName;

const NEVER_READ: &str = "never-read";
const READ_FAILED: &str = "read-failed";
const READ: &str = "read";
const READ_EMPTY: &str = "read-empty";

/// Why a read failed. The words are the choices of the field `why` and the last part of the text `catalog.why.<word>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Why {
    /// The source could not be fetched.
    Unreachable,
    /// The catalog is not believed (signature, age, older than the last one).
    NotTrusted,
    /// The catalog file cannot be read.
    Unreadable,
    /// A catalog was read before and is not there any more (expired, or gone from this machine).
    NotLoaded,
    /// Anything else.
    Other,
}

impl Why {
    /// Every reason.
    pub(crate) const ALL: [Self; 5] = [
        Self::Unreachable,
        Self::NotTrusted,
        Self::Unreadable,
        Self::NotLoaded,
        Self::Other,
    ];

    /// Its word.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Unreachable => "unreachable",
            Self::NotTrusted => "not-trusted",
            Self::Unreadable => "unreadable",
            Self::NotLoaded => "not-loaded",
            Self::Other => "other",
        }
    }
}

/// The name of the text that says no source is switched on.
pub(crate) const NO_SOURCE: &str = "catalog.notice.no-source";

/// The name of the text that says the shipped default repositories are not taken, so there is none.
pub(crate) const NO_DEFAULT: &str = "catalog.repository.no-default";

/// The notice of a page that is empty because the shipped default repositories are not taken.
pub(crate) fn no_default() -> Notice {
    notice("no-default", NO_DEFAULT)
}

/// The words of the field `reading`.
pub(crate) const STATES: [&str; 4] = [NEVER_READ, READ_FAILED, READ, READ_EMPTY];

/// A notice of the kind `kind` with the shared text `text`.
fn notice(kind: &'static str, text: &str) -> Notice {
    let text = ObjectName::parse(text).expect("made of constant well formed words");
    Notice::new(&NamedKind::fixed(kind, 503), text)
}

/// Pattern: State - what is known of the last read of one source.
pub(crate) trait SourceState: Send + Sync {
    /// The word of the field `reading`.
    fn word(&self) -> &'static str;
    /// The word of the field `why`, if it failed.
    fn why(&self) -> Option<Why> {
        None
    }
    /// Which state speaks for a page over several sources: the highest.
    fn urgency(&self) -> u8;
    /// Why a page of it is empty.
    fn notice(&self) -> Notice;
    /// As [`Self::notice`] while the question of the automatic read is not answered.
    fn notice_before_choice(&self) -> Notice {
        self.notice()
    }
}

/// Nobody read the source yet.
pub(crate) struct NeverRead;

impl SourceState for NeverRead {
    fn word(&self) -> &'static str {
        NEVER_READ
    }
    fn urgency(&self) -> u8 {
        1
    }
    fn notice(&self) -> Notice {
        notice(NEVER_READ, "catalog.notice.never-read")
    }
    fn notice_before_choice(&self) -> Notice {
        notice(NEVER_READ, "catalog.notice.undecided")
    }
}

/// The last read failed.
pub(crate) struct Failed(pub(crate) Why);

impl SourceState for Failed {
    fn word(&self) -> &'static str {
        READ_FAILED
    }
    fn why(&self) -> Option<Why> {
        Some(self.0)
    }
    fn urgency(&self) -> u8 {
        2
    }
    fn notice(&self) -> Notice {
        notice(READ_FAILED, &format!("catalog.why.{}", self.0.word()))
    }
}

/// The catalog is read and holds this many entries.
pub(crate) struct Read(pub(crate) usize);

impl SourceState for Read {
    fn word(&self) -> &'static str {
        if self.0 == 0 { READ_EMPTY } else { READ }
    }
    fn urgency(&self) -> u8 {
        0
    }
    fn notice(&self) -> Notice {
        notice(READ_EMPTY, "catalog.notice.read-empty")
    }
}

/// What is written down of the last read of an address.
pub(crate) struct Written {
    pub(crate) state: String,
    pub(crate) why: String,
    /// Who read last: `person` or `schedule`; empty when nobody did.
    pub(crate) by: String,
}

/// The state out of what is `written`, how many entries of the source are `held` now (`None`: no usable catalog) and
/// whether a floor says that a catalog of the address was accepted before (`floor`).
pub(crate) fn resolve(
    written: Option<&Written>,
    held: Option<usize>,
    floor: bool,
) -> Box<dyn SourceState> {
    let state = written.map_or("", |w| w.state.as_str());
    match (state, held) {
        (READ_FAILED, _) => {
            let why = written.map_or("", |w| w.why.as_str());
            let why = Why::ALL.into_iter().find(|y| y.word() == why);
            Box::new(Failed(why.unwrap_or(Why::Other)))
        }
        (_, Some(entries)) => Box::new(Read(entries)),
        (READ | READ_EMPTY, None) => Box::new(Failed(Why::NotLoaded)),
        // Read before although no note says so (an older store, or a note that could not be written).
        (_, None) if floor => Box::new(Failed(Why::NotLoaded)),
        _ => Box::new(NeverRead),
    }
}
