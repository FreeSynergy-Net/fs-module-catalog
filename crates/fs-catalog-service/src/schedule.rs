//! The person's stored choice: whether and how often the module reads the sources by itself.
//!
//! Pattern: Value Object ([`Every`], a JSCalendar `recurrenceRule` of RFC 8984) + State ([`Schedule`], closed: never
//! asked, no, every so often, unreadable). SECURITY: only a person sets it (`schedule_commands.rs`); what cannot be
//! read reads nothing and says so.

use std::collections::BTreeMap;
use std::io;
use std::time::{Duration, SystemTime};

use fs_jscalendar::recurrence::{Frequency, RecurrenceRule};
use jiff::{Span, Timestamp, tz::TimeZone};

/// The default, shipped as data.
const DEFAULT: &str = include_str!("../data/schedule.toml");

/// Pattern: Value Object - what the data allows.
#[derive(Clone, Debug)]
pub(crate) struct Limits {
    /// How often the module looks whether a read is due.
    pub(crate) look_every: Duration,
    /// The smallest interval of each frequency a person may choose.
    least: BTreeMap<String, u32>,
}

impl Limits {
    fn of(text: &str) -> io::Result<Self> {
        let bad =
            |why: &str| io::Error::new(io::ErrorKind::InvalidData, format!("schedule: {why}"));
        let table: toml::Table = text
            .parse()
            .map_err(|e: toml::de::Error| bad(&e.to_string()))?;
        let number = |v: Option<&toml::Value>| {
            v.and_then(toml::Value::as_integer)
                .and_then(|n| u32::try_from(n).ok())
                .filter(|n| *n > 0)
                .ok_or_else(|| bad("a number above 0 is missing"))
        };
        let look_every = number(table.get("look_every_seconds"))?;
        let least = table
            .get("least")
            .and_then(toml::Value::as_table)
            .ok_or_else(|| bad("no [least]"))?
            .iter()
            .map(|(word, n)| Ok((word.clone(), number(Some(n))?)))
            .collect::<io::Result<_>>()?;
        Ok(Self {
            look_every: Duration::from_secs(look_every.into()),
            least,
        })
    }

    /// The shipped default.
    ///
    /// # Panics
    /// Only if the compiled-in data is broken, which a test holds.
    pub(crate) fn built_in() -> Self {
        Self::of(DEFAULT).expect("the embedded schedule.toml reads")
    }

    /// The words of the frequencies a person may choose.
    pub(crate) fn frequencies(&self) -> Vec<&str> {
        self.least.keys().map(String::as_str).collect()
    }
}

/// Pattern: Value Object - every `interval` hours, days or months.
#[derive(Clone, Debug)]
pub(crate) struct Every {
    word: String,
    rule: RecurrenceRule,
}

impl Every {
    /// `None` for a frequency the data does not offer or an interval below its smallest one.
    pub(crate) fn of(limits: &Limits, word: &str, interval: u32) -> Option<Self> {
        if interval < *limits.least.get(word)? {
            return None;
        }
        // The words of JSCalendar are those of RFC 5545 in small letters: the standard's own reader takes them.
        let text = format!("FREQ={};INTERVAL={interval}", word.to_ascii_uppercase());
        let rule = RecurrenceRule::parse_rrule(&text).ok()?;
        Some(Self {
            word: word.to_owned(),
            rule,
        })
    }

    pub(crate) fn frequency(&self) -> &str {
        &self.word
    }

    pub(crate) fn interval(&self) -> u32 {
        self.rule.interval
    }

    /// One step of the rule after `from`, in UTC; a month is a calendar month. `None`: beyond the calendar.
    fn after(&self, from: Timestamp) -> Option<Timestamp> {
        let n = i64::from(self.rule.interval);
        // The one place the frequencies are told apart (a closed set of the standard).
        let step = match self.rule.frequency {
            Frequency::Hourly => Span::new().try_hours(n),
            Frequency::Daily => Span::new().try_days(n),
            Frequency::Monthly => Span::new().try_months(n),
            _ => return None,
        };
        let zoned = from.to_zoned(TimeZone::UTC);
        zoned.checked_add(step.ok()?).ok().map(|z| z.timestamp())
    }
}

/// The time `at` as the schedule keeps it: whole seconds.
pub(crate) fn instant(at: SystemTime) -> Option<Timestamp> {
    let since = at.duration_since(SystemTime::UNIX_EPOCH).ok()?;
    Timestamp::from_second(i64::try_from(since.as_secs()).ok()?).ok()
}

/// Pattern: State - what the person answered.
#[derive(Clone, Debug)]
pub(crate) enum Schedule {
    /// The question is not answered: nothing is read.
    Undecided,
    /// The person said no.
    Off,
    /// Something is kept that the module cannot read: nothing is read until the person answers again.
    Unreadable,
    /// Every so often; `since` is the time of the answer or of the last automatic read, whichever is later.
    On { every: Box<Every>, since: Timestamp },
}

impl Schedule {
    /// Every so often from `since` on. `None`: there is no next time, the interval is beyond the calendar.
    pub(crate) fn on(every: Every, since: Timestamp) -> Option<Self> {
        every.after(since)?;
        let every = Box::new(every);
        Some(Self::On { every, since })
    }

    /// The word of the field `state`.
    pub(crate) fn word(&self) -> &'static str {
        match self {
            Self::Undecided => "undecided",
            Self::Off => "off",
            Self::Unreadable => "unreadable",
            Self::On { .. } => "on",
        }
    }

    /// When the next automatic read is.
    pub(crate) fn next(&self) -> Option<Timestamp> {
        match self {
            Self::On { every, since } => every.after(*since),
            _ => None,
        }
    }

    /// The choice after an automatic read that starts at `now`, if one is due: the next one counts from now, so what
    /// was missed while the machine was off is one read, not several.
    pub(crate) fn started(&self, now: Timestamp) -> Option<Self> {
        let Self::On { every, .. } = self else {
            return None;
        };
        (self.next()? <= now).then(|| Self::On {
            every: every.clone(),
            since: now,
        })
    }
}

/// The words of the field `state`.
pub(crate) const STATES: [&str; 4] = ["undecided", "off", "on", "unreadable"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_choices_are_hours_days_and_months_from_one() {
        let limits = Limits::built_in();
        assert_eq!(limits.frequencies(), ["daily", "hourly", "monthly"]);
        assert!(Every::of(&limits, "hourly", 1).is_some());
        for (word, n) in [("hourly", 0), ("weekly", 1), ("minutely", 1), ("never", 1)] {
            assert!(Every::of(&limits, word, n).is_none(), "{word} {n}");
        }
    }

    #[test]
    fn a_month_is_a_calendar_month() {
        let every = Every::of(&Limits::built_in(), "monthly", 1).unwrap();
        let from: Timestamp = "2027-01-31T10:00:00Z".parse().unwrap();
        let next = every.after(from).unwrap();
        assert_eq!(next.to_string(), "2027-02-28T10:00:00Z");
    }
}
