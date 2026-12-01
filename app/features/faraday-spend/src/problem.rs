//! What stops a press on the spend, typed (A30: an update forms no text); `words` says it in the
//! strings file's words, where it is shown.

use faraday_port::Text;
use faraday_strings::EN;

use crate::review::Stop;

/// The last refusal or failure of the open spend.
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    /// A step before the one pressed is not done: its place in the steps, from 1.
    FinishFirst(usize),
    /// Review does not go on.
    Stopped(Stop),
    /// Keys made here whose backup is not done: their fingerprints.
    BackupFirst(Vec<String>),
    /// A MuSig2 round needs randomness and the session has none.
    NoRandomness,
    /// No key held here takes part.
    NoSigningKey,
    /// A file collected or a finish refused: the refusal, worded where it was found.
    Refused(Text),
    /// A collected file brings nothing: its name.
    NothingFrom(Text),
    /// The session refused the signing or the signing failed: its words.
    Signing(Text),
}

impl Problem {
    /// Said in the strings file's words.
    #[must_use]
    pub fn words(&self) -> Text {
        match self {
            Problem::FinishFirst(place) => {
                Text::fill(EN.primary_finish_step, &[&Text::num(*place as u64)])
            }
            Problem::Stopped(stop) => Text::of(stop.words()),
            Problem::BackupFirst(fps) => Text::fill(EN.sign_here_backup_first, &[&fps.join(", ")]),
            Problem::NoRandomness => Text::of(EN.no_randomness),
            Problem::NoSigningKey => Text::of(EN.wallet_no_signing_key),
            Problem::NothingFrom(name) => Text::fill(EN.collect_has_nothing, &[name.as_str()]),
            Problem::Refused(t) | Problem::Signing(t) => Text::of(t.as_str()),
        }
    }
}

/// Why an offered file does not open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotOpened {
    NotAPsbt,
    SilentPayments,
}

impl NotOpened {
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            NotOpened::NotAPsbt => EN.start_spend_not_a_psbt,
            NotOpened::SilentPayments => EN.start_spend_silent_payments,
        }
    }
}
