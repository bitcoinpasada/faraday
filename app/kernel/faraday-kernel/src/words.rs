//! Refusals and the wording (03 §10).

use faraday_bip::keys::Fingerprint;
use faraday_port::Failure;
use faraday_text::Text;

use crate::cx::Show;
use crate::message::{Never, Public};

/// A typed value the person is told about. Implemented in the feature's `present` module, by an
/// exhaustive match. Object-safe: a `Note` boxes one. Worded only where a `Show` is, so never in
/// `update`.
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
pub enum Line {
    /// A line known at compile time.
    Fixed(&'static str),
    /// A line filled at run time.
    Filled(Text),
}

/// A refusal: worded, and how a control it refuses is drawn.
pub trait Refused: Worded + Public {
    /// How the refusal is drawn.
    fn drawn(&self) -> Drawn {
        Drawn::Dimmed
    }
}

/// How a refused control is drawn. The presentation kernel maps it to the kit's own, since the
/// kernel may not name the kit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Drawn {
    /// The refused control is drawn dimmed.
    Dimmed,
    /// The refused control keeps its usual look.
    AsUsual,
}

/// The kernel words `port::Failure` once, so a failed read or write reads alike everywhere.
impl Worded for Failure {
    fn words(&self, show: &Show<'_>) -> Line {
        failure_words(self, show.strings())
    }
}

/// The words of a failed ask, for a line that has the strings but no `Show` (the scan sheet's).
#[must_use]
pub fn failure_words(failure: &Failure, s: &'static faraday_strings::Strings) -> Line {
    match failure {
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

/// A refusal of nothing: a feature with no refusal of its own says `type Refusal = Never` (A45).
impl Worded for Never {
    fn words(&self, _show: &Show<'_>) -> Line {
        match *self {}
    }
}

impl Refused for Never {}

/// Which of the kernel's own refusals a message takes (A26, A32), from `Feature::allow`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Allow {
    practice: Option<Drawn>,
    busy: bool,
}

impl Allow {
    /// Taken in Practice and while busy: an answer, a tick, Back and Cancel, the eye.
    pub const ALWAYS: Allow = Allow {
        practice: None,
        busy: false,
    };
    /// Refused in Practice, the control drawn dimmed: the press would make a secret a person
    /// could take away (A32).
    pub const NOT_IN_PRACTICE: Allow = Allow {
        practice: Some(Drawn::Dimmed),
        busy: false,
    };
    /// Refused in Practice, the control drawn as usual: an eye or a Show button (A32).
    pub const NOT_IN_PRACTICE_AS_USUAL: Allow = Allow {
        practice: Some(Drawn::AsUsual),
        busy: false,
    };
    /// Refused while the feature is busy (`Feature::busy`, A26).
    pub const NOT_WHILE_BUSY: Allow = Allow {
        practice: None,
        busy: true,
    };
    /// Refused in Practice (drawn dimmed) and while busy.
    pub const NOT_IN_PRACTICE_NOR_BUSY: Allow = Allow {
        practice: Some(Drawn::Dimmed),
        busy: true,
    };

    /// How the control is drawn when Practice refuses it; `None` where Practice takes it.
    pub fn in_practice(self) -> Option<Drawn> {
        self.practice
    }

    /// Whether the message is refused while the feature is busy.
    pub fn refused_while_busy(self) -> bool {
        self.busy
    }

    /// The kernel's refusal of a message so marked, in Practice (`practice`) or while the feature
    /// is busy (`busy`, read only where the mark asks it): Practice first.
    pub fn withheld(self, practice: bool, busy: impl FnOnce() -> bool) -> Option<Withheld> {
        if practice && let Some(drawn) = self.practice {
            return Some(Withheld::Practice(drawn));
        }
        (self.busy && busy()).then_some(Withheld::Busy)
    }
}

/// The kernel's own refusal (A26, A32): one line for each, the same in every feature.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Withheld {
    /// Practice makes no secret a person could take away; drawn as `allow` said.
    Practice(Drawn),
    /// The feature waits on what it began.
    Busy,
}

impl crate::__private::Sealed for Withheld {}
impl Public for Withheld {}

impl Worded for Withheld {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Withheld::Practice(_) => Line::Fixed(show.strings().practice_refused),
            Withheld::Busy => Line::Fixed(show.strings().flow_refused_running),
        }
    }
}

impl Refused for Withheld {
    fn drawn(&self) -> Drawn {
        match self {
            Withheld::Practice(drawn) => *drawn,
            Withheld::Busy => Drawn::Dimmed,
        }
    }
}
