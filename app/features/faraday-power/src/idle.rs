//! The idle lock: what `main`'s `idle_tick` (`state.rs:2572`) and `lock_at` (`idle.rs:153`) do,
//! run once each wall second from `Notice::Facts(Time)`.

use faraday_kernel::{Ctx, Effects, End, Top, View};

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

/// The milliseconds without input: from the later of this build's first second and the last
/// input, and the idle time the lock before this build carried until input comes (`main`'s
/// `Idle::ms`).
pub(crate) fn idle_ms(state: &State, view: &View<'_>) -> u64 {
    let since = state.since().unwrap_or(view.clock.now_ms);
    let carried = if view.clock.last_input_ms > since {
        0
    } else {
        state.carried_ms()
    };
    here_ms(state, view).saturating_add(carried)
}

/// The milliseconds without input in this build alone: what the warning and the idle lock count.
/// The time a lock carried counts toward the power-off only, or what this build comes to hold
/// with no one there (a stick's files listed at the start) would lock it again at once, and the
/// next build too.
fn here_ms(state: &State, view: &View<'_>) -> u64 {
    let now = view.clock.now_ms;
    let since = state.since().unwrap_or(now);
    now.saturating_sub(since.max(view.clock.last_input_ms))
}

/// The idle time the power-off comes after, where the device will power off by itself: offline,
/// nothing lockable, no file waiting and no step flow on screen (`main`'s `idle_off_at`,
/// `stick/settings.rs:414`, its `flow_screen` read as `Facts::flow_shown`).
pub(crate) fn power_off_ms(view: &View<'_>, files_wait: bool) -> Option<u64> {
    (view.settings.idle_off_min > 0
        && !view.mode.online
        && !view.facts.holds.any()
        && !files_wait
        && !view.facts.flow_shown)
        .then(|| u64::from(view.settings.idle_off_min) * MINUTE)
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
        state.set_carried_ms(0);
        return Effects::none();
    }
    state.set_since(since);
    // Input since this build began ends the idle time the lock before it carried (`main`'s
    // `Idle::input`); until then it counts on.
    if view.clock.last_input_ms > since {
        state.set_carried_ms(0);
    }
    let (idle, here) = (idle_ms(state, view), here_ms(state, view));
    let at = lock_at(view.settings.idle_lock_min);
    // Input starts every one-time step over (no warning comes sooner than this).
    if idle < FRESH_MS {
        state.set_masked(false);
        state.set_ending(false);
    }
    let held = lock_held(view);
    // Whether a lock would wipe anything (`main`'s `lockable`, `idle.rs:181`).
    let lockable = view.facts.holds.any();
    if held {
        // Words on show are put away once at the warning time; the flow and its key stay.
        if let Some((warn, _)) = at
            && here >= warn
            && !state.masked()
        {
            state.set_masked(true);
            return Effects::none().out(Out::Top(Top::Hide));
        }
        return Effects::none();
    }
    if let Some((warn, lock_ms)) = at
        && here >= warn
        && lockable
        && !state.ending()
    {
        if here < lock_ms {
            return warn_up(state, here);
        }
        // No one is there to ask: the lock goes ahead, and an open vault's changes with no seed
        // to seal them are lost, as the warning before it said. It is no mode change: the sheet
        // that asked for one ends with it (`state.rs:2641`).
        state.set_ending(true);
        state.set_idle_at_lock(Some(idle));
        return give_up(state, true).and(lock(state, true, true));
    }
    // Powered off after the idle time with nothing to lose (`state.rs:2655`): offline, nothing
    // lockable, no step flow on screen and the Outbox empty. A file waiting keeps the Locked sheet
    // up and the device on.
    let off = view.settings.idle_off_min;
    if off > 0
        && idle >= u64::from(off) * MINUTE
        && !view.mode.online
        && !lockable
        && !view.facts.flow_shown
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

/// Whether the idle lock holds off (`main`'s `lock_held`, `in_progress.rs:1130`): a Make a new
/// wallet flow begun with its keys kept nowhere, and nothing else: a key held for its backup is
/// idle-locked like any other. A state sets `Holds::holds_idle_off` for it (`faraday-create`'s), worked
/// out where the flow's state lives; the Lock sheet's ask (`lock_asks`) reads the same fact, as
/// `main`'s `lock_ends_create` does.
fn lock_held(view: &View<'_>) -> bool {
    view.facts.holds.holds_idle_off
}

