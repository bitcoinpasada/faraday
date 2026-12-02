//! Refusals and the wording (03 §10).

use faraday_bip::keys::Fingerprint;
use faraday_port::Failure;
use faraday_text::Text;

use crate::cx::Show;
use crate::message::Public;

/// A typed value the person is told about. Implemented in the feature's `present` module, by an
/// exhaustive match. Object-safe: a `Note` boxes one. Worded only where a `Show` is, so never in
/// `update`.
/// A value that says itself as a line.
pub trait Worded: Send + 'static {
    /// The line, in the product's language.
    fn words(&self, show: &Show<'_>) -> Line;
    /// The key this note is about, where it names one (a key added): a note naming a key that
    /// is removed is withdrawn (`Fx::DropNotes`). No other note names one.
    fn names_key(&self) -> Option<Fingerprint> {
        None
    }
}

/// `Filled` is `faraday_strings::fill` of a template.
/// A line of text.
pub enum Line {
    /// A line known at compile time.
    Fixed(&'static str),
    /// A line filled at run time.
    Filled(Text),
}

/// A refusal: worded, and how a control it refuses is drawn.
/// A refusal.
pub trait Refused: Worded + Public {
    /// How the refusal is drawn.
    fn drawn(&self) -> Drawn {
        Drawn::Dimmed
    }
}

/// How a refused control is drawn. The presentation kernel maps it to the kit's own, since the
/// kernel may not name the kit.
/// How a refusal is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Drawn {
    /// Dimmed.
    Dimmed,
    /// As usual.
    AsUsual,
}

/// The kernel words `port::Failure` once, so a failed read or write reads alike everywhere.
impl Worded for Failure {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Failure::Unsupported => Line::Fixed(s.storage_no_host_read),
            Failure::Unavailable | Failure::Adapter | Failure::Empty | Failure::Os(_) => {
                Line::Fixed(s.fat_io)
            }
            Failure::Busy => Line::Fixed(s.storage_stick_busy),
            Failure::Silent => Line::Fixed(s.storage_disk_silent),
            Failure::Gone => Line::Fixed(s.disk_gone),
            Failure::TooLarge => Line::Fixed(s.fat_too_large),
            Failure::NoRoom => Line::Fixed(s.fat_full),
            Failure::ReadOnly => Line::Fixed(s.files_read_only),
            Failure::NotFat => Line::Fixed(s.fat_boot_signature),
            Failure::Malformed => Line::Fixed(s.storage_answer_malformed),
            Failure::Declined => Line::Fixed(s.files_denied),
            Failure::LeftBehind(name) => Line::Filled(name.clone()),
        }
    }
}
