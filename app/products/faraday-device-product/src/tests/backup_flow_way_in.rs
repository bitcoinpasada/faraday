//! The backup flow reached from Tools' Secure Boot keys tile and walked by presses: Where it will
//! be kept, Bring in the sticks with each stick put off by Check it later, the Vaults card,
//! Change the plan, and the flow brought back on its step after a lock (BACKUP-FLOW §4, §5).

use std::path::Path;

use faraday_backup_flow::{Press as B, Step};
use faraday_fixture_adapters::Fixtures;
use faraday_port::event::{Input, Key};
use faraday_port::storage::{Carry, Files};
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::{Run, has};
use crate::{AppPress, Page, Press};

/// The sizes a person meets: the small panel and a wide window.
const SIZES: [(u16, u16, u16); 2] = [(480, 640, 286), (1600, 700, 160)];

fn flow(p: FlowPress<Step, B>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::BackupFlow(p),
    )))
}

fn own(p: B) -> Press {
    flow(FlowPress::Own(p))
}

fn is_own(is: impl Fn(&B) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(p, Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::BackupFlow(FlowPress::Own(b)),
        ))) if is(b))
    }
}

pub(super) fn backup_flow_page() -> (&'static str, u32) {
    let a = faraday_device::anchor(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::BackupFlow,
    ));
    (a.scope, a.n)
}

/// Tools' Secure Boot keys tile, pressed from wherever the run is, as a person reaches it.
pub(super) fn press_the_tile(run: &mut Run) {
    let home = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Home)));
    if has(run, &home) {
        run.touch(&home);
    }
    super::go_to(
        run,
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
        faraday_home::Place::Tools,
    );
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(faraday_kernel::Tool::SecureBoot),
    )));
    run.scroll_to(&tile);
    // A tile just come into view can stand partly below the window's foot, its centre, where the
    // touch lands, off the screen; the wheel brings it whole, and the run rests, for the page
    // still glides.
    let (w, h) = (i32::from(run.size.0), i32::from(run.size.1));
    for _ in 0..12 {
        let clipped = run
            .runtime
            .hits()
            .iter()
            .find(|hit| hit.press == tile)
            .is_none_or(|hit| hit.rect.h < 40 || hit.rect.y + hit.rect.h >= h);
        if !clipped {
            break;
        }
        run.input(Input::Wheel {
            at: faraday_port::values::Point { x: w / 2, y: h / 2 },
            dx: 0,
            dy: 40,
        });
        run.rest();
    }
    run.touch(&tile);
    run.rest();
}

pub(super) fn drawn(run: &Run, line: &str) -> bool {
    run.texts().iter().any(|t| t.contains(line))
}

fn count(run: &Run, line: &str) -> usize {
    run.texts().iter().filter(|t| t.contains(line)).count()
}

/// A run at `size` with the flow open from the tile, the ink record on.
fn at_where(size: (u16, u16, u16)) -> Run {
    let mut run = Run::start_at(size.0, size.1, size.2);
    run.watch_text();
    press_the_tile(&mut run);
    run
}

/// Continue on the card shown.
fn forward(run: &mut Run) {
    run.touch(&flow(FlowPress::continue_hit()));
    run.rest();
}

/// Check it later under the figures, then its dialog's Check it later.
fn put_one_off(run: &mut Run) {
    run.touch_where(is_own(|b| matches!(b, B::AskLater(_))));
    run.rest();
    run.touch(&own(B::PutOff));
    run.rest();
}

/// The Lock of the ⋮ menu, or of the power button's on a wide window; the Lock sheet's Lock where
/// it asks first.
pub(super) fn lock_now(run: &mut Run) {
    let more = Press::App(AppPress::More);
    run.touch(&if has(run, &more) {
        more
    } else {
        Press::App(AppPress::PowerMenu)
    });
    run.rest();
    // Over a flow the menu holds Power, whose sheet holds Lock; elsewhere it holds Lock.
    let lock = Press::App(AppPress::Lock);
    run.touch(&if has(run, &lock) {
        lock
    } else {
        Press::App(AppPress::Power)
    });
    run.rest();
    let sealing = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Power(
                faraday_power::Press::Lock | faraday_power::Press::LockWithoutSealing
            )))
        )
    };
    if run.draws_where(sealing) {
        run.touch_where(sealing);
    }
}

/// The next process, started from what the last one's lock kept, the ink record on.
pub(super) fn after_the_lock(run: &Run) -> Run {
    started_from(kept_by(run))
}

