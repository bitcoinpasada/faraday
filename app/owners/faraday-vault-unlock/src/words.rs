//! What Unlock says when it stops: the vault pages' one wording (`faraday_present::unlock_why`),
//! from the facts the import is told of the same try, and a wrong passphrase in Unlock's own words.

use faraday_kernel::feature::UnlockAnswer;
use faraday_strings::Strings;
use faraday_text::Text;

use crate::problem::Problem;

/// The line the page shows for why an unlock stopped.
pub fn problem_line(p: &Problem, noun: &str, s: &Strings) -> Text {
    match (p, p.answer()) {
        (_, UnlockAnswer::Refused(why)) => faraday_present::unlock_why(&why, noun, s),
        // A wrong passphrase is the one problem that is no refusal (`Problem::answer`).
        (Problem::Wrong { key_file: true }, _) => Text::of(s.vault_error_wrong_key_file),
        _ => Text::of(s.vault_error_wrong),
    }
}
