//! How long ago a copy was checked (`docs/BACKUP-FLOW.md` §18.3): a date
//! kept in the vault becomes an age, and a copy is due once it is 12
//! months old or has no date, with the clock checked.

use faraday_strings::EN;
use faraday_strings::fill;

/// A copy is due when its last check is this many whole months old.
pub const INTERVAL_MONTHS: u32 = 12;

/// How long a check lasts: 12 months, or a wallet's margin in days where
/// that is shorter (`docs/BACKUP-FLOW.md` §18.3). Against the 12 months
/// ending today, a margin of 365 days is shorter when they hold 29 February.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Interval {
    /// The margin of a wallet with a relative wait, in days (never under
    /// 1), where it is shorter than 12 months.
    days: Option<u32>,
}

impl Interval {
    /// The interval for a wallet whose margin is `margin` days, `None`
    /// for a wallet with no relative wait.
    pub fn of(margin: Option<u32>) -> Interval {
        Interval {
            days: margin.filter(|m| *m <= 365).map(|m| m.max(1)),
        }
    }

    /// The interval in words: "12 months", "27 days".
    pub fn text(self) -> String {
        match self.days {
            Some(1) => EN.glance_interval_day.to_string(),
            Some(d) => fill(EN.glance_interval_days, &[&d.to_string()]),
            None => EN.glance_interval_months.to_string(),
        }
    }
}

/// A calendar day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Day {
    y: i32,
    m: u32,
    d: u32,
}

impl Day {
    /// `YYYY-MM-DD`, or `None`.
    fn parse(s: &str) -> Option<Day> {
        let (y, m, d) = faraday_crypto::date::parse_ymd(s)?;
        Some(Day { y, m, d })
    }

    /// Days since 1970-01-01.
    fn number(self) -> i64 {
        faraday_crypto::date::days_from_civil(i64::from(self.y), self.m, self.d)
    }
}

fn month_days(y: i32, m: u32) -> u32 {
    faraday_crypto::date::days_in_month(y, m)
}

/// Whole months from `from` to `to` (not before it): a month-end day
/// counts as complete on the last day of a shorter month.
fn months(from: Day, to: Day) -> u32 {
    let total = (to.y - from.y) * 12 + to.m as i32 - from.m as i32;
    let day = from.d.min(month_days(to.y, to.m));
    (total - i32::from(to.d < day)).max(0) as u32
}

/// How old `date` is on `today`: `None` with no checked clock (`today`
/// empty), no date, a date that is not one, or one later than today.
/// Days, whole months.
fn span(date: &str, today: &str) -> Option<(i64, u32)> {
    let t = Day::parse(today)?;
    let d = Day::parse(date)?;
    (d <= t).then(|| (t.number() - d.number(), months(d, t)))
}

/// How many whole days old `date` is on `today`: `None` with no checked clock (`today` empty), no
/// date, or a date later than today.
pub fn age_days(date: &str, today: &str) -> Option<i64> {
    span(date, today).map(|(days, _)| days)
}

/// A date as an age: "today", "yesterday", "{n} days ago" under 60 days,
/// "{n} months ago" under 24 whole months, "{n} years ago" after. `None`
/// where no age is told: no checked clock, no date, or a date later than
/// today (shown as the date).
pub fn age_text(date: &str, today: &str) -> Option<String> {
    let (days, m) = span(date, today)?;
    Some(match days {
        0 => EN.glance_age_today.to_string(),
        1 => EN.glance_age_yesterday.to_string(),
        2..60 => fill(EN.glance_age_days, &[&days.to_string()]),
        _ if m == 1 => EN.glance_age_month.to_string(),
        _ if m < 24 => fill(EN.glance_age_months, &[&m.to_string()]),
        _ => fill(EN.glance_age_years, &[&(m / 12).to_string()]),
    })
}

/// Whether a copy last checked on `date` is due on `today`: its age is
/// the interval or more, it has no date, or its date is later than today
/// (a clock once set wrong forward). Never with the clock not checked.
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

/// What a place's copies say of when they were checked, worked out once
/// where the chart is made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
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
    pub text: Option<String>,
    /// A copy there is due.
    pub due: bool,
    /// A stick there was read from an older copy of its vault.
    pub older: bool,
}

