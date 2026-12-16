//! A feature of the app: Lock, Power, the idle lock and warning, held for backup.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod idle;
mod locked;
mod model;
mod msg;
mod page;
mod present;
mod rules;
mod secure_boot;
mod state;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use locked::{LOCKED, Locked};
pub use model::{FailedModel, Model};
pub use msg::{Msg, Out, Press, Which};
pub use state::State;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct Power;

/// The kernel jobs this feature starts: none.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock: the lock state.
pub const CARRY: &[CarryName] = &[LOCKED];
/// The Power sheet's Hold to restart and Hold to leave.
pub(crate) const HOLD_RESTART: Anchor = Anchor {
    scope: "power.HoldRestart",
    n: 5,
};
pub(crate) const HOLD_LEAVE: Anchor = Anchor {
    scope: "power.HoldLeave",
    n: 6,
};
/// The Remove every key sheet's Hold to remove every key.
pub(crate) const HOLD_REMOVE: Anchor = Anchor {
    scope: "power.HoldRemoveKeys",
    n: 7,
};
/// Where a sheet's scroll stands, keyed in the motion store beside the sheet's own anchor.
pub(crate) fn scroll(which: Which) -> Anchor {
    match which {
        Which::LockAsk => SCROLL_LOCK_ASK,
        Which::Locked => SCROLL_LOCKED,
        Which::Power => SCROLL_POWER,
        Which::IdleWarn => SCROLL_IDLE_WARN,
        Which::RemoveKeys => SCROLL_REMOVE_KEYS,
        Which::Stick { .. } => SCROLL_STICK,
    }
}
const SCROLL_LOCK_ASK: Anchor = Anchor {
    scope: "power.Scroll",
    n: 1,
};
const SCROLL_LOCKED: Anchor = Anchor {
    scope: "power.Scroll",
    n: 2,
};
const SCROLL_POWER: Anchor = Anchor {
    scope: "power.Scroll",
    n: 3,
};
const SCROLL_IDLE_WARN: Anchor = Anchor {
    scope: "power.Scroll",
    n: 4,
};
const SCROLL_STICK: Anchor = Anchor {
    scope: "power.Scroll",
    n: 7,
};
const SCROLL_REMOVE_KEYS: Anchor = Anchor {
    scope: "power.Scroll",
    n: 6,
};

/// Where the failed self-test's page's scroll stands.
pub(crate) const FAILED_SCROLL: Anchor = Anchor {
    scope: "power.Scroll",
    n: 5,
};

/// The sheet of a stick that came in while something secret is held.
pub(crate) const STICK: Anchor = Anchor {
    scope: "power.Stick",
    n: 8,
};

/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "power.Lock",
        n: 0,
    },
    Anchor {
        scope: "power.LockAsk",
        n: 1,
    },
    Anchor {
        scope: "power.Locked",
        n: 2,
    },
    Anchor {
        scope: "power.Power",
        n: 3,
    },
    Anchor {
        scope: "power.IdleWarn",
        n: 4,
    },
    Anchor {
        scope: "power.RemoveKeys",
        n: 5,
    },
    STICK,
    HOLD_RESTART,
    HOLD_LEAVE,
    HOLD_REMOVE,
    FAILED_SCROLL,
    SCROLL_LOCK_ASK,
    SCROLL_LOCKED,
    SCROLL_POWER,
    SCROLL_IDLE_WARN,
    SCROLL_REMOVE_KEYS,
    SCROLL_STICK,
];
