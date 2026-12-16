use faraday_kernel::Never;
use faraday_kernel::session::RemoveAll;
use faraday_kernel::{
    Carried, Ctx, Effects, End, FactsChanged, Feature, Lock, Notice, Started, Top, View,
};

use crate::rules::{lock_loses, lock_short};
use crate::{LOCKED, Locked, Msg, Out, Power, Press, State, Which};
use crate::{idle, secure_boot};

/// The highest number a mode asked for has (`Top::ModeLock`).
const MODES: u8 = 4;

pub(crate) type Fx = Effects<Msg, Out>;

/// The sheet comes up.
pub(crate) fn show(state: &mut State, which: Which) -> Fx {
    // Another sheet over a mode change's Lock sheet gives the asked mode up.
    let cancel = give_up(state, which != Which::LockAsk);
    let unlocked = asks_lock(state.sheet()) && !asks_lock(Some(which));
    state.show(Some(which));
    not_locked(cancel.out(Out::Front(Some(which.frame()))), unlocked)
}

/// Whether a sheet asks for a lock: the Lock sheet, and the one of a stick that came in.
fn asks_lock(sheet: Option<Which>) -> bool {
    matches!(sheet, Some(Which::LockAsk | Which::Stick { .. }))
}

/// `fx`, and that the lock a sheet asked for did not come, where it did not.
fn not_locked(fx: Fx, unlocked: bool) -> Fx {
    if unlocked { fx.out(Out::NotLocked) } else { fx }
}

/// The mode change's mark is cleared, and the settings owner told, when `leaving`: every way out
/// of the mode change's Lock sheet but its Lock presses sends it.
pub(crate) fn give_up(state: &mut State, leaving: bool) -> Fx {
    if leaving && state.mode_change().is_some() {
        state.set_mode_change(None);
        Effects::none().out(Out::Top(Top::ModeCancel))
    } else {
        Effects::none()
    }
}

/// How the app ends when it is told to leave: Quit in the app of someone's own system, else
/// power off.
fn leave(view: &View<'_>) -> End {
    if view.mode.online {
        End::Quit
    } else {
        End::PowerOff
    }
}

/// Whether leaving loses nothing and offers nothing to ask: no file waits in the Outbox, no key
/// is held until its backup is written, Restart is not offered (Faraday Demo), and the sheet has no
/// Secure Boot reminder to give.
fn nothing_waits(view: &View<'_>) -> bool {
    !view.facts.abilities.restart_computer
        && !secure_boot::reminder(view)
        && view.facts.holds.asks_first.is_empty()
        && view.session.outbox().is_empty()
        && !view
            .session
            .waiting()
            .iter()
            .any(|w| matches!(w, faraday_kernel::session::WaitingItem::Held(_)))
}

/// The sheet goes away, when one is up.
fn away(state: &mut State) -> Fx {
    match state.sheet() {
        Some(_) => {
            // A Lock sheet that asked for a mode change closes without it: the asked mode is
            // given up.
            let cancel = state.mode_change().is_some();
            let unlocked = asks_lock(state.sheet());
            // The idle warning put away brings the sheet it came over back.
            if state.sheet() == Some(Which::IdleWarn) {
                idle::warning_away(state);
            } else {
                state.show(None);
            }
            let fx = not_locked(Effects::none().out(Out::Front(None)), unlocked);
            if cancel {
                fx.out(Out::Top(Top::ModeCancel))
            } else {
                fx
            }
        }
        None => Effects::none(),
    }
}

/// The lock begins; the runtime hides, seals when it is told to and ends the scope. Nothing is
/// asked here: the Lock sheet came before it where something would be lost.
pub(crate) fn lock(state: &mut State, seal: bool, idle: bool) -> Fx {
    // A mode change's Lock that stops asks again over the same mode.
    let mode = state.mode_change();
    state.set_lock_mode(mode);
    state.show(None);
    Effects::none().out(Out::Top(Top::Lock(Lock { seal, idle })))
}

/// Whether a Lock the person asked for shows the Lock sheet first (`main`'s `lock_ask`,
/// `idle.rs:213`, its five cases). A mode change is the sheet's own question and comes by
/// `Msg::ModeLock`, whether or not anything would be lost (its file case is inside it).
fn lock_asks(view: &View<'_>) -> bool {
    // A vault with changes a seal would write (the vault owner names it) and a Create flow whose
    // keys are kept nowhere (`lock_ends_create`; `faraday-create`'s state sets it): what the
    // states name in `Holds::asks_first`. A held key alone does not ask (the session owner's
    // `asks_first` is none for it).
    let loses = !view.facts.holds.asks_first.is_empty();
    // An open vault with a key or wallet saved nowhere else (`main`'s `unsaved_now`,
    // `idle.rs:228`): the vault is where the person would keep it, and a Lock loses it.
    let open_vault_unsaved =
        !view.vaults.open_names().is_empty() && faraday_present::lock_read::kept_nowhere(view);
    loses || open_vault_unsaved
}

