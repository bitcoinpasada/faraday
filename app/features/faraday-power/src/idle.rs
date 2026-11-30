//! The idle lock: what `main`'s `idle_tick` (`state.rs:2572`) and `lock_at` (`idle.rs:153`) do,
//! run once each wall second from `Notice::Facts(Time)`.

use faraday_kernel::session::WaitingItem;
use faraday_kernel::{Ctx, Effects, End, Top};

use crate::update::{Fx, end, give_up, lock, show};
use crate::{Out, State, Which};

const MINUTE: u64 = 60_000;

/// How long before the lock the warning comes (`main`'s `IDLE_WARN_MS`).
const WARN_MS: u64 = 5 * MINUTE;

/// Idle for less than this is fresh input: the shortest lock the settings offer warns later.
const FRESH_MS: u64 = 30_000;

/// When the idle warning comes up and when the lock follows, in ms without input, for a lock after
/// `lock_min` minutes; `None` when the session never locks for idleness (`main`'s `lock_at`,
/// `idle.rs:153`): the warning is five minutes before, or half the time where that is less.
#[must_use]
pub(crate) fn lock_at(lock_min: u16) -> Option<(u64, u64)> {
    (lock_min > 0).then(|| {
        let lock = u64::from(lock_min) * MINUTE;
        (lock - WARN_MS.min(lock / 2), lock)
    })
}

/// The idle timers, once a second (`main`'s `idle_tick`, `state.rs:2572`).
pub(crate) fn tick(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let view = &cx.view;
    let now = view.clock.now_ms;
    // The runtime's last input reads 0 until the first one: the count begins at the first
    // second this build saw (`main`'s `ms_starting`).
    let since = state.since().unwrap_or(now);
    // A job that runs holds the idle count (`main`'s `hold_idle`, `compute.rs:465`).
    if !view.running.is_empty() {
        state.set_since(now);
        return Effects::none();
    }
    state.set_since(since);
    let idle = now.saturating_sub(since.max(view.clock.last_input_ms));
    let at = lock_at(view.settings.idle_lock_min);
    // Input starts every one-time step over (no warning comes sooner than this).
    if idle < FRESH_MS {
        state.set_masked(false);
        state.set_ending(false);
    }
    // A key held for its backup: no warning and no lock (`main`'s `lock_held`, begun and kept
    // nowhere; here the session's waiting list, which the Lock sheet does not widen to).
    let held = view
        .session
        .waiting()
        .iter()
        .any(|w| matches!(w, WaitingItem::Held(_)));
    // Whether a lock would wipe anything (`main`'s `lockable`, `idle.rs:181`).
    let lockable = view.facts.holds.any();
    if held {
        // Words on show are put away once at the warning time; the flow and its key stay.
        if let Some((warn, _)) = at
            && idle >= warn
            && !state.masked()
        {
            state.set_masked(true);
            return Effects::none().out(Out::Top(Top::Hide));
        }
        return Effects::none();
    }
    if let Some((warn, lock_ms)) = at
        && idle >= warn
        && lockable
        && !state.ending()
    {
        if idle < lock_ms {
            return warn_up(state, idle);
        }
        // No one is there to ask: the lock goes ahead, and an open vault's changes with no seed
        // to seal them are lost, as the warning before it said. It is no mode change: the sheet
        // that asked for one ends with it (`state.rs:2641`).
        state.set_ending(true);
        return give_up(state, true).and(lock(state, true, true));
    }
    // Powered off after the idle time with nothing to lose (`state.rs:2655`): offline, nothing
    // lockable and the Outbox empty. A file waiting keeps the Locked sheet up and the device on.
    let off = view.settings.idle_off_min;
    if off > 0
        && idle >= u64::from(off) * MINUTE
        && !view.mode.online
        && !lockable
        && !state.ending()
    {
        if view.session.outbox().is_empty() {
            state.set_ending(true);
            return end(state, End::PowerOff);
        }
        if state.sheet().is_none() {
            return show(state, Which::Locked);
        }
    }
    Effects::none()
}

