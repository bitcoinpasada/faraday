//! A wallet's spend paths and their waits (`docs/BACKUP-FLOW.md` §18.4 and
//! §18.5): the keys of each path, when it can spend, the shortest relative
//! wait and the margin to move each coin within, in words for the wallet's
//! card, and the wallet sheet file's lines. The paths are read once from the
//! policy ([`Waits::of`]); the rest only words them.

use faraday_bip::policy::{WalletPolicy, days_of_blocks};
use faraday_bip::spend::{Lock, SpendPath};
use faraday_strings::{EN, fill};

/// Seconds in a day.
const DAY: u64 = 86_400;

/// A wallet's spend paths with their waits, and the shortest relative wait.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Waits {
    /// The ways to spend, as [`WalletPolicy::spend_paths`] lists them.
    pub paths: Vec<SpendPath>,
    /// The shortest relative wait among them, `None` where no path has one.
    pub shortest: Option<Shortest>,
}

/// The shortest relative wait of a wallet's paths (`docs/BACKUP-FLOW.md` §18.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortest {
    /// The path it belongs to, by place in [`Waits::paths`].
    pub path: usize,
    /// The wait: [`Lock::Blocks`] or [`Lock::Intervals`].
    pub lock: Lock,
    /// It in whole days, rounded down: 144 blocks a day, or 512-second units.
    pub days: u32,
    /// The margin: 90 % of the wait in whole days, rounded down.
    pub margin: u32,
}

impl Waits {
    /// Costs what [`WalletPolicy::spend_paths`] costs. The paths of `policy` and the shortest
    /// relative wait among them; an absolute wait (`after`) has no margin, since moving coins
    /// does not change it.
    pub fn of(policy: &WalletPolicy) -> Waits {
        Waits::of_paths(policy.spend_paths())
    }

    /// The shortest relative wait among `paths`.
    pub fn of_paths(paths: Vec<SpendPath>) -> Waits {
        let mut shortest: Option<(u64, Shortest)> = None;
        for (i, p) in paths.iter().enumerate() {
            for &lock in &p.locks {
                // Seconds, so that blocks and 512-second units compare.
                let (seconds, days, margin) = match lock {
                    Lock::Blocks(n) => (
                        u64::from(n) * 600,
                        u64::from(days_of_blocks(n)),
                        u64::from(n) * 9 / 10 / 144,
                    ),
                    Lock::Intervals(n) => {
                        let s = u64::from(n) * 512;
                        (s, s / DAY, s * 9 / 10 / DAY)
                    }
                    Lock::Height(_) | Lock::Time(_) | Lock::Preimage => continue,
                };
                if shortest.is_none_or(|(best, _)| seconds < best) {
                    shortest = Some((
                        seconds,
                        Shortest {
                            path: i,
                            lock,
                            days: u32::try_from(days).unwrap_or(u32::MAX),
                            margin: u32::try_from(margin).unwrap_or(u32::MAX),
                        },
                    ));
                }
            }
        }
        Waits {
            paths,
            shortest: shortest.map(|(_, s)| s),
        }
    }

    /// The card's Spend paths group: per path its keys and when it can spend. Empty where no
    /// path has a relative wait.
    pub fn rows(&self) -> Vec<(String, String)> {
        if self.shortest.is_none() {
            return Vec::new();
        }
        self.paths
            .iter()
            .map(|p| (keys_text(&p.keys), when_text(p)))
            .collect()
    }

    /// The interval the wallet's copies are checked within: 12 months, or the margin of its
    /// shortest relative wait where that is shorter (`docs/BACKUP-FLOW.md` §18.3).
    pub fn interval(&self) -> crate::age::Interval {
        crate::age::Interval::of(self.shortest.as_ref().map(|s| s.margin))
    }

    /// The margin in words: `about 328 days of arriving`; a wait in 512-second units in days
    /// without the "about". `None` where no path has a relative wait.
    pub fn margin_text(&self) -> Option<String> {
        let s = self.shortest?;
        let template = match s.lock {
            Lock::Blocks(_) => EN.wallet_paths_within_about,
            _ => EN.wallet_paths_within,
        };
        Some(fill(template, &[&s.margin.to_string()]))
    }

