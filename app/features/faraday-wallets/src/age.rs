//! How long ago a copy was checked (`main`'s `glance/age.rs`): a date kept in the vault becomes an
//! age, and a copy is due once it is 12 months old or has no date, with the clock checked.
//!
//! Every value here is typed; `present` words it (A30). The dates are public text the vault keeps
//! as `YYYY-MM-DD`.

use faraday_crypto::date;

/// A copy is due when its last check is this many whole months old.
pub const INTERVAL_MONTHS: u32 = 12;

/// How long a check lasts: 12 months, or a wallet's margin in days where that is shorter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Interval {
    /// The margin of a wallet with a relative wait, in days (never under 1), where it is shorter
    /// than 12 months.
    days: Option<u32>,
}

impl Interval {
    /// The interval for a wallet whose margin is `margin` days, `None` for a wallet with no
    /// relative wait.
    pub fn of(margin: Option<u32>) -> Interval {
        Interval {
            days: margin.filter(|m| *m <= 365).map(|m| m.max(1)),
        }
    }

    /// The interval as a value: months, or this many days.
    pub fn length(self) -> Length {
        match self.days {
            Some(d) => Length::Days(d),
            None => Length::Months(INTERVAL_MONTHS),
        }
    }
}

/// An interval for `present` to word: "12 months", "1 day", "27 days".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    Months(u32),
    Days(u32),
}

/// A calendar day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Day {
    y: i32,
    m: u32,
    d: u32,
}

impl Day {
    /// `YYYY-MM-DD`, or `None`.
    fn parse(s: &str) -> Option<Day> {
        let (y, m, d) = date::parse_ymd(s)?;
        Some(Day { y, m, d })
    }

    /// Days since 1970-01-01.
    fn number(self) -> i64 {
        date::days_from_civil(i64::from(self.y), self.m, self.d)
    }
}

/// Whole months from `from` to `to` (not before it): a month-end day counts as complete on the
/// last day of a shorter month.
fn months(from: Day, to: Day) -> u32 {
    let total = (to.y - from.y) * 12 + to.m as i32 - from.m as i32;
    let day = from.d.min(date::days_in_month(to.y, to.m));
    u32::try_from((total - i32::from(to.d < day)).max(0)).unwrap_or(0)
}

/// How old `date` is on `today`: `None` with no checked clock (`today` empty), no date, a date
/// that is not one, or one later than today. Days, whole months.
fn span(date: &str, today: &str) -> Option<(i64, u32)> {
    let t = Day::parse(today)?;
    let d = Day::parse(date)?;
    (d <= t).then(|| (t.number() - d.number(), months(d, t)))
}

/// A date as an age. `present` words it ("today", "yesterday", "{n} days ago", "1 month ago",
/// "{n} months ago", "{n} years ago").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Age {
    Today,
    Yesterday,
    /// 2 to 59 days.
    Days(i64),
    /// One whole month, at 60 days or more.
    Month,
    /// Under 24 whole months.
    Months(u32),
    /// 24 whole months or more, in whole years.
    Years(u32),
}

/// How old `date` is on `today`; `None` where no age is told: no checked clock, no date, or a date
/// later than today (shown as the date).
pub fn age_of(date: &str, today: &str) -> Option<Age> {
    let (days, m) = span(date, today)?;
    Some(match days {
        0 => Age::Today,
        1 => Age::Yesterday,
        2..60 => Age::Days(days),
        _ if m == 1 => Age::Month,
        _ if m < 24 => Age::Months(m),
        _ => Age::Years(m / 12),
    })
}

/// Whether a copy last checked on `date` is due on `today`: its age is the interval or more, it
/// has no date, or its date is later than today (a clock once set wrong forward). Never with the
/// clock not checked.
pub fn is_due(date: &str, today: &str, iv: Interval) -> bool {
    if Day::parse(today).is_none() {
        return false;
    }
    match Day::parse(date) {
        None => true,
        Some(_) => span(date, today).is_none_or(|(days, m)| {
            m >= INTERVAL_MONTHS || iv.days.is_some_and(|n| days >= i64::from(n))
        }),
    }
}

/// What a place's copies say of when they were checked, worked out once where the chart is made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NodeAge {
    /// The clock is checked: ages and due marks are told.
    pub clock: bool,
    /// The oldest date among its copies that have one.
    pub oldest: Option<String>,
    /// A copy there was never checked.
    pub never: bool,
    /// A copy there was checked with no date.
    pub undated: bool,
    /// The oldest date as an age.
    pub age: Option<Age>,
    /// A copy there is due.
    pub due: bool,
    /// A stick there was read from an older copy of its vault.
    pub older: bool,
}

/// The line under a place's name, as a value: `present` words it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// A stick read from an older copy of its vault.
    Older,
    /// A copy never checked.
    Never,
    /// Checked, no date.
    CheckedNoDate,
    /// Last checked: its age, else its date as written.
    LastChecked(Option<Age>, String),
}

impl NodeAge {
    /// From each copy's last check as the vault keeps it (`None`: never, empty: no date) on
    /// `today`, `older` where a stick there was read from an older copy of its vault; `None` for
    /// a place with no copies.
    pub fn of(
        checked: &[Option<String>],
        older: bool,
        today: &str,
        iv: Interval,
    ) -> Option<NodeAge> {
        if checked.is_empty() {
            return None;
        }
        let clock = Day::parse(today).is_some();
        let oldest = checked
            .iter()
            .flatten()
            .filter(|d| !d.is_empty())
            .filter_map(|d| Day::parse(d).map(|p| (p, d)))
            .min()
            .map(|(_, d)| d.clone());
        let never = checked.iter().any(Option::is_none);
        let undated = checked.iter().flatten().any(|d| Day::parse(d).is_none());
        let due =
            clock && (older || never || checked.iter().flatten().any(|d| is_due(d, today, iv)));
        Some(NodeAge {
            clock,
            age: oldest.as_deref().and_then(|d| age_of(d, today)),
            oldest,
            never,
            undated,
            due,
            older,
        })
    }

    /// The line under a place's name and whether it is a warning.
    pub fn line(&self) -> (Line, bool) {
        if self.older {
            (Line::Older, true)
        } else if self.never {
            (Line::Never, true)
        } else if self.undated && self.oldest.is_none() {
            (Line::CheckedNoDate, self.due)
        } else {
            let date = self.oldest.clone().unwrap_or_default();
            (Line::LastChecked(self.age, date), self.due)
        }
    }
}