/// The idle warning comes up over any sheet but a lock's own (a code on the QR sheet goes too),
/// and the sheet under it is remembered; every secret on show goes off the screen once
/// (`state.rs:2606`).
fn warn_up(state: &mut State, idle: u64) -> Fx {
    if matches!(
        state.sheet(),
        Some(Which::IdleWarn | Which::LockAsk | Which::Locked)
    ) {
        return Effects::none();
    }
    let under = state.sheet();
    let fx = show(state, Which::IdleWarn);
    state.warn_over(under, idle / MINUTE);
    fx.out(Out::Top(Top::Hide))
}

/// The warning is put away: the sheet it came over comes back.
pub(crate) fn warning_away(state: &mut State) {
    let back = state.under();
    state.show(back);
}


#[cfg(test)]
mod tests {
    use faraday_app_test::{Seen, TestView, seen};
    use faraday_kernel::{FactsChanged, Feature, Holds, JobKind, Lock, Loss, Notice};

    use super::*;
    use crate::Power;

    const MIN: u64 = 60_000;

    /// A key kept: what a lock would wipe.
    fn kept() -> Holds {
        Holds {
            kept: true,
            ..Holds::NONE
        }
    }

    /// One wall second of the runtime at `now_ms`, on the view.
    fn tick_at(state: &mut State, view: &TestView) -> Seen<crate::Msg, Out> {
        seen(Power::notice(
            state,
            &Notice::Facts(FactsChanged::Time),
            &view.ctx(),
        ))
    }

    fn locked_idle(outs: &[Out]) -> bool {
        outs.iter().any(|o| {
            matches!(
                o,
                Out::Top(Top::Lock(Lock {
                    seal: true,
                    idle: true
                }))
            )
        })
    }

    fn hid(outs: &[Out]) -> bool {
        outs.iter().any(|o| matches!(o, Out::Top(Top::Hide)))
    }

    /// Invariant: With a key held and no input, the idle warning comes five minutes before the idle lock, or half the time before it where that is less, over what was on show, and the lock follows at the limit with the idle mark and sealing.
    /// Regression: The warning comes at the lock, or the device locks without the warning, or the lock does not seal.
    /// Owner: app
    /// Holds: main `idle.rs:153` (`lock_at`) and `state.rs:2606-2658` (`idle_tick`).
    #[test]
    fn the_warning_comes_before_the_lock_and_the_lock_follows() {
        for (lock_min, warn_at_ms) in [(30u16, 25 * MIN), (4, 2 * MIN)] {
            let mut state = State::new(Some(Which::Power));
            let first = TestView::device().with_idle(lock_min, 0).with_holds(kept());
            let _ = tick_at(&mut state, &first);
            let before = first.with_now(warn_at_ms - 1000);
            assert!(tick_at(&mut state, &before).outs.is_empty());
            assert_eq!(state.sheet(), Some(Which::Power));

            let at = TestView::device()
                .with_idle(lock_min, 0)
                .with_holds(kept())
                .with_now(warn_at_ms);
            let warned = tick_at(&mut state, &at).outs;
            assert!(hid(&warned));
            assert_eq!(state.sheet(), Some(Which::IdleWarn));
            assert_eq!(state.under(), Some(Which::Power));
            assert_eq!(state.warn_min(), warn_at_ms / MIN);

            let limit = TestView::device()
                .with_idle(lock_min, 0)
                .with_holds(kept())
                .with_now(u64::from(lock_min) * MIN);
            let locked = tick_at(&mut state, &limit).outs;
            assert!(locked_idle(&locked));
            // Begun once.
            assert!(!locked_idle(&tick_at(&mut state, &limit).outs));
        }
    }