    /// The **Coins last moved** value of a wallet whose every coin was moved on `date`, on
    /// `today` (`docs/BACKUP-FLOW.md` §18.4): the age and where the shortest wait ends, and
    /// whether it is said in the warning tone, the age in days having reached the margin. With
    /// the clock not checked (`today` empty), or a date later than today, the date alone and
    /// never the warning. `None` where no path has a relative wait.
    pub fn moved(&self, date: &str, today: &str) -> Option<(String, bool)> {
        let s = self.shortest?;
        let (Some(age), Some(days)) = (
            crate::age::age_text(date, today),
            crate::age::age_days(date, today),
        ) else {
            return Some((date.to_string(), false));
        };
        let template = match s.lock {
            Lock::Blocks(_) => EN.wallet_coins_moved_about,
            _ => EN.wallet_coins_moved,
        };
        Some((
            fill(template, &[&age, &s.days.to_string()]),
            days >= i64::from(s.margin),
        ))
    }

    /// The wallet sheet file's lines (`docs/BACKUP-FLOW.md` §18.4): a `path` and its `wait` for
    /// each path, then the `unmoved` days, blocks (`-` for 512-second units) and margin, and the
    /// keys that can spend `alone` once the shortest wait ends. Nothing for a wallet with no
    /// relative wait, whose sheet prints as before.
    pub fn sheet_lines(&self) -> String {
        let Some(s) = self.shortest else {
            return String::new();
        };
        let mut out = String::new();
        for p in &self.paths {
            out.push_str(&format!(
                "path: {}\nwait: {}\n",
                keys_text(&p.keys),
                when_text(p)
            ));
        }
        let blocks = match s.lock {
            Lock::Blocks(n) => n.to_string(),
            _ => "-".to_string(),
        };
        out.push_str(&format!("unmoved: {} {blocks} {}\n", s.days, s.margin));
        if let Some(p) = self.paths.get(s.path) {
            out.push_str(&format!("alone: {}\n", keys_text(&p.keys)));
        }
        out
    }
}

/// A whole number with a space between its thousands: `52 560`.
fn spaced(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

/// Key numbers as a list: `2`, `2 and 3`, `1, 2 and 3`.
fn list(keys: &[usize]) -> String {
    let n: Vec<String> = keys.iter().map(|k| (k + 1).to_string()).collect();
    match n.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => fill(EN.wallet_paths_list_and, &[&rest.join(", "), last]),
        None => String::new(),
    }
}

/// The keys a path wants: `Key 1`, `Keys 2 and 3, 2 of 2`.
fn keys_text(keys: &[usize]) -> String {
    match keys {
        [k] => fill(EN.wallet_paths_key, &[&(k + 1).to_string()]),
        _ => {
            let n = keys.len().to_string();
            fill(EN.wallet_paths_keys, &[&list(keys), &n, &n])
        }
    }
}

/// One wait in words.
fn lock_text(lock: Lock) -> String {
    match lock {
        Lock::Blocks(n) => fill(
            EN.wallet_paths_blocks,
            &[&spaced(u64::from(n)), &days_of_blocks(n).to_string()],
        ),
        Lock::Intervals(n) => fill(
            EN.wallet_paths_intervals,
            &[&(u64::from(n) * 512 / DAY).to_string()],
        ),
        Lock::Height(h) => fill(EN.wallet_paths_after_block, &[&spaced(u64::from(h))]),
        Lock::Time(t) => {
            let (y, m, d) = faraday_crypto::date::civil_from_days(i64::from(t / 86_400));
            fill(
                EN.wallet_paths_after_date,
                &[&format!("{y:04}-{m:02}-{d:02}")],
            )
        }
        Lock::Preimage => EN.wallet_paths_preimage.to_string(),
    }
}

