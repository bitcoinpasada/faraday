//! What zeroing says, kept in a form that holds no failure code or medium of the port: the
//! words of a failure depend on its kind alone, so a kind is all that is kept (`Said` itself is
//! not `Public`, as `faraday_port::Failure` and `Medium` are not).

use faraday_kernel::Public;
use faraday_port::Failure;
use faraday_port::values::Medium;
use faraday_text::Text;
use faraday_zeroing::{Said, Why};

/// A failure by its kind.
#[derive(Public, PartialEq, Eq)]
pub enum Fail {
    Unsupported,
    Io,
    Busy,
    Silent,
    Gone,
    TooLarge,
    NoRoom,
    ReadOnly,
    NotFat,
    Malformed,
    Declined,
    LeftBehind(Text),
}

impl From<&Failure> for Fail {
    fn from(failure: &Failure) -> Fail {
        match failure {
            Failure::Unsupported => Fail::Unsupported,
            Failure::Unavailable | Failure::Adapter | Failure::Empty | Failure::Os(_) => Fail::Io,
            Failure::Busy => Fail::Busy,
            Failure::Silent => Fail::Silent,
            Failure::Gone => Fail::Gone,
            Failure::TooLarge => Fail::TooLarge,
            Failure::NoRoom => Fail::NoRoom,
            Failure::ReadOnly => Fail::ReadOnly,
            Failure::NotFat => Fail::NotFat,
            Failure::Malformed => Fail::Malformed,
            Failure::Declined => Fail::Declined,
            Failure::LeftBehind(name) => Fail::LeftBehind(name.clone()),
        }
    }
}

impl Fail {
    fn failure(&self) -> Failure {
        match self {
            Fail::Unsupported => Failure::Unsupported,
            Fail::Io => Failure::Unavailable,
            Fail::Busy => Failure::Busy,
            Fail::Silent => Failure::Silent,
            Fail::Gone => Failure::Gone,
            Fail::TooLarge => Failure::TooLarge,
            Fail::NoRoom => Failure::NoRoom,
            Fail::ReadOnly => Failure::ReadOnly,
            Fail::NotFat => Failure::NotFat,
            Fail::Malformed => Failure::Malformed,
            Fail::Declined => Failure::Declined,
            Fail::LeftBehind(name) => Failure::LeftBehind(name.clone()),
        }
    }
}

/// Why zeroing stopped.
#[derive(Public, PartialEq, Eq)]
pub enum Stop {
    /// The stick went; `true` for a card.
    Pulled(bool),
    Failed(Fail),
}

/// One line zeroing said.
#[derive(Public, PartialEq, Eq)]
pub enum Told {
    Deleted(Text),
    NameOnly(Text),
    NotDeleted(Text, Fail),
    FreeZeroed(Text),
    PartitionZeroed(Text),
    PartitionPasses(Text, u8),
    Stopped(u32),
    StoppedBy(u32, Stop),
}

impl From<&Said> for Told {
    fn from(said: &Said) -> Told {
        match said {
            Said::Deleted(n) => Told::Deleted(n.clone()),
            Said::NameOnly(n) => Told::NameOnly(n.clone()),
            Said::NotDeleted(n, why) => Told::NotDeleted(n.clone(), why.into()),
            Said::FreeZeroed(l) => Told::FreeZeroed(l.clone()),
            Said::PartitionZeroed(l) => Told::PartitionZeroed(l.clone()),
            Said::PartitionPasses(l, n) => Told::PartitionPasses(l.clone(), *n),
            Said::Stopped(p) => Told::Stopped(*p),
            Said::StoppedBy(p, Why::Pulled(m)) => {
                Told::StoppedBy(*p, Stop::Pulled(matches!(m, Medium::SdCard)))
            }
            Said::StoppedBy(p, Why::Failed(f)) => Told::StoppedBy(*p, Stop::Failed(f.into())),
        }
    }
}

impl Told {
    /// The line as zeroing said it.
    pub(crate) fn said(&self) -> Said {
        match self {
            Told::Deleted(n) => Said::Deleted(n.clone()),
            Told::NameOnly(n) => Said::NameOnly(n.clone()),
            Told::NotDeleted(n, f) => Said::NotDeleted(n.clone(), f.failure()),
            Told::FreeZeroed(l) => Said::FreeZeroed(l.clone()),
            Told::PartitionZeroed(l) => Said::PartitionZeroed(l.clone()),
            Told::PartitionPasses(l, n) => Said::PartitionPasses(l.clone(), *n),
            Told::Stopped(p) => Said::Stopped(*p),
            Told::StoppedBy(p, Stop::Pulled(card)) => Said::StoppedBy(
                *p,
                Why::Pulled(if *card { Medium::SdCard } else { Medium::Stick }),
            ),
            Told::StoppedBy(p, Stop::Failed(f)) => Said::StoppedBy(*p, Why::Failed(f.failure())),
        }
    }
}