/// What the last process's lock kept.
pub(super) fn kept_by(run: &Run) -> Carry {
    let kept = run.fixtures.kept().expect("the lock kept the carry");
    let again = |files: &Files| -> Files {
        files
            .iter()
            .map(|(name, bytes)| {
                (
                    name.clone(),
                    faraday_port::bytes::Bytes::new(bytes.expose().clone()),
                )
            })
            .collect()
    };
    Carry {
        inbox: again(&kept.inbox),
        outbox: again(&kept.outbox),
        kept: again(&kept.kept),
    }
}

/// A process on the small panel started from `carry`, the ink record on.
pub(super) fn started_from(carry: Carry) -> Run {
    started_given(carry, None)
}

/// [`started_from`], the session's randomness given from the start where `random` is some, as a
/// device that has gathered it.
pub(super) fn started_given(carry: Carry, random: Option<[u8; 32]>) -> Run {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(480, 640, 286);
    if let Some(random) = random {
        fixtures.randomness(random);
    }
    fixtures.carrying(carry);
    let mut next = Run::start_with(fixtures, 480, 640);
    next.watch_text();
    next
}

/// Invariant: Tools' Secure Boot keys tile opens the backup flow on Where it will be kept, titled for Secure Boot keys, on the small panel and on a wide window.
/// Regression: No press opened the backup flow: the tile was not drawn, or its route dropped the press.
/// Owner: app
#[test]
fn the_secure_boot_keys_tile_opens_the_backup_flow_on_where() {
    for size in SIZES {
        let run = at_where(size);
        assert_eq!(run.page(), backup_flow_page(), "{size:?}: the flow opens");
        assert!(drawn(&run, EN.backup_flow_card_where), "{size:?}: on Where");
        assert!(
            drawn(&run, EN.backup_flow_kind_sb),
            "{size:?}: {:?}",
            run.texts()
        );
    }
}

/// Invariant: From Where, each stick put off by Check it later and its dialog reads Checked when written, Continue then opens the Vaults card, whose Continue is refused; Check it later and Change the plan are drawn and pressed on the small panel and on a wide window.
/// Regression: Bring in the sticks had no way past it without reading a stick, or Check it later was drawn but put nothing off.
/// Owner: app
#[test]
fn every_stick_put_off_reaches_the_vaults_card() {
    for size in SIZES {
        let mut run = at_where(size);
        forward(&mut run);
        assert!(
            drawn(&run, EN.medium_bring_in_sticks),
            "{size:?}: Continue on Where"
        );
        run.scroll_to(&own(B::ChangePlan));
        assert!(
            has(&run, &own(B::ChangePlan)),
            "{size:?}: Change the plan is drawn"
        );
        put_one_off(&mut run);
        put_one_off(&mut run);
        assert_eq!(
            count(&run, EN.backup_flow_figure_later),
            2,
            "{size:?}: both put off"
        );
        assert!(
            !run.draws_where(is_own(|b| matches!(b, B::AskLater(_)))),
            "{size:?}: nothing is left to put off"
        );
        forward(&mut run);
        assert!(
            drawn(&run, EN.backup_flow_card_vaults),
            "{size:?}: the Vaults card"
        );
        forward(&mut run);
        assert!(
            drawn(&run, EN.backup_flow_card_vaults),
            "{size:?}: Continue refused there"
        );
    }
}

/// Invariant: Check it later's dialog says what the stick must pass at the write step, with the room its new vault takes (33,153 bytes); closed by its Cancel or by Escape it puts nothing off: the stick still waits and Continue moves nothing.
/// Regression: The dialog left out the stick's conditions and its room, or closing it sent its action, putting the stick off unasked.
/// Owner: app
#[test]
fn check_it_later_closed_leaves_the_stick_waiting() {
    for size in SIZES {
        closing_leaves_the_stick_waiting(size);
    }
}

