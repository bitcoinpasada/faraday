//! The recovery key's rows on the printed sheet (`docs/STARTER.md` §3.4, §6, F49).

use faraday_port::system::RecoveryKey;
use faraday_strings::{EN, fill};

/// The groups in a recovery key.
const GROUPS: usize = 8;
/// The digits in a group.
const DIGITS: usize = 6;
/// Where the key's line breaks: after its fourth group and that group's `-`. The value column
/// holds about 44 characters, and a line breaks only at a space.
const HALF: usize = GROUPS / 2 * (DIGITS + 1);

/// A recovery key as Windows writes it: eight groups of six digits with `-` between. The port's
/// type holds no check (02 §4.10).
fn well_formed(key: &str) -> bool {
    key.split('-').count() == GROUPS
        && key
            .split('-')
            .all(|g| g.len() == DIGITS && g.bytes().all(|b| b.is_ascii_digit()))
}

/// Adds each key's two rows to the sheet's: the key under its drive, four groups to a line, and
/// its protector's ID, which Windows shows at its recovery screen. False, with nothing to print,
/// where a key is not one. The rows hold the keys: the caller wipes them.
#[must_use]
pub(crate) fn add_rows(rows: &mut Vec<(String, Option<String>)>, keys: &[RecoveryKey]) -> bool {
    for k in keys {
        let key = k.key.as_str();
        let halves = key.split_at_checked(HALF).filter(|_| well_formed(key));
        let Some((first, rest)) = halves else {
            return false;
        };
        // Its whole size from the start, so that it never grows and leaves a copy behind.
        let mut value = String::with_capacity(key.len() + 1);
        value.push_str(first);
        value.push(' ');
        value.push_str(rest);
        rows.push((
            fill(EN.starter_sheet_recovery_key, &[k.drive.as_str()]),
            Some(value),
        ));
        rows.push((
            EN.starter_sheet_recovery_key_id.to_owned(),
            Some(k.id.as_str().to_owned()),
        ));
    }
    true
}

#[cfg(test)]
mod tests {
    use faraday_port::Text;
    use faraday_text::secret::SecretText;

    use super::*;

    const ONE: &str = "111111-222222-333333-444444-555555-666666-777777-888888";
    const TWO: &str = "121212-232323-343434-454545-565656-676767-787878-898989";

    fn key(id: &str, key: &str) -> RecoveryKey {
        RecoveryKey {
            drive: Text::of("C:"),
            id: Text::of(id),
            key: SecretText::of(key),
        }
    }

    /// Invariant: Every recovery key on the sheet is followed by its own protector's ID, whole and unchanged, so the person can tell which one Windows asks for.
    /// Regression: The sheet printed the key without its protector's ID, or could pair a key with another's (main 70162b5b3)
    /// Owner: app
    #[test]
    fn each_key_is_followed_by_its_own_id() {
        let mut rows = Vec::new();
        assert!(add_rows(
            &mut rows,
            &[key("ID-ONE", ONE), key("ID-TWO", TWO)]
        ));
        let values: Vec<String> = rows
            .iter()
            .map(|(_, v)| v.as_deref().unwrap_or("").replace(' ', ""))
            .collect();
        assert_eq!(values, [ONE, "ID-ONE", TWO, "ID-TWO"]);
    }

    /// Invariant: Text that is not a recovery key is never printed as one.
    /// Regression: a key cut short over the elevated copy's pipe reached the sheet, and the person found out at Windows' recovery screen.
    /// Owner: app
    #[test]
    fn what_is_not_a_recovery_key_is_not_printed() {
        for bad in ["", "111111-222222", &ONE[..54], &ONE.replace('1', "x")] {
            assert!(!add_rows(&mut Vec::new(), &[key("ID", bad)]), "{bad}");
        }
    }
}
