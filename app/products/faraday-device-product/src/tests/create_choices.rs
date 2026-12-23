//! Make a new wallet keeps one Your choices from its first step to its end: the pick for a key
//! stands inside it under the answers made and goes once answered, the key taken is a row that a
//! press reopens, and the step count counts main steps. Driven by drawn presses alone, on a wide window (Your choices is the pane at the card's
//! left) and the small panel (its sheet).
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press.

use faraday_create::{NewKind, Press as C, Step};
use faraday_present::FlowPress as F;
use faraday_present::Pressed as _;

use super::{
    ORDINARY, ORDINARY_TOO, Run, create_flow, create_press, has, key_typed_on, shows, with_typed_at,
};
use crate::{AppPress, Press};

const WIDE: (u16, u16, u16) = (1280, 800, 160);
const NARROW: (u16, u16, u16) = (480, 640, 286);

fn create(p: F<Step, C>) -> Press {
    create_flow(p)
}

/// Make a new wallet opened by Home's tile, a single key backed up as words, on its Keys step.
fn at_keys(mut run: Run) -> Run {
    let make = Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    )));
    if !has(&run, &make) {
        run.touch(&Press::App(AppPress::Open(crate::Page::Device(
            faraday_device::Page::Home,
        ))));
    }
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    for press in [
        C::Vault(faraday_present::vault_first::VaultPress::No),
        C::Kind(NewKind::NativeSegwit.index()),
        C::Backup(faraday_forms::Form::Words.code()),
    ] {
        run.rest();
        let press = create_press(press);
        run.scroll_to(&press);
        run.touch(&press);
    }
    run.rest();
    run.watch_text();
    run
}

/// Two ordinary keys loaded, then [`at_keys`].
fn with_two_keys(size: (u16, u16, u16)) -> Run {
    at_keys(key_typed_on(with_typed_at(size, ORDINARY), ORDINARY_TOO))
}

/// The held key rows of the pick.
fn key_row(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::Create(F::Own(C::SlotHere(..)))
        )))
    )
}

/// A key taken for a slot, its row in Your choices.
fn taken_row(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::Create(F::Own(C::SlotPick(_)))
        )))
    )
}

fn count(run: &Run, is: impl Fn(&Press) -> bool) -> usize {
    run.runtime.hits().iter().filter(|h| is(&h.press)).count()
}

fn top_of(run: &Run, press: &Press) -> Option<i32> {
    run.runtime
        .hits()
        .iter()
        .find(|h| h.press == *press)
        .map(|h| h.rect.y)
}

/// Your choices where the window has a pane: already drawn. On the small panel it is the bar's
/// button and a sheet, opened here.
fn choices_shown((w, _, _): (u16, u16, u16), run: &mut Run) {
    if w < 1000 && !has(run, &create(F::Open(Step::Kind))) {
        run.touch(&create(F::ChoicesOpen));
        run.rest();
    }
}

/// The sheet of Your choices put away on the small panel.
fn choices_put_away((w, _, _): (u16, u16, u16), run: &mut Run) {
    if w < 1000 && has(run, &create(F::ChoicesClose)) {
        run.touch(&create(F::ChoicesClose));
        run.rest();
    }
}

/// Whether the heading reads `t`: the card is scrolled to its top first.
fn heading_reads(run: &mut Run, t: &str) -> bool {
    run.wheel_until(&|_| false, -40);
    run.rest();
    shows(run, t)
}

/// Invariant: At Make a new wallet's Keys step Your choices stays drawn, the earlier answers (Vault, Kind, Backup form) still rows that can be pressed, and the pick stands inside it under them; the key pressed becomes one row under Keys and the pick goes, a press on that row brings the pick back, and the heading reads Step 4 of 5 throughout.
/// Regression: Your choices replaced by the pick at the Keys step (the owner's "two flows mashed together"), the key taken left as a fact in the card with Change and Clear, or the count changing with the nested question.
/// Owner: app
#[test]
fn your_choices_stays_at_keys_with_the_pick_inside_it_and_the_key_taken_is_a_row() {
    for size in [WIDE, NARROW] {
        let mut run = with_two_keys(size);
        assert!(
            heading_reads(&mut run, "Step 4 of 5"),
            "{size:?}: the heading at Keys: {:?}",
            run.texts()
        );
        assert_eq!(count(&run, key_row), 2, "{size:?}: the held keys' rows");
        assert_eq!(count(&run, taken_row), 0, "{size:?}: no key taken yet");
        if size == WIDE {
            // The pane holds the answers made, and the pick under them.
            let kind = top_of(&run, &create(F::Open(Step::Kind))).expect("the Kind row");
            assert!(has(&run, &create(F::Open(Step::BackupForm))));
            let pick = top_of(&run, &run_first(&run, key_row)).expect("a key row");
            assert!(kind < pick, "the pick stands under the answers made");
        }
        choices_shown(size, &mut run);
        assert!(
            has(&run, &create(F::Open(Step::Vault))),
            "{size:?}: Vault row"
        );
        assert!(
            has(&run, &create(F::Open(Step::Kind))),
            "{size:?}: Kind row"
        );
        assert!(
            has(&run, &create(F::Open(Step::BackupForm))),
            "{size:?}: Backup form row"
        );
        choices_put_away(size, &mut run);

        run.touch_where(key_row);
        run.rest();
        assert!(
            heading_reads(&mut run, "Step 4 of 5"),
            "{size:?}: the heading after"
        );
        assert_eq!(count(&run, key_row), 0, "{size:?}: the pick is gone");
        choices_shown(size, &mut run);
        assert!(
            has(&run, &create(F::Open(Step::Kind))),
            "{size:?}: Your choices stays"
        );
        // The small panel's sheet scrolls: the person turns it to the key's row.
        run.wheel_until(&taken_row, 40);
        assert_eq!(
            count(&run, taken_row),
            1,
            "{size:?}: the key taken is a row: {:?} {:?}",
            run.texts(),
            run.runtime
                .hits()
                .iter()
                .map(|h| h.press.kind())
                .collect::<Vec<_>>()
        );
        run.touch_where(taken_row);
        run.rest();
        choices_put_away(size, &mut run);
        assert_eq!(
            count(&run, key_row),
            2,
            "{size:?}: the row brings the pick back"
        );
        assert!(
            heading_reads(&mut run, "Step 4 of 5"),
            "{size:?}: the heading again"
        );
    }
}

fn run_first(run: &Run, is: impl Fn(&Press) -> bool) -> Press {
    run.runtime
        .hits()
        .iter()
        .find(|h| is(&h.press))
        .map(|h| h.press.clone())
        .expect("a control")
}