/// A lock stopped at the seal (05 §7.2 step 3): the idle count starts over, so that an idle lock
/// that stopped is tried again after another idle time (`main`'s `idle.set_locking(None)` and
/// `input`). A lock the person asked for that stopped for what the sheet can say shows the sheet
/// again, with Lock without sealing, and one that began a mode change's Lock shows that sheet
/// again with the mode still asked (`main`'s `seal_stopped`; the owner's call of 2026-11-30).
fn stopped(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let idle = state.idle_at_lock().is_some();
    state.set_since(cx.view.clock.now_ms);
    state.set_carried_ms(0);
    state.set_masked(false);
    state.set_ending(false);
    state.set_idle_at_lock(None);
    let mode = state.take_lock_mode();
    if idle {
        return Effects::none();
    }
    if let Some(mode) = mode {
        let fx = show(state, Which::LockAsk);
        state.set_mode_change(Some(mode));
        fx
    } else if lock_loses(&cx.view) || lock_short(&cx.view) {
        show(state, Which::LockAsk)
    } else {
        Effects::none()
    }
}

/// Every key goes from the session, the wallets kept (`main`'s `RemoveKeysHold`): each feature
/// that held one is told by the session's `KeyGone`. Any sheet of this feature goes first.
fn remove_keys(state: &mut State) -> Fx {
    let cancel = give_up(state, true);
    let front = if state.sheet().is_some() {
        state.show(None);
        Effects::none().out(Out::Front(None))
    } else {
        Effects::none()
    };
    cancel
        .and(front)
        .change(RemoveAll, (), |(), _| Msg::KeysRemoved)
}

/// The end of the app: Quit in the app of someone's own system, else power off or restart. The
/// Power sheet asks first where something would be lost; with nothing held it does not.
pub(crate) fn end(state: &mut State, end: End) -> Fx {
    let cancel = give_up(state, true);
    state.show(None);
    cancel.out(Out::Top(Top::End(end)))
}

impl Feature for Power {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Never;

