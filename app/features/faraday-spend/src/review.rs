//! Where a check stops a spend's Review (`main`'s `review.rs`, F136): why it does not go on, and
//! which warnings stop signing with no way past.

use faraday_psbt::{Inspection, Level, Warning, WarningKind as K};
use faraday_strings::Strings;

/// Why Review does not go on.
#[derive(PartialEq, Eq, faraday_kernel::Public)]
pub enum Stop {
    /// Every warning that stops is a lock not yet met.
    Timelock,
    /// Every warning that stops is a wallet not registered: its way on is the registered wallet
    /// (F135).
    Register,
    /// A transaction nothing signs.
    Refused,
    /// A holdable danger not yet held (F136).
    HoldFirst,
}

impl Stop {
    /// Said in the strings file's words.
    #[must_use]
    pub fn words(&self, s: &'static Strings) -> &'static str {
        match self {
            Stop::Timelock => s.step_review_timelock,
            Stop::Register => s.step_review_register,
            Stop::Refused => s.step_review_refused,
            Stop::HoldFirst => s.step_review_hold_first,
        }
    }
}

/// Whether a warning stops Sign with no way past it: a blocked one, or a danger that is neither
/// holdable nor the absence of a key taking part.
fn warning_stops(w: &Warning) -> bool {
    match w.level {
        Level::Blocked => true,
        Level::Danger => !w.kind.is_holdable() && w.kind != K::NoParticipatingKey,
        _ => false,
    }
}

/// Whether the inspection holds a warning that stops Sign with no way past it (the `stops` of
/// [`review_stop`]); a fee not yet held is not one.
#[must_use]
pub fn sign_is_stopped(inspection: &Inspection) -> bool {
    inspection.warnings.iter().any(warning_stops)
}

/// Why Review does not go on, from the inspection as it is: a transaction nothing signs, said with
/// what to do instead, or a holdable danger not yet held (F136). No key here taking part is no
/// stop: the spend goes on to collect the signatures made elsewhere.
#[must_use]
pub fn review_stop(inspection: &Inspection, held: &[K]) -> Option<Stop> {
    let stopping: Vec<&K> = inspection
        .warnings
        .iter()
        .filter(|w| warning_stops(w))
        .map(|w| &w.kind)
        .collect();
    let all = |f: fn(&K) -> bool| !stopping.is_empty() && stopping.iter().all(|k| f(k));
    if all(|k| matches!(k, K::TimelockNotMet { .. })) {
        Some(Stop::Timelock)
    } else if all(|k| *k == K::WalletNotRegistered) {
        Some(Stop::Register)
    } else if !stopping.is_empty() {
        Some(Stop::Refused)
    } else if inspection.holdable().iter().any(|k| !held.contains(k)) {
        Some(Stop::HoldFirst)
    } else {
        None
    }
}