    /// Invariant: With nothing held there is no warning and no idle lock.
    /// Regression: An empty device locks and shows the warning to no one.
    /// Owner: app
    /// Holds: main `state.rs:2610` (`lockable`).
    #[test]
    fn nothing_held_gets_no_warning_and_no_lock() {
        let mut state = State::new(None);
        let _ = tick_at(&mut state, &TestView::device());
        let late = TestView::device().with_now(40 * MIN);
        assert!(tick_at(&mut state, &late).outs.is_empty());
        assert_eq!(state.sheet(), None);
    }

    /// Invariant: A job that runs holds the idle count: the lock comes the limit after it ended, not after the person's last input.
    /// Regression: A long seal or stretch is locked over while it runs.
    /// Owner: app
    /// Holds: main `compute.rs:465` (`hold_idle`).
    #[test]
    fn a_running_job_holds_the_idle_count() {
        let mut state = State::new(None);
        let _ = tick_at(&mut state, &TestView::device().with_holds(kept()));
        let busy = TestView::device()
            .with_holds(kept())
            .with_running(JobKind("test.job"))
            .with_now(29 * MIN);
        assert!(tick_at(&mut state, &busy).outs.is_empty());
        let after = TestView::device().with_holds(kept()).with_now(31 * MIN);
        assert!(!locked_idle(&tick_at(&mut state, &after).outs));
        assert_eq!(state.sheet(), None);
        let later = TestView::device().with_holds(kept()).with_now(59 * MIN);
        assert!(locked_idle(&tick_at(&mut state, &later).outs));
    }

    /// Invariant: A key held for its backup gets no warning and no idle lock; the words on show go off the screen once at the warning time.
    /// Regression: The idle lock wipes a key before its backup is written.
    /// Owner: app
    /// Holds: main `state.rs:2587-2600` (`lock_held`, `mask_held_once`).
    #[test]
    fn a_held_key_gets_no_idle_lock() {
        let view = |now| {
            TestView::device()
                .with_holds(kept())
                .with_held_key()
                .with_now(now)
        };
        let mut state = State::new(None);
        let _ = tick_at(&mut state, &view(0));
        let masked = tick_at(&mut state, &view(25 * MIN)).outs;
        assert!(hid(&masked));
        assert!(!locked_idle(&masked));
        assert!(tick_at(&mut state, &view(26 * MIN)).outs.is_empty());
        assert!(tick_at(&mut state, &view(45 * MIN)).outs.is_empty());
        assert_eq!(state.sheet(), None);
    }

    /// Invariant: The device powers off at the idle power-off time only when offline, with nothing lockable and the Outbox empty; a waiting file keeps the Locked sheet up instead.
    /// Regression: The device powers off with a file waiting, over a held key, or in the desktop app.
    /// Owner: app
    /// Holds: main `state.rs:2655-2671`.
    #[test]
    fn power_off_comes_only_where_nothing_would_be_lost() {
        let off = |make: &dyn Fn() -> TestView| {
            let mut state = State::new(None);
            let _ = tick_at(&mut state, &make());
            (tick_at(&mut state, &make().with_now(60 * MIN)).outs, state)
        };
        let (outs, _) = off(&TestView::device);
        assert!(matches!(
            outs.as_slice(),
            [Out::Top(Top::End(End::PowerOff))]
        ));
        let (outs, _) = off(&TestView::demo);
        assert!(outs.is_empty());
        let (outs, _) = off(&|| {
            TestView::device().with_holds(Holds {
                asks_first: Some(Loss("a key kept nowhere")),
                ..Holds::NONE
            })
        });
        assert!(!outs.iter().any(|o| matches!(o, Out::Top(Top::End(_)))));
        let (outs, state) = off(&|| TestView::device().with_outbox_file());
        assert!(!outs.iter().any(|o| matches!(o, Out::Top(Top::End(_)))));
        assert_eq!(state.sheet(), Some(Which::Locked));
    }
}
