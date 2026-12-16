//! The line under an open vault's name that says how many times it has been sealed and when last
//! (`docs/VAULT.md` §11, `main`'s `seals_line`).

use faraday_crypto::date::civil_from_days;
use faraday_keys::vault::Seals;
use faraday_strings::Strings;
use faraday_text::Text;

const DAY: i64 = 86_400;

/// "Sealed 12 times · last 28 Oct 2026, 14:02": the count the vault was opened with, or the last
/// seal wrote, and the time by the clock of the computer that sealed it, in the person's zone.
/// "Sealed once" where one seal kept no time.
pub(crate) fn line(seals: Seals, zone_min: i16, s: &Strings) -> Text {
    if seals.count == 0 {
        return Text::of(s.vault_not_sealed_yet);
    }
    let times = faraday_present::vault_words::seal_times(seals.count, s);
    let count = Text::fill(s.vault_seals, &[times.as_str()]);
    let when = match seals.last {
        Some(at) => Text::fill(s.vault_sealed_last, &[date(at, zone_min, s).as_str()]),
        None if seals.count == 1 => return count,
        None => Text::of(s.vault_sealed_no_time),
    };
    Text::fill(s.vault_seals_joined, &[count.as_str(), when.as_str()])
}

/// "28 Oct 2026, 14:02" of Unix seconds moved by the zone in minutes east.
fn date(unix: u64, zone_min: i16, s: &Strings) -> Text {
    let local = i64::try_from(unix)
        .unwrap_or(i64::MAX)
        .saturating_add(i64::from(zone_min) * 60);
    let (year, month, day) = civil_from_days(local.div_euclid(DAY));
    let month = s
        .vault_months
        .split(' ')
        .nth(month.saturating_sub(1) as usize)
        .unwrap_or("");
    let time = local.rem_euclid(DAY);
    Text::fill(
        s.vault_sealed_date,
        &[
            Text::num(u64::from(day)).as_str(),
            month,
            Text::num(u64::try_from(year).unwrap_or(0)).as_str(),
            Text::formatted(format_args!("{:02}:{:02}", time / 3600, time % 3600 / 60)).as_str(),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: An open vault's seal line names the count, the last seal's day and time in the person's zone where a clock recorded one, says so where none did, and says no more than the count for one seal with no time.
    /// Regression: The line showed the day of another zone, or a time no clock recorded.
    /// Owner: app
    #[test]
    fn the_seal_line_says_how_often_and_when_last() {
        let en = &faraday_strings::EN;
        let said = |count, last, zone| line(Seals { count, last }, zone, en).as_str().to_owned();
        // 23:32 UTC on the 28th, which is the 29th two hours east.
        let at = Some(1_793_230_320);
        let here = said(12, at, 0);
        assert!(
            here.contains("12") && here.contains("28") && here.contains("23:32"),
            "{here}"
        );
        let east = said(12, at, 120);
        assert!(east.contains("29") && east.contains("01:32"), "{east}");
        assert!(said(3, None, 0).contains(en.vault_sealed_no_time));
        let once = said(1, None, 0);
        assert!(
            once.contains(en.vault_once) && !once.contains(en.vault_sealed_no_time),
            "{once}"
        );
        assert_eq!(said(0, None, 0), en.vault_not_sealed_yet);
    }
}