/// The idle warning comes up over any sheet but a lock's own (a code on the QR sheet goes too),
/// and the sheet under it is remembered; every secret on show goes off the screen once
/// (`state.rs:2606`).
fn warn_up(state: &mut State, idle: u64) -> Fx {
    if matches!(
        state.sheet(),
        Some(Which::LockAsk | Which::Stick { .. } | Which::Locked)
    ) {
        return Effects::none();
    }
    // Already up: what a page showed since the last input goes off the screen once more.
    if state.sheet() == Some(Which::IdleWarn) {
        if state.masked() {
            return Effects::none();
        }
        state.set_masked(true);
        return Effects::none().out(Out::Top(Top::Hide));
    }
    state.set_masked(true);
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
    use faraday_kernel::{FactsChanged, Feature, Holds, JobKind, Lock, Notice};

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

    /// Invariant: A key held for its backup is idle-locked like any other: the warning comes and the lock follows; only a Make a new wallet flow with its keys kept nowhere holds the idle lock off, and that flag is `Holds::holds_idle_off`.
    /// Regression: A held key keeps the device from ever locking, so it stays in memory while the person is away.
    /// Owner: app
    /// Holds: main `in_progress.rs:1130` (`lock_held` is the Create flow alone) and `state.rs:2572`.
    #[test]
    fn a_key_held_for_its_backup_is_idle_locked() {
        let view = |now| {
            TestView::device()
                .with_holds(kept())
                .with_key(faraday_testkit::test_seeds()[0])
                .with_held_key()
                .with_now(now)
        };
        let mut state = State::new(None);
        let _ = tick_at(&mut state, &view(0));
        let warned = tick_at(&mut state, &view(25 * MIN)).outs;
        assert!(hid(&warned));
        assert_eq!(state.sheet(), Some(Which::IdleWarn));
        assert!(locked_idle(&tick_at(&mut state, &view(30 * MIN)).outs));
    }

    /// Invariant: The idle warning put away brings back the sheet it came over, and the warning that comes again after input hides what is on show again.
    /// Regression: The Power sheet is lost under a warning, or a second warning leaves what a page showed since on the screen (main 8e682d57c).
    /// Owner: app
    /// Holds: main `idle.rs:174` (`put_away_idle_warning`) and `state.rs:2606` (`secrets_off_screen` at every warning).
    #[test]
    fn the_warning_put_away_brings_back_its_sheet_and_the_next_one_hides_again() {
        let view = |now, input| {
            TestView::device()
                .with_holds(kept())
                .with_last_input(input)
                .with_now(now)
        };
        let mut state = State::new(Some(Which::Power));
        let _ = tick_at(&mut state, &view(0, 0));
        assert!(hid(&tick_at(&mut state, &view(25 * MIN, 0)).outs));
        assert_eq!(state.sheet(), Some(Which::IdleWarn));
        // Once per input: the next second says nothing more.
        assert!(
            tick_at(&mut state, &view(25 * MIN + 1000, 0))
                .outs
                .is_empty()
        );

        let _ = run_away(&mut state);
        assert_eq!(state.sheet(), Some(Which::Power));
        assert_eq!(state.under(), None);

        // Input at 26 minutes, then a quiet stretch to the warning again.
        let _ = tick_at(&mut state, &view(26 * MIN + 1000, 26 * MIN));
        assert!(
            tick_at(&mut state, &view(26 * MIN + 40_000, 26 * MIN))
                .outs
                .is_empty()
        );
        assert!(hid(&tick_at(&mut state, &view(51 * MIN, 26 * MIN)).outs));
        assert_eq!(state.sheet(), Some(Which::IdleWarn));
        assert_eq!(state.under(), Some(Which::Power));
    }

    fn run_away(state: &mut State) -> Seen<crate::Msg, Out> {
        let view = TestView::device();
        seen(Power::update(
            state,
            crate::Msg::Press(crate::Press::Away),
            &view.ctx(),
        ))
    }

    /// Invariant: The idle lock holds off while a state sets the hold-off flag; a lost-changes ask alone does not hold it off, and the lock fires.
    /// Regression: The idle lock holds on any named loss, so a vault's unsealed changes stop it, or it ignores the flag and wipes a new wallet's keys that exist nowhere else.
    /// Owner: app
    #[test]
    fn only_the_hold_off_flag_holds_the_idle_lock_off() {
        let keys = Holds {
            asks_first: faraday_kernel::Losses::one(faraday_kernel::Loss::new("test.loss", |s| {
                s.flow_loss_key_nowhere
            })),
            holds_idle_off: true,
            ..Holds::NONE
        };
        let vault = Holds {
            asks_first: faraday_kernel::Losses::one(faraday_kernel::Loss::new("test.vault", |s| {
                s.flow_loss_vault_changes
            })),
            ..Holds::NONE
        };
        let idles = |hold: Holds| {
            let mut state = State::new(None);
            let at = |now| {
                TestView::device()
                    .with_idle(30, 60)
                    .with_holds(hold)
                    .with_now(now)
            };
            let _ = tick_at(&mut state, &at(0));
            locked_idle(&tick_at(&mut state, &at(40 * MIN)).outs)
        };
        assert!(!idles(keys));
        assert!(idles(vault), "a loss alone does not hold the idle lock off");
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
        // Something held with the idle lock set to never: no power-off, and no lock either.
        let (outs, _) = off(&|| TestView::device().with_idle(0, 60).with_holds(kept()));
        assert!(outs.is_empty());
        let (outs, state) = off(&|| TestView::device().with_outbox_file());
        assert!(!outs.iter().any(|o| matches!(o, Out::Top(Top::End(_)))));
        assert_eq!(state.sheet(), Some(Which::Locked));
    }

    /// Invariant: An idle lock carries the idle time it came after, and the build after it powers off at the idle power-off time counted from the last input, not from its own start; input ends the carried time.
    /// Regression: The device waits the full power-off time again after the lock, or counts the carried time after the person has touched it.
    /// Owner: app
    /// Holds: main `idle.rs:66-90` (`Idle::ms` across `followed_lock`, reset by `input`).
    #[test]
    fn the_power_off_counts_on_from_the_idle_lock() {
        let mut locking = State::new(None);
        let view = |now| {
            TestView::device()
                .with_idle(30, 60)
                .with_holds(kept())
                .with_now(now)
        };
        let _ = tick_at(&mut locking, &view(0));
        let outs = tick_at(&mut locking, &view(30 * MIN)).outs;
        assert!(locked_idle(&outs));
        assert_eq!(locking.idle_at_lock(), Some(30 * MIN));

        let mut next = State::after_lock(crate::Locked::Idle(30 * MIN));
        let quiet = |now| TestView::device().with_idle(30, 60).with_now(now);
        assert!(tick_at(&mut next, &quiet(5000)).outs.is_empty());
        assert!(tick_at(&mut next, &quiet(5000 + 29 * MIN)).outs.is_empty());
        let outs = tick_at(&mut next, &quiet(5000 + 30 * MIN)).outs;
        assert!(matches!(
            outs.as_slice(),
            [Out::Top(Top::End(End::PowerOff))]
        ));

        // Input after the build began: the count starts over.
        let mut touched = State::after_lock(crate::Locked::Idle(30 * MIN));
        let _ = tick_at(&mut touched, &quiet(5000));
        let outs = tick_at(
            &mut touched,
            &quiet(5000 + 30 * MIN).with_last_input(5000 + 10 * MIN),
        )
        .outs;
        assert!(outs.is_empty());
        assert_eq!(touched.carried_ms(), 0);
    }

    /// Invariant: The idle warning sheet says the whole minutes without input it came up at, unchanged while it is up, and the minutes to the lock.
    /// Regression: The warning shows no countdown, or a minute count that changes under the person's eyes.
    /// Owner: app
    /// Holds: main `sheets.rs:1705-1755` (`idle_warn_sheet`, `idle_warn_no_input`).
    #[test]
    fn the_warning_says_the_minutes_without_input_and_to_the_lock() {
        let mut state = State::new(None);
        let view = |now| {
            TestView::device()
                .with_idle(30, 60)
                .with_holds(kept())
                .with_now(now)
        };
        let _ = tick_at(&mut state, &view(0));
        let _ = tick_at(&mut state, &view(26 * MIN));
        assert_eq!(state.warn_min(), 26);
        let said = view(27 * MIN).showing(|view, show| {
            let model = <Power as faraday_present::Present>::present(&state, view, show);
            let sheet = model.sheet.expect("the warning is up").sheet;
            sheet
                .body
                .0
                .iter()
                .filter_map(|b| match b {
                    faraday_organisms::content::Block::Fact { label, .. } => {
                        Some(label.as_str().to_owned())
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        });
        let t = &faraday_strings::EN;
        let minutes = |n: u64| format!("{n} {}", t.idle_warn_minutes);
        let line = faraday_strings::fill(t.idle_warn_no_input, &[&minutes(26), &minutes(30)]);
        assert!(said.contains(&line), "{said:?}");
    }

    /// Invariant: While a new wallet's keys are kept nowhere, what is on show is put away once at the warning time, and the device neither warns nor locks.
    /// Regression: The seed words stay on screen while the person is away, are put away every second, or the lock wipes keys that exist nowhere else (main 4f273508a).
    /// Owner: app
    #[test]
    fn a_held_off_idle_lock_still_puts_the_secrets_away_once() {
        let held = Holds {
            holds_idle_off: true,
            ..kept()
        };
        let view = |now| {
            TestView::device()
                .with_idle(30, 60)
                .with_holds(held)
                .with_now(now)
        };
        let mut state = State::new(None);
        let _ = tick_at(&mut state, &view(0));
        assert!(tick_at(&mut state, &view(25 * MIN - 1000)).outs.is_empty());
        let warned = tick_at(&mut state, &view(25 * MIN)).outs;
        assert!(matches!(warned.as_slice(), [Out::Top(Top::Hide)]));
        assert!(tick_at(&mut state, &view(25 * MIN + 1000)).outs.is_empty());
        assert!(tick_at(&mut state, &view(40 * MIN)).outs.is_empty());
        assert_eq!(state.sheet(), None);
    }

    /// Invariant: The idle lock goes ahead over the Lock sheet of a mode change, which no warning covers, and gives the asked mode up.
    /// Regression: A mode change left waiting keeps the device from locking, or its asked mode outlives the idle lock.
    /// Owner: app
    /// Holds: main `state.rs:2641`.
    #[test]
    fn the_idle_lock_over_a_mode_change_sheet_locks_and_gives_the_mode_up() {
        let view = |now| {
            TestView::device()
                .with_idle(30, 60)
                .with_holds(kept())
                .with_now(now)
        };
        let mut state = State::new(Some(Which::LockAsk));
        state.set_mode_change(Some(2));
        let _ = tick_at(&mut state, &view(0));
        assert!(tick_at(&mut state, &view(25 * MIN)).outs.is_empty());
        let outs = tick_at(&mut state, &view(30 * MIN)).outs;
        assert!(outs.iter().any(|o| matches!(o, Out::Top(Top::ModeCancel))));
        assert!(locked_idle(&outs));
    }

    /// Invariant: A warning still up when input came and the time ran out again puts what is on show away again, once.
    /// Regression: A page shown since the input stays on screen under the warning, or is hidden again every second.
    /// Owner: app
    /// Holds: main `state.rs:2606` (`secrets_off_screen` at every warning).
    #[test]
    fn a_warning_left_up_hides_again_once_after_input() {
        let view = |now, input| {
            TestView::device()
                .with_idle(30, 60)
                .with_holds(kept())
                .with_last_input(input)
                .with_now(now)
        };
        let mut state = State::new(None);
        let _ = tick_at(&mut state, &view(0, 0));
        assert!(hid(&tick_at(&mut state, &view(25 * MIN, 0)).outs));
        // Input that did not put the warning away, then the time runs out again.
        let _ = tick_at(&mut state, &view(26 * MIN, 26 * MIN));
        let again = tick_at(&mut state, &view(51 * MIN, 26 * MIN)).outs;
        assert!(matches!(again.as_slice(), [Out::Top(Top::Hide)]));
        assert!(
            tick_at(&mut state, &view(51 * MIN + 1000, 26 * MIN))
                .outs
                .is_empty()
        );
    }
}