/// When a path can spend: `Any time`, or its waits.
fn when_text(path: &SpendPath) -> String {
    if path.locks.is_empty() {
        return EN.wallet_paths_any_time.to_string();
    }
    path.locks
        .iter()
        .map(|l| lock_text(*l))
        .collect::<Vec<_>>()
        .join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(keys: &[usize], locks: &[Lock]) -> SpendPath {
        SpendPath {
            keys: keys.to_vec(),
            locks: locks.to_vec(),
        }
    }

    /// A wallet spent by key 1 at any time, or by key 2 once `wait` has passed.
    fn recovery(wait: Lock) -> Waits {
        Waits::of_paths(vec![path(&[0], &[]), path(&[1], &[wait])])
    }

    /// Invariant: A recovery path of 52 560 blocks reads as about 365 days, and the coins are to be moved within about 328 days of arriving: 90 % of the wait, rounded down.
    /// Regression: The margin was worked out from the days already rounded, or rounded up, so a person was told to wait longer than the wait allows.
    /// Owner: domain
    #[test]
    fn a_wait_of_52_560_blocks_is_moved_within_about_328_days() {
        let w = recovery(Lock::Blocks(52_560));
        assert_eq!(w.shortest.map(|s| (s.days, s.margin)), Some((365, 328)));
        assert_eq!(
            w.margin_text(),
            Some(fill(EN.wallet_paths_within_about, &["328"]))
        );
    }

    /// Invariant: A wait in 512-second units reads in whole days without "about", since the network counts it by time, and its margin is 90 % of it in whole days.
    /// Regression: A wait counted by time was told as an estimate in blocks.
    /// Owner: domain
    #[test]
    fn a_wait_in_512_second_units_is_told_in_days_without_about() {
        // 6 075 units of 512 seconds: exactly 36 days.
        let w = recovery(Lock::Intervals(6_075));
        assert_eq!(w.shortest.map(|s| (s.days, s.margin)), Some((36, 32)));
        assert_eq!(w.margin_text(), Some(fill(EN.wallet_paths_within, &["32"])));
        let (row, warn) = w.moved("2026-01-01", "2026-02-02").unwrap_or_default();
        let age = crate::age::age_text("2026-01-01", "2026-02-02").unwrap_or_default();
        assert_eq!(row, fill(EN.wallet_coins_moved, &[&age, "36"]));
        assert!(warn, "32 days reach the margin");
    }

    /// Invariant: Of several relative waits the shortest sets the margin, whichever unit each counts in, and a wallet with only an absolute wait has no Spend paths group and no margin.
    /// Regression: The first wait found set the margin, or an absolute wait was given one, though moving coins does not change it.
    /// Owner: domain
    #[test]
    fn the_shortest_relative_wait_sets_the_margin_and_an_absolute_one_none() {
        let both = Waits::of_paths(vec![
            path(&[0], &[Lock::Blocks(52_560)]),
            path(&[1, 2], &[Lock::Intervals(6_075)]),
        ]);
        assert_eq!(both.shortest.map(|s| s.path), Some(1));
        let after = Waits::of_paths(vec![path(&[0], &[]), path(&[1], &[Lock::Height(900_000)])]);
        assert!(after.rows().is_empty());
        assert_eq!(after.margin_text(), None);
        assert_eq!(after.moved("2026-01-01", "2026-02-02"), None);
        assert_eq!(after.sheet_lines(), "");
    }

    /// Invariant: Coins last moved warns once the age in days reaches the margin, and with the clock not checked it is the date alone, never warning.
    /// Regression: The row warned only after the wait itself had ended, when the recovery keys could already spend.
    /// Owner: domain
    #[test]
    fn coins_last_moved_warns_from_the_margin_on() {
        let w = recovery(Lock::Blocks(52_560));
        // 2026-01-20 to 2026-12-14 is 328 days.
        let (_, warn) = w.moved("2026-01-20", "2026-12-14").unwrap_or_default();
        assert!(warn, "328 days reach the margin");
        let (_, warn) = w.moved("2026-01-21", "2026-12-14").unwrap_or_default();
        assert!(!warn, "327 days do not");
        assert_eq!(
            w.moved("2026-01-20", ""),
            Some(("2026-01-20".to_string(), false))
        );
    }

    /// Invariant: The wallet sheet file names each path and its wait, the days and blocks after which coins left unmoved can be spent, the margin, and the keys that can then spend alone, in the lines the sheet's PDF reads.
    /// Regression: The sheet carried no line for the recovery path, so a printed sheet did not say when the heir's keys could spend.
    /// Owner: domain
    #[test]
    fn the_sheet_lines_state_each_path_and_the_unmoved_days() {
        let w = recovery(Lock::Blocks(52_560));
        let sheet = w.sheet_lines();
        let lines: Vec<(&str, &str)> = sheet
            .lines()
            .map(|l| l.split_once(": ").unwrap_or((l, "")))
            .collect();
        let rows = w.rows();
        assert_eq!(
            lines,
            [
                ("path", rows[0].0.as_str()),
                ("wait", rows[0].1.as_str()),
                ("path", rows[1].0.as_str()),
                ("wait", rows[1].1.as_str()),
                ("unmoved", "365 52560 328"),
                ("alone", rows[1].0.as_str()),
            ]
        );
    }
}