    /// After the idle timer's lock the next app opens on the Locked sheet, and the idle time the
    /// lock carried counts on toward the power-off. After a lock the person asked for, a mode
    /// change, an entry that cannot be read, a power-on or a rebuild it opens on nothing (main
    /// shows the sheet only after an idle lock).
    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Fx) {
        let locked = carried.take(LOCKED);
        match (cx.view.started, locked) {
            (Started::Lock, Some(Locked::Idle(ms))) => (
                State::after_lock(Locked::Idle(ms)),
                Effects::none().out(Out::Front(Some(Which::Locked.frame()))),
            ),
            _ => (State::new(None), Effects::none()),
        }
    }

    /// What this lock was: only the idle timer's lock is written, with the time it waited; a lock
    /// the person asked for writes nothing (`main`'s `idle_kept`).
    fn carry(state: &mut State, into: &mut Carried) {
        if let Some(ms) = state.idle_at_lock() {
            into.put(LOCKED, &Locked::Idle(ms));
        }
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Fx {
        match msg {
            // Power off asks only where something waits or Restart is offered (`main`'s
            // `PowerAsk`, `state.rs:2532`): else the app ends at once. A vault with changes asks
            // through `asks_first`, and the Secure Boot reminder asks too; open: the sheet's vault
            // row and hold.
            Msg::Show(Which::Power) if nothing_waits(&cx.view) => end(state, leave(&cx.view)),
            Msg::Show(Which::Power) => {
                if state.guide_code().is_none() {
                    state.set_guide_code(secure_boot::guide_code(cx));
                }
                show(state, Which::Power)
            }
            Msg::Show(which) => show(state, which),
            Msg::Lock { asks_first: true } if lock_asks(&cx.view) => {
                // A plain Lock sheet replaces the mode change's.
                let cancel = give_up(state, true);
                cancel.and(show(state, Which::LockAsk))
            }
            // A mode the device does not number is no mode asked: the settings owner is told it
            // is given up.
            Msg::ModeLock(mode) if mode > MODES => Effects::none().out(Out::Top(Top::ModeCancel)),
            Msg::ModeLock(mode) => {
                let fx = show(state, Which::LockAsk);
                // `show` clears the mark of any other sheet; the asked mode is set after it.
                state.set_mode_change(Some(mode));
                fx
            }
            // Nothing to lose: the lock begins at once.
            Msg::Lock { asks_first: true } => give_up(state, true).and(lock(state, true, false)),
            // A lock asked for anywhere is no mode change: the sheet that asked for one ends.
            Msg::Lock { asks_first: false } => give_up(state, true).and(lock(state, true, false)),
            Msg::Press(Press::Lock) => lock(state, true, false),
            Msg::Press(Press::LockWithoutSealing) => lock(state, false, false),
            Msg::Press(Press::Away) => away(state),
            // The scan answers its own sheet alone, which closes under the camera.
            Msg::Press(Press::ScanInstead)
                if matches!(state.sheet(), Some(Which::Stick { scan: true })) =>
            {
                away(state).out(Out::ScanInstead)
            }
            Msg::Press(Press::ScanInstead) => Effects::none(),
            Msg::Press(Press::Restart) => end(state, End::RestartComputer),
            Msg::Press(Press::PowerOff) => end(state, leave(&cx.view)),
            // A key kept nowhere else would be lost: the sheet lists it and asks for the hold.
            Msg::RemoveKeys if faraday_present::lock_read::key_kept_nowhere(&cx.view) => {
                show(state, Which::RemoveKeys)
            }
            Msg::RemoveKeys => remove_keys(state),
            // The hold acts only on its own sheet.
            Msg::Press(Press::RemoveKeys) if state.sheet() == Some(Which::RemoveKeys) => {
                remove_keys(state)
            }
            Msg::Press(Press::RemoveKeys) | Msg::KeysRemoved => Effects::none(),
        }
    }

    /// The sheets are the feature's; the idle timers run once a wall second.
    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Fx {
        match notice {
            Notice::Facts(FactsChanged::Time) => idle::tick(state, cx),
            // The Lock sheet of a mode change closed any other way than its Lock (Back, a press
            // elsewhere): the asked mode is given up. A pressed Lock has already cleared the
            // mark.
            Notice::Left if state.mode_change().is_some() => away(state),
            Notice::LockStopped => stopped(state, cx),
            _ => Effects::none(),
        }
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Never> {
        None
    }
}

#[cfg(test)]
mod tests {
    use faraday_app_test::{TestView, seen};
    use faraday_kernel::route;

    use super::*;

    fn run(view: &TestView, state: &mut State, msg: Msg) -> faraday_app_test::Seen<Msg, Out> {
        seen(route::<Power>(state, msg, &view.ctx()))
    }

    fn ended(out: &[Out]) -> Option<End> {
        match out {
            [Out::Top(Top::End(end))] => Some(*end),
            _ => None,
        }
    }

    /// Invariant: Power off on the device ends the app by powering off, and Restart by restarting the computer, each with nothing asked first while nothing is held.
    /// Regression: Restart powers off, or either waits for a confirmation nothing needs.
    /// Owner: app
    #[test]
    fn power_off_and_restart_end_the_app_with_their_own_status() {
        let view = TestView::device();
        let mut state = State::new(Some(Which::Power));
        let off = run(&view, &mut state, Msg::Press(Press::PowerOff)).outs;
        assert_eq!(ended(&off), Some(End::PowerOff));

        let mut state = State::new(Some(Which::Power));
        let restart = run(&view, &mut state, Msg::Press(Press::Restart)).outs;
        assert_eq!(ended(&restart), Some(End::RestartComputer));
    }

    /// Invariant: A sheet that asks for a lock and goes without one (put away, or another sheet over it) is told to the parent once, so what was kept for that lock is given up; its Lock, and the Lock sheet coming over the sheet of a stick that came in, tell no such thing.
    /// Regression: The write kept by Lock and write outlived Cancel on the Lock sheet, and a later lock carried it.
    /// Owner: app
    #[test]
    fn a_lock_sheet_put_away_tells_that_no_lock_came() {
        let view = TestView::device();
        let told = |from: Which, msg: Msg| {
            let mut state = State::new(Some(from));
            let outs = run(&view, &mut state, msg).outs;
            outs.iter().filter(|o| matches!(o, Out::NotLocked)).count()
        };
        let stick = || Which::Stick { scan: true };
        for from in [Which::LockAsk, stick()] {
            assert_eq!(told(from, Msg::Press(Press::Away)), 1);
            assert_eq!(told(from, Msg::Show(Which::Power)), 1);
            assert_eq!(told(from, Msg::Press(Press::Lock)), 0);
        }
        assert_eq!(told(stick(), Msg::Press(Press::ScanInstead)), 1);
        assert_eq!(told(Which::LockAsk, Msg::Show(stick())), 0);
        assert_eq!(told(Which::Power, Msg::Press(Press::Away)), 0);
    }

    /// Invariant: In the desktop app the way out is Quit, not a power-off.
    /// Regression: Faraday Demo powers off the person's own computer.
    /// Owner: app
    #[test]
    fn the_desktop_app_quits_instead_of_powering_off() {
        let view = TestView::demo();
        let mut state = State::new(Some(Which::Power));
        let out = run(&view, &mut state, Msg::Press(Press::PowerOff)).outs;
        assert_eq!(ended(&out), Some(End::Quit));
    }

    /// Invariant: A lock with nothing to lose begins at once, sealing the open vaults, with no sheet between; one that would lose something shows the Lock sheet first and begins only when the person presses Lock there.
    /// Regression: A lock goes ahead over unsaved changes without asking, or asks when nothing is held.
    /// Owner: app
    #[test]
    fn a_lock_asks_first_only_where_something_would_be_lost() {
        let view = TestView::device();
        let mut state = State::new(None);
        let at_once = run(&view, &mut state, Msg::Lock { asks_first: false }).outs;
        assert!(matches!(
            at_once.as_slice(),
            [Out::Top(Top::Lock(Lock {
                seal: true,
                idle: false
            }))]
        ));

        // Nothing held: a Lock the person asked for begins at once.
        let mut state = State::new(None);
        let nothing = run(&view, &mut state, Msg::Lock { asks_first: true }).outs;
        assert!(matches!(
            nothing.as_slice(),
            [Out::Top(Top::Lock(Lock { seal: true, .. }))]
        ));

        let view = TestView::device().with_holds(faraday_kernel::Holds {
            asks_first: faraday_kernel::Losses::one(faraday_kernel::Loss::new("test.loss", |s| {
                s.flow_loss_key_nowhere
            })),
            ..faraday_kernel::Holds::NONE
        });
        let mut state = State::new(None);
        let asked = run(&view, &mut state, Msg::Lock { asks_first: true }).outs;
        assert!(matches!(
            asked.as_slice(),
            [Out::Front(Some(faraday_kernel::FrameSheet::LockAsk))]
        ));
        assert_eq!(state.sheet(), Some(Which::LockAsk));
    }

    /// Invariant: With a vault open, a Lock the person asks for shows the Lock sheet first while a key is saved nowhere else, and locks at once once an open vault holds it.
    /// Regression: The open-vault case read as false, so a Lock lost a key the person thought the open vault kept.
    /// Owner: app
    #[test]
    fn lock_asks_first_for_a_key_kept_nowhere_while_a_vault_is_open() {
        let seed = faraday_testkit::test_seeds()[0];
        let asks = |view: &TestView| {
            let mut state = State::new(None);
            let outs = run(view, &mut state, Msg::Lock { asks_first: true }).outs;
            !matches!(outs.as_slice(), [Out::Top(Top::Lock(_))])
        };
        // A key held and no vault open: the session owner's rule, no sheet.
        assert!(!asks(&TestView::device().with_key(seed)));
        // A vault open that holds nothing of the key.
        assert!(asks(
            &TestView::device()
                .with_key(seed)
                .with_open_vaults(&["Home"])
        ));
        // The open vault holds the key.
        assert!(!asks(
            &TestView::device()
                .with_key(seed)
                .with_open_vaults(&["Home"])
                .with_vault_holding("Home", &[], &[0])
        ));
    }

    /// Invariant: Settings' Remove every key shows its sheet while a key loaded is in no open vault and has no copy checked, whether or not a vault is open, and otherwise asks the session to remove every key at once; a wallet kept nowhere else asks nothing, as the wallets stay.
    /// Regression: Remove every key read the Lock sheet's rule (a vault open, wallets counted), so a key kept nowhere was removed at one press with no vault open, or a wallet the removal keeps made it ask; and a key whose copy was checked was said to be nowhere else.
    /// Owner: app
    #[test]
    fn remove_every_key_asks_first_only_for_a_key_kept_nowhere_else() {
        let seed = faraday_testkit::test_seeds()[0];
        let kit = faraday_testkit::kits()[0].clone();
        let removes = |view: &TestView| {
            let mut state = State::new(None);
            let fx = run(view, &mut state, Msg::RemoveKeys);
            match (state.sheet(), fx.changes.len()) {
                (Some(Which::RemoveKeys), 0) => false,
                (None, 1) => true,
                other => panic!("neither the sheet nor the removal: {:?}", other.1),
            }
        };
        // No vault open: the key is kept nowhere else.
        assert!(!removes(&TestView::device().with_key(seed)));
        // A vault open that holds nothing of the key.
        assert!(!removes(
            &TestView::device()
                .with_key(seed)
                .with_open_vaults(&["Home"])
        ));
        // The open vault holds the key; a wallet kept nowhere else stays, so it asks nothing.
        assert!(removes(
            &TestView::device()
                .with_key(seed)
                .with_loaded_wallet(kit)
                .with_open_vaults(&["Home"])
                .with_vault_holding("Home", &[], &[0])
        ));
        // In no vault, its copy by hand checked in the backup under way; and another key's copy
        // checked, which says nothing of this one.
        let fp = |n: usize| {
            let view = TestView::device().with_key(faraday_testkit::test_seeds()[n]);
            let key = view
                .ctx()
                .view
                .session
                .keys()
                .all()
                .next()
                .map(|k| k.fingerprint);
            key.expect("the key is loaded")
        };
        assert!(removes(
            &TestView::device()
                .with_key(seed)
                .with_backups(|b| b.add_copied(fp(0)))
        ));
        assert!(!removes(
            &TestView::device()
                .with_key(seed)
                .with_backups(|b| b.add_copied(fp(1)))
        ));
    }

    /// Invariant: Lock without saving begins a lock that does not seal; Lock on the same sheet seals.
    /// Regression: Both buttons of the Lock sheet send the same lock.
    /// Owner: app
    #[test]
    fn lock_without_saving_does_not_seal_and_lock_does() {
        let view = TestView::device();
        let mut state = State::new(Some(Which::LockAsk));
        let without = run(&view, &mut state, Msg::Press(Press::LockWithoutSealing)).outs;
        assert!(matches!(
            without.as_slice(),
            [Out::Top(Top::Lock(Lock { seal: false, .. }))]
        ));
        let mut state = State::new(Some(Which::LockAsk));
        let sealed = run(&view, &mut state, Msg::Press(Press::Lock)).outs;
        assert!(matches!(
            sealed.as_slice(),
            [Out::Top(Top::Lock(Lock { seal: true, .. }))]
        ));
    }

    /// Invariant: Cancel puts the sheet away and nothing else; with no sheet up it does nothing.
    /// Regression: Cancel on the Power sheet locks or powers off, or puts away a sheet that is not this feature's.
    /// Owner: app
    #[test]
    fn cancel_puts_the_sheet_away_and_does_nothing_else() {
        let view = TestView::device();
        let mut state = State::new(Some(Which::Power));
        let out = run(&view, &mut state, Msg::Press(Press::Away)).outs;
        assert!(matches!(out.as_slice(), [Out::Front(None)]));
        assert_eq!(state.sheet(), None);
        let again = run(&view, &mut state, Msg::Press(Press::Away)).outs;
        assert!(again.is_empty());
    }

    /// Invariant: The app that follows an idle lock opens on the Locked sheet; one that follows a lock the person asked for, or a power-on, opens on none.
    /// Regression: The next app after an idle lock shows no word that it was locked, or one after an asked lock opens on a Locked sheet (main opens on nothing).
    /// Owner: app
    #[test]
    fn the_app_after_a_lock_opens_on_the_locked_sheet() {
        let view = TestView::device().with_started(Started::Lock);
        let mut idle = State::new(None);
        idle.set_idle_at_lock(Some(1));
        let mut into = Carried::empty();
        Power::carry(&mut idle, &mut into);
        let (state, fx) = Power::start(&mut into, &view.ctx());
        assert_eq!(state.sheet(), Some(Which::Locked));
        assert!(matches!(
            seen(fx).outs.as_slice(),
            [Out::Front(Some(faraday_kernel::FrameSheet::Lock))]
        ));

        let view = TestView::device();
        let (state, fx) = Power::start(&mut Carried::empty(), &view.ctx());
        assert_eq!(state.sheet(), None);
        assert!(seen(fx).outs.is_empty());
    }

    /// Invariant: A mode change shows the Lock sheet even where nothing would be lost, and the Lock it offers seals the open vaults.
    /// Regression: A mode change locks at once, or its Lock leaves the vaults unsealed.
    /// Owner: app
    #[test]
    fn a_mode_change_asks_first_and_its_lock_seals() {
        let view = TestView::device();
        let mut state = State::new(None);
        let shown = run(&view, &mut state, Msg::ModeLock(3)).outs;
        assert!(matches!(shown.as_slice(), [Out::Front(Some(_))]));
        assert_eq!(state.sheet(), Some(Which::LockAsk));
        assert_eq!(state.mode_change(), Some(3));
        let locked = run(&view, &mut state, Msg::Press(Press::Lock)).outs;
        assert!(matches!(
            locked.as_slice(),
            [Out::Top(Top::Lock(Lock {
                seal: true,
                idle: false
            }))]
        ));
        assert_eq!(state.mode_change(), None);
    }

    /// Invariant: A mode change's Lock sheet that closes without its Lock gives the asked mode up, by Not now or by leaving it, and its Lock does not.
    /// Regression: Not now or Back leaves the asked mode standing, so a later lock changes the mode.
    /// Owner: app
    #[test]
    fn a_mode_sheet_closed_without_locking_cancels_the_mode() {
        let view = TestView::device();
        let mut state = State::new(None);
        let _ = run(&view, &mut state, Msg::ModeLock(3));
        let away = run(&view, &mut state, Msg::Press(Press::Away)).outs;
        assert!(away.iter().any(|o| matches!(o, Out::Top(Top::ModeCancel))));

        let _ = run(&view, &mut state, Msg::ModeLock(3));
        let left = seen(Power::notice(&mut state, &Notice::Left, &view.ctx())).outs;
        assert!(left.iter().any(|o| matches!(o, Out::Top(Top::ModeCancel))));

        let _ = run(&view, &mut state, Msg::ModeLock(3));
        let locked = run(&view, &mut state, Msg::Press(Press::Lock)).outs;
        assert!(
            !locked
                .iter()
                .any(|o| matches!(o, Out::Top(Top::ModeCancel)))
        );
        let plain = run(
            &view,
            &mut State::new(Some(Which::LockAsk)),
            Msg::Press(Press::Away),
        )
        .outs;
        assert!(!plain.iter().any(|o| matches!(o, Out::Top(Top::ModeCancel))));
    }

    /// Invariant: Power off in Faraday Demo with nothing waiting and no Restart offered quits at once, with no sheet; with a file waiting, or where Restart is offered, the Power sheet comes up.
    /// Regression: Quit asks first with nothing to lose, or leaves at once over a file in the Outbox.
    /// Owner: app
    /// Holds: main `state.rs:2532` (`Action::PowerAsk`).
    #[test]
    fn power_off_ends_at_once_only_when_nothing_waits_and_no_restart_is_offered() {
        let mut state = State::new(None);
        let outs = run(&TestView::demo(), &mut state, Msg::Show(Which::Power)).outs;
        assert_eq!(ended(&outs), Some(End::Quit));
        assert_eq!(state.sheet(), None);
        let loses = faraday_kernel::Holds {
            asks_first: faraday_kernel::Losses::one(faraday_kernel::Loss::new("test.loss", |s| {
                s.flow_loss_key_nowhere
            })),
            ..faraday_kernel::Holds::NONE
        };
        for view in [
            TestView::demo().with_outbox_file(),
            TestView::demo().with_holds(loses),
            TestView::device(),
        ] {
            let mut state = State::new(None);
            let outs = run(&view, &mut state, Msg::Show(Which::Power)).outs;
            assert!(matches!(outs.as_slice(), [Out::Front(Some(_))]));
            assert_eq!(state.sheet(), Some(Which::Power));
        }
    }

    /// Invariant: Every way out of a mode change's Lock sheet but its Lock presses gives the asked mode up: another sheet over it, a plain lock, a Lock sheet of the ordinary kind.
    /// Regression: The mark clears without telling the settings owner, so a later lock applies a mode nobody confirmed.
    /// Owner: app
    #[test]
    fn every_way_out_of_the_mode_sheet_but_its_lock_gives_the_mode_up() {
        let view = TestView::device();
        let cancels = |outs: &[Out]| {
            outs.iter()
                .filter(|o| matches!(o, Out::Top(Top::ModeCancel)))
                .count()
        };
        for msg in [
            Msg::Show(Which::Power),
            Msg::Show(Which::IdleWarn),
            Msg::Lock { asks_first: false },
            Msg::Lock { asks_first: true },
            Msg::Press(Press::PowerOff),
        ] {
            let mut state = State::new(None);
            let _ = run(&view, &mut state, Msg::ModeLock(3));
            let outs = run(&view, &mut state, msg).outs;
            assert_eq!(cancels(&outs), 1);
            assert_eq!(state.mode_change(), None);
            // Nothing more to cancel when the sheet is put away.
            let away = run(&view, &mut state, Msg::Press(Press::Away)).outs;
            assert_eq!(cancels(&away), 0);
        }
        for press in [Press::Lock, Press::LockWithoutSealing] {
            let mut state = State::new(None);
            let _ = run(&view, &mut state, Msg::ModeLock(3));
            let outs = run(&view, &mut state, Msg::Press(press)).outs;
            assert_eq!(cancels(&outs), 0);
        }
    }

    /// Invariant: The mode asked is kept only while its Lock sheet is open: it is gone once the lock begins; a number that is no mode is given up at once.
    /// Regression: The asked mode is still marked after Lock, so a later Lock sheet says "Change to X?" for a change nobody asked for; or a number no mode has opens the sheet.
    /// Owner: app
    #[test]
    fn the_mode_asked_is_wiped_at_lock_and_a_number_that_is_no_mode_is_refused() {
        let view = TestView::device();
        let mut state = State::new(None);
        let _ = run(&view, &mut state, Msg::ModeLock(2));
        assert_eq!(state.mode_change(), Some(2));
        let _ = run(&view, &mut state, Msg::Press(Press::Lock));
        assert_eq!(state.mode_change(), None);

        let mut state = State::new(None);
        let outs = run(&view, &mut state, Msg::ModeLock(9)).outs;
        assert!(matches!(outs.as_slice(), [Out::Top(Top::ModeCancel)]));
        assert_eq!(state.sheet(), None);
    }

    /// Invariant: What a lock was crosses it: an idle lock after some idle time starts the next build on the Locked sheet counting on from that time; a lock the person asked for, an entry that cannot be read and no entry start it on no sheet with no time carried.
    /// Regression: The idle power-off after a lock waits the full time again, or an entry that cannot be read stops the start or counts a wrong time.
    /// Owner: app
    /// Holds: 05 §7.4 (what was locked), R22; main `memory/mod.rs:394` (`idle_kept`) and `idle.rs:73` (`followed_lock`).
    #[test]
    fn what_was_locked_crosses_the_lock_and_an_unreadable_entry_starts_as_asked() {
        let view = TestView::device().with_started(Started::Lock);
        let begun = |idle: Option<u64>| {
            let mut state = State::new(None);
            state.set_idle_at_lock(idle);
            let mut into = Carried::empty();
            Power::carry(&mut state, &mut into);
            into
        };
        let (state, _) = Power::start(&mut begun(Some(45 * 60_000)), &view.ctx());
        assert_eq!(state.locked(), Some(Locked::Idle(45 * 60_000)));
        assert_eq!(state.carried_ms(), 45 * 60_000);
        let (state, fx) = Power::start(&mut begun(None), &view.ctx());
        assert_eq!(state.locked(), None);
        assert_eq!(state.sheet(), None);
        assert_eq!(state.carried_ms(), 0);
        assert!(seen(fx).outs.is_empty());

        #[derive(faraday_kernel::Public)]
        struct Garbage(Vec<u8>);
        impl faraday_kernel::CarryValue for Garbage {
            fn encode(&self) -> faraday_port::bytes::Bytes {
                faraday_port::bytes::Bytes::new(self.0.clone())
            }
            fn decode(_: &[u8]) -> Option<Self> {
                None
            }
        }
        for bytes in [vec![], vec![1, 2, 3], vec![7], vec![0, 0]] {
            let mut carried = Carried::empty();
            carried.put(LOCKED, &Garbage(bytes));
            let (state, fx) = Power::start(&mut carried, &view.ctx());
            assert_eq!(state.locked(), None);
            assert_eq!(state.sheet(), None);
            assert!(seen(fx).outs.is_empty());
        }
        // After a power-on, a stray entry is dropped and nothing shows.
        let mut carried = begun(Some(1));
        let (state, _) = Power::start(&mut carried, &TestView::device().ctx());
        assert_eq!(state.locked(), None);
        assert_eq!(state.sheet(), None);
    }

    /// Invariant: A lock that stopped at the seal starts the idle count over, so an idle lock that stopped is tried again after another idle time and the next Lock is no idle lock; a stopped lock the person asked for shows the Lock sheet again where the sheet has something to say, and a vault it cannot seal is named.
    /// Regression: A stopped idle lock left the count at its end, so the device never locked again; or the person's next Lock carried the idle lock's mark and opened on the Locked sheet.
    /// Owner: app
    #[test]
    fn a_lock_that_stopped_starts_the_idle_count_over_and_asks_again_where_it_can() {
        use faraday_kernel::vaults::LockBlock;
        let view = TestView::device()
            .with_seeded()
            .with_answers(5)
            .with_vault_seal(
                vec![LockBlock {
                    name: faraday_text::Text::of("a.kdbx"),
                    over: Some(3),
                    short: None,
                    moved: None,
                }],
                5,
            )
            .with_now(50_000);
        // The idle lock stopped: nothing is shown, the counts are clear.
        let mut state = State::new(None);
        state.set_ending(true);
        state.set_idle_at_lock(Some(1_800_000));
        let outs = seen(Power::notice(&mut state, &Notice::LockStopped, &view.ctx())).outs;
        assert!(outs.is_empty());
        assert!(!state.ending() && state.idle_at_lock().is_none());
        assert_eq!(state.since(), Some(50_000));
        // The person's lock stopped on a vault that will not fit: the sheet comes back.
        let mut state = State::new(None);
        let outs = seen(Power::notice(&mut state, &Notice::LockStopped, &view.ctx())).outs;
        assert!(matches!(outs.as_slice(), [Out::Front(Some(_))]));
        assert_eq!(state.sheet(), Some(Which::LockAsk));
        // Nothing the sheet can say: the note the vault owner put up is all.
        let quiet = TestView::device().with_now(50_000);
        let mut state = State::new(None);
        let outs = seen(Power::notice(
            &mut state,
            &Notice::LockStopped,
            &quiet.ctx(),
        ))
        .outs;
        assert!(outs.is_empty() && state.sheet().is_none());
    }

    /// Invariant: With more changed vaults than the pool holds answers for, the sealing Lock is offered once the pool is full: the need is capped at the pool's size, as the pool refills while the seals draw.
    /// Regression: Six changed vaults need thirty answers and the pool never holds more than twenty-six, so the sheet said "Waiting for randomness" for ever and offered only Lock without sealing.
    /// Owner: app
    #[test]
    fn the_seals_wait_for_no_more_answers_than_the_pool_holds() {
        use crate::rules::{lock_loses, seal_waits};
        let full = TestView::device()
            .with_seeded()
            .with_answers(faraday_kernel::session::ANSWER_POOL)
            .with_vault_seal(Vec::new(), 30);
        assert!(!seal_waits(&full.ctx().view) && !lock_loses(&full.ctx().view));
        let filling = TestView::device()
            .with_seeded()
            .with_answers(faraday_kernel::session::ANSWER_POOL - 1)
            .with_vault_seal(Vec::new(), 30);
        assert!(seal_waits(&filling.ctx().view));
        let unseeded = TestView::device()
            .with_answers(faraday_kernel::session::ANSWER_POOL)
            .with_vault_seal(Vec::new(), 30);
        assert!(seal_waits(&unseeded.ctx().view));
    }

    /// Invariant: A mode change's Lock that stops at a vault shows its sheet again with the mode still asked, and its Lock without sealing still locks into the mode; a plain Lock that stops on a vault short of memory shows the Lock sheet again.
    /// Regression: A stopped lock gave the asked mode up, so Lock without sealing locked into the mode in use, or a stop for memory left a sheet with nothing on it to say why.
    /// Owner: app
    #[test]
    fn a_stopped_lock_shows_its_sheet_again_over_the_mode_asked() {
        let view = TestView::device();
        let mut state = State::new(Some(Which::LockAsk));
        state.set_mode_change(Some(2));
        let began = run(&view, &mut state, Msg::Press(Press::Lock)).outs;
        assert!(matches!(began.as_slice(), [Out::Top(Top::Lock(_))]));
        assert_eq!(state.mode_change(), None);
        let outs = seen(Power::notice(&mut state, &Notice::LockStopped, &view.ctx())).outs;
        assert!(matches!(outs.as_slice(), [Out::Front(Some(_))]));
        assert_eq!(state.sheet(), Some(Which::LockAsk));
        assert_eq!(state.mode_change(), Some(2));

        // A plain Lock, stopped on a vault short of memory: the sheet names it.
        let short = faraday_kernel::vaults::LockBlock {
            name: faraday_text::Text::of("a.kdbx"),
            over: None,
            short: Some(900),
            moved: None,
        };
        let view = TestView::device().with_vault_seal(vec![short], 0);
        let mut state = State::new(Some(Which::LockAsk));
        let _ = run(&view, &mut state, Msg::Press(Press::Lock));
        let outs = seen(Power::notice(&mut state, &Notice::LockStopped, &view.ctx())).outs;
        assert!(matches!(outs.as_slice(), [Out::Front(Some(_))]));
        assert_eq!(state.sheet(), Some(Which::LockAsk));
        assert_eq!(state.mode_change(), None);
    }
}