fn closing_leaves_the_stick_waiting(size: (u16, u16, u16)) {
    let mut run = at_where(size);
    forward(&mut run);
    let checks = EN.backup_flow_later_checks.split("{}").next().unwrap_or("");
    for close in [Some(own(B::LaterCancel)), None] {
        run.touch_where(is_own(|b| matches!(b, B::AskLater(_))));
        run.rest();
        assert!(drawn(&run, EN.backup_flow_later_cancel), "the dialog asks");
        // The dialog's body scrolls where it is taller than the window (the strip of stick pills
        // takes the panel's top).
        let (w, h) = (i32::from(size.0), i32::from(size.1));
        let mut said = drawn(&run, checks);
        for _ in 0..8 {
            if said && run.texts().join(" ").contains("33.2 KB") {
                break;
            }
            run.input(Input::Wheel {
                at: faraday_port::values::Point { x: w / 2, y: h / 2 },
                dx: 0,
                dy: 40,
            });
            run.rest();
            said |= drawn(&run, checks);
        }
        assert!(said, "the dialog says what the stick must pass");
        assert!(
            run.texts().join(" ").contains("33.2 KB"),
            "and the room its new vault takes: {:?}",
            run.texts()
        );
        match &close {
            Some(press) => run.touch(press),
            None => run.input(Input::Key(Key::Escape)),
        }
        run.rest();
        assert!(!has(&run, &own(B::PutOff)), "the dialog is closed");
        assert_eq!(
            count(&run, EN.backup_flow_figure_later),
            0,
            "nothing put off"
        );
        forward(&mut run);
        assert!(
            drawn(&run, EN.medium_bring_in_sticks),
            "Continue moves nothing"
        );
    }
}

/// Invariant: Change the plan on Bring in the sticks and on the Vaults card opens Where; its Continue, nothing removed, comes back to the sticks with those put off still put off.
/// Regression: Change the plan was not drawn, the plan's Continue started the sticks afresh, or the sticks opened scrolled past their title where the person had scrolled before Change the plan (a step the flow's own press went back to kept the scroll of the one left).
/// Owner: app
#[test]
fn change_the_plan_opens_where_and_keeps_the_sticks() {
    let mut run = at_where(SIZES[0]);
    forward(&mut run);
    put_one_off(&mut run);
    run.touch(&own(B::ChangePlan));
    run.rest();
    assert!(
        drawn(&run, EN.backup_flow_card_where),
        "Change the plan opens Where"
    );
    forward(&mut run);
    assert!(
        drawn(&run, EN.medium_bring_in_sticks),
        "Sticks opens at its title, not scrolled as the one left: {:?}",
        run.texts()
    );
    assert_eq!(count(&run, EN.backup_flow_figure_later), 1, "still put off");
    put_one_off(&mut run);
    forward(&mut run);
    run.touch(&own(B::ChangePlan));
    run.rest();
    assert!(
        drawn(&run, EN.backup_flow_card_where),
        "from the Vaults card too"
    );
    forward(&mut run);
    assert_eq!(count(&run, EN.backup_flow_figure_later), 2);
}

/// Invariant: The flow left for Home, by Back from Where, or by the sidebar is resumed by the tile on its sticks; one cancelled is not, the tile beginning afresh.
/// Regression: The tile started a new flow over one in progress, or brought back one cancelled.
/// Owner: app
#[test]
fn the_tile_resumes_a_flow_left_and_not_one_cancelled() {
    let mut run = at_where(SIZES[0]);
    forward(&mut run);
    put_one_off(&mut run);
    press_the_tile(&mut run);
    assert_eq!(run.page(), backup_flow_page());
    assert_eq!(
        count(&run, EN.backup_flow_figure_later),
        1,
        "resumed from Home"
    );
    run.input(Input::Back);
    run.rest();
    assert!(
        drawn(&run, EN.backup_flow_card_where),
        "Back from the sticks is Where"
    );
    run.input(Input::Back);
    run.rest();
    assert_ne!(run.page(), backup_flow_page(), "Back on Where leaves");
    press_the_tile(&mut run);
    assert_eq!(run.page(), backup_flow_page());
    if drawn(&run, EN.backup_flow_card_where) {
        forward(&mut run);
    }
    assert_eq!(
        count(&run, EN.backup_flow_figure_later),
        1,
        "resumed after Back"
    );

    // On the small panel the flow's Cancel is in the ⋮ menu.
    if !has(&run, &flow(FlowPress::Cancel)) {
        run.touch(&Press::App(AppPress::More));
        run.rest();
    }
    run.touch(&flow(FlowPress::Cancel));
    run.rest();
    if has(&run, &flow(FlowPress::CancelSure)) {
        run.touch(&flow(FlowPress::CancelSure));
        run.rest();
    }
    assert_ne!(run.page(), backup_flow_page(), "Cancel leaves");
    press_the_tile(&mut run);
    assert!(
        drawn(&run, EN.backup_flow_card_where),
        "a new flow on Where"
    );
    forward(&mut run);
    assert_eq!(
        count(&run, EN.backup_flow_figure_later),
        0,
        "nothing kept of it"
    );
}