impl NodeAge {
    /// From each copy's last check as the vault keeps it (`None`: never,
    /// empty: no date) on `today`, `older` where a stick there was read
    /// from an older copy of its vault; `None` for a place with no copies.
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
        let dated = checked.iter().flatten().filter(|d| !d.is_empty());
        let oldest = dated.filter_map(|d| Day::parse(d).map(|p| (p, d))).min();
        let oldest = oldest.map(|(_, d)| d.clone());
        let never = checked.iter().any(Option::is_none);
        let undated = checked.iter().flatten().any(|d| Day::parse(d).is_none());
        let due =
            clock && (older || never || checked.iter().flatten().any(|d| is_due(d, today, iv)));
        Some(NodeAge {
            clock,
            text: oldest.as_deref().and_then(|d| age_text(d, today)),
            oldest,
            never,
            undated,
            due,
            older,
        })
    }

    /// The line under a place's name: its text, whether `WARN`.
    pub fn line(&self) -> (String, bool) {
        if self.older {
            (EN.glance_older_copy.to_string(), true)
        } else if self.never {
            (EN.glance_never_checked.to_string(), true)
        } else if self.undated && self.oldest.is_none() {
            (EN.glance_checked.to_string(), self.due)
        } else {
            let when = self
                .text
                .clone()
                .or_else(|| self.oldest.clone())
                .unwrap_or_default();
            (fill(EN.glance_last_checked_n, &[&when]), self.due)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: a date reads as an age at each boundary of its words, and a month-end day is whole on the last day of a shorter month.
    /// Regression: the backups list told a copy checked 59 days ago "2 months ago", or a 31 August check "12 months ago" a day early.
    /// Owner: domain
    #[test]
    fn a_date_reads_as_an_age_at_each_boundary() {
        let t = "2026-10-23";
        let age = |d: &str| age_text(d, t).unwrap_or_default();
        assert_eq!(age("2026-10-23"), "today");
        assert_eq!(age("2026-10-22"), "yesterday");
        assert_eq!(age("2026-10-20"), "3 days ago");
        assert_eq!(age("2026-08-25"), "59 days ago");
        assert_eq!(age("2026-08-24"), "1 month ago");
        assert_eq!(age("2024-11-23"), "23 months ago");
        assert_eq!(age("2024-10-23"), "2 years ago");
        assert_eq!(
            age_text("2024-02-29", "2025-02-28").unwrap(),
            "12 months ago"
        );
        assert_eq!(
            age_text("2025-08-31", "2026-08-30").unwrap(),
            "11 months ago"
        );
        assert_eq!(
            age_text("2025-08-31", "2026-09-30").unwrap(),
            "13 months ago"
        );
    }

    /// Invariant: a copy is due after twelve months or with no date once the clock is checked, and never with the clock not checked.
    /// Regression: a copy with no date was not due, or was due with no clock to tell the day.
    /// Owner: domain
    #[test]
    fn a_copy_is_due_after_twelve_months_or_with_no_date_once_the_clock_is_checked() {
        let t = "2026-10-23";
        assert_eq!(age_text("2025-08-14", t).unwrap(), "14 months ago");
        assert!(is_due("2025-08-14", t, Interval::default()));
        assert!(!is_due("2026-01-10", t, Interval::default()));
        assert!(is_due("", t, Interval::default()));
        assert!(!is_due("2025-08-14", "", Interval::default()));
        assert!(!is_due("", "", Interval::default()));
    }

    /// Invariant: a date later than today shows no age and counts as due.
    /// Regression: a date after today (a clock once set wrong forward) read as a copy checked in the future and never came due (main 9b4272ff9)
    /// Owner: domain
    #[test]
    fn a_date_later_than_today_shows_no_age_and_is_due() {
        assert_eq!(age_text("2026-11-01", "2026-10-23"), None);
        assert!(is_due("2026-11-01", "2026-10-23", Interval::default()));
        assert!(is_due("2027-10-23", "2026-10-23", Interval::default()));
        assert!(is_due("2036-01-01", "2026-10-23", Interval::of(Some(30))));
        let age = NodeAge::of(
            &[Some("2026-11-01".to_string())],
            false,
            "2026-10-23",
            Interval::default(),
        )
        .unwrap();
        assert_eq!((age.text, age.due), (None, true));
    }

    /// Invariant: a place with a copy never checked reads "Never checked" and is due, though another copy there is dated.
    /// Regression: a dated copy hid a copy never checked at the same place.
    /// Owner: domain
    #[test]
    fn a_place_with_a_copy_never_checked_reads_never_checked_though_another_is_dated() {
        let age = NodeAge::of(
            &[Some("2026-10-03".to_string()), None],
            false,
            "2026-10-03",
            Interval::default(),
        )
        .unwrap();
        assert_eq!(age.line(), ("Never checked".to_string(), true));
        assert!(age.due);
    }

    /// Invariant: a wallet's margin shortens the interval, a margin of nothing is one day, and a year of margin counts against twelve months over a leap day.
    /// Regression: a wallet with a 27-day margin was told its copy was due only after twelve months.
    /// Owner: domain
    #[test]
    fn a_wallets_margin_shortens_the_interval() {
        let short = Interval::of(Some(27));
        let t = "2026-10-23";
        assert!(is_due("2026-08-24", t, short));
        assert!(!is_due("2026-08-24", t, Interval::default()));
        assert!(!is_due("2026-10-10", t, short));
        assert_eq!(short.text(), "27 days");
        assert_eq!(Interval::of(Some(400)).text(), "12 months");
        assert_eq!(Interval::of(None).text(), "12 months");
        let none = Interval::of(Some(0));
        assert_eq!(none.text(), "1 day");
        assert!(!is_due("2026-10-23", "2026-10-23", none));
        assert!(is_due("2026-10-23", "2026-10-24", none));
        let year = Interval::of(Some(365));
        assert!(is_due("2027-03-01", "2028-02-29", year));
        assert!(!is_due("2027-03-01", "2028-02-29", Interval::default()));
    }
}
