//! What the feature tells the person in a toast.

use faraday_kernel::{Line, Public, Show, Worded};
use faraday_port::Text;
use faraday_strings::{EN, Strings};

use crate::facts::Failure;
use crate::release::Judged;

/// Where a file waits to go, mid-sentence, by the medium the device boots from.
pub(crate) fn for_the(card: bool, s: &Strings) -> &'static str {
    if card {
        s.medium_for_the_card_or_stick_inline
    } else {
        s.medium_for_the_stick_inline
    }
}

/// What the person is told.
#[derive(Public)]
pub enum Said {
    /// The clock is not known.
    Clock,
    /// The system gave no randomness.
    NoRandomness,
    /// The keys' crate refused.
    Failed(Failure),
    /// This many enrolment files wait for the stick (`card`: the card or stick).
    Enrolled {
        /// The number of enrolment files.
        n: u32,
        /// Whether they wait for the card rather than the stick.
        card: bool,
    },
    /// The signed image waits for the stick under its own name.
    Signed {
        /// The signed image's name.
        name: Text,
        /// Whether it waits for the card rather than the stick.
        card: bool,
    },
    /// The release check refused the image.
    Refused(Judged),
    /// An image's check: its name and what the signature is.
    Checked(Text),
}

/// What a key, enrolment or signing the keys' crate refused says (`main`'s `error_text`).
pub(crate) fn failure_text(f: Failure) -> &'static str {
    match f {
        Failure::Key => EN.secureboot_error_key,
        Failure::Image => EN.secureboot_error_image,
        Failure::NotRelease => EN.secureboot_error_not_release,
    }
}

/// What the signing page and the hold say of a release check (`main`'s `refusal_text`, and the
/// line of one that passed).
pub(crate) fn judged_line(j: &Judged) -> Line {
    match j {
        Judged::Release(v) => Line::Filled(Text::fill(EN.secureboot_release_boot, &[v.as_str()])),
        Judged::NotImage => Line::Fixed(EN.secureboot_not_an_image),
        Judged::NoSums => Line::Fixed(EN.secureboot_no_release_sums),
        Judged::NotSigned => Line::Fixed(EN.secureboot_sums_not_signed),
        Judged::Older(v, running) => Line::Filled(Text::fill(
            EN.secureboot_older_release,
            &[v.as_str(), running.as_str()],
        )),
        Judged::NoVersion => Line::Fixed(EN.secureboot_no_running_version),
        Judged::NotListed(v) => {
            Line::Filled(Text::fill(EN.secureboot_not_release_boot, &[v.as_str()]))
        }
    }
}

impl Worded for Said {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Said::Clock => Line::Fixed(s.secureboot_this_computer),
            Said::NoRandomness => Line::Fixed(s.no_randomness),
            Said::Failed(f) => Line::Fixed(failure_text(*f)),
            Said::Enrolled { n, card } => Line::Filled(Text::fill(
                s.secureboot_enrolment,
                &[&n.to_string(), for_the(*card, s)],
            )),
            Said::Signed { name, card } => Line::Filled(Text::fill(
                s.secureboot_signed,
                &[name.as_str(), for_the(*card, s)],
            )),
            Said::Refused(j) => judged_line(j),
            Said::Checked(line) => Line::Filled(line.clone()),
        }
    }
}

/// The line a checked image is shown with: its name, then what the check found of its signature.
pub(crate) fn check_line(name: &Text, found: Result<faraday_sb::Check, faraday_sb::Error>) -> Text {
    use faraday_sb::Check;
    let said = match found {
        Ok(Check::Valid) => EN.secureboot_signed_by_vault,
        Ok(Check::OtherSigner) => EN.secureboot_signed_by_other,
        Ok(Check::Altered) => EN.secureboot_changed,
        Ok(Check::Unsigned) => EN.secureboot_not_signed,
        Ok(Check::Unreadable) => EN.secureboot_its_signature,
        Ok(Check::NotRead) => EN.secureboot_signed_not_read,
        Err(e) => failure_text(Failure::from(e)),
    };
    Text::of(&format!("{}: {said}", name.as_str()))
}