/// Invariant: A lock taken on Bring in the sticks (a key in the session, so the sticks wait for it) brings the next process back on the flow at its sticks, now drawn, not on Home; a flow left before the lock does not open.
/// Regression: The flow was carried but nothing opened its page after the lock, or it opened after every lock.
/// Owner: app
#[test]
fn a_lock_on_the_sticks_opens_the_flow_on_its_step_after_it() {
    let mut run = super::key_typed_on(Run::start(), super::ORDINARY);
    run.watch_text();
    press_the_tile(&mut run);
    forward(&mut run);
    assert!(drawn(&run, EN.medium_bring_in_sticks));
    lock_now(&mut run);
    let next = after_the_lock(&run);
    assert_eq!(next.page(), backup_flow_page(), "the flow opens");
    assert!(drawn(&next, EN.medium_bring_in_sticks), "on its step");
    assert!(
        next.draws_where(is_own(|b| matches!(b, B::AskLater(_)))),
        "its sticks drawn, clean after the lock"
    );

    let mut run = super::key_typed_on(Run::start(), super::ORDINARY);
    run.watch_text();
    press_the_tile(&mut run);
    forward(&mut run);
    run.input(Input::Back);
    run.rest();
    run.input(Input::Back);
    run.rest();
    assert_ne!(run.page(), backup_flow_page(), "Back on Where leaves");
    lock_now(&mut run);
    assert_ne!(
        after_the_lock(&run).page(),
        backup_flow_page(),
        "a flow left stays shut"
    );
}

/// Invariant: Lock and write on the Lock card locks at once, with no Lock sheet, keeping the flow, and the next process opens on its Write card.
/// Regression: The Lock card's press was dropped by the composite, so the flow could never reach its write.
/// Owner: app
#[test]
fn lock_and_write_locks_and_comes_back_on_write() {
    let (name, body) = faraday_backup_flow::test_support::kept_secure_boot_at_lock();
    let mut run = started_from(Carry {
        inbox: Vec::new(),
        outbox: Vec::new(),
        kept: vec![(name, body)],
    });
    assert_eq!(run.page(), backup_flow_page(), "the kept flow opens");
    assert!(drawn(&run, EN.backup_flow_card_lock), "on the Lock card");
    assert!(run.fixtures.kept().is_none());
    run.touch(&flow(FlowPress::continue_hit()));
    assert_eq!(run.sheets(), 0, "no Lock sheet asks");
    assert!(run.fixtures.kept().is_some(), "the lock kept the carry");
    let next = after_the_lock(&run);
    assert_eq!(next.page(), backup_flow_page());
    assert!(
        drawn(&next, EN.medium_write_the_sticks),
        "on Write: {:?}",
        next.texts()
    );
}

/// Back pressed until the flow is left.
pub(super) fn leave_by_back(run: &mut Run) {
    for _ in 0..8 {
        if run.page() != backup_flow_page() {
            return;
        }
        run.input(Input::Back);
        run.rest();
    }
}

/// Whether Tools' tiles are drawn: the page shown is Tools.
pub(super) fn on_tools(run: &Run) -> bool {
    run.draws_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Tools(
                faraday_tools_area::Press::Catalog(_)
            )))
        )
    })
}

/// Invariant: Back from a Secure Boot keys or GPG key flow brought back by a lock, with nothing before it in the new process, leaves for Tools, where these flows begin.
/// Regression: After the lock that writes its sticks, Back from the flow read Home and led there, not to Tools (main aedbdbd62).
/// Owner: app
#[test]
fn back_from_a_flow_brought_back_by_a_lock_lands_on_tools() {
    let mut run = super::key_typed_on(Run::start(), super::ORDINARY);
    run.watch_text();
    press_the_tile(&mut run);
    forward(&mut run);
    lock_now(&mut run);
    let mut next = after_the_lock(&run);
    assert_eq!(next.page(), backup_flow_page(), "the flow opens");
    leave_by_back(&mut next);
    assert!(on_tools(&next), "Secure Boot keys: {:?}", next.texts());

    let mut run = started_from(Carry {
        inbox: Vec::new(),
        outbox: Vec::new(),
        kept: vec![faraday_backup_flow::test_support::kept_gpg_at_vaults(2)],
    });
    assert_eq!(run.page(), backup_flow_page(), "the kept flow opens");
    leave_by_back(&mut run);
    assert!(on_tools(&run), "GPG key: {:?}", run.texts());
}
