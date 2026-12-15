//! Make a new wallet keeps one Your choices from its first step to its end: the pick for a key
//! stands inside it under the answers made and goes once answered, the key taken is a row that a
//! press reopens, the step count counts main steps, and going back over a key being made asks
//! first. Driven by drawn presses alone, on a wide window (Your choices is the pane at the card's
//! left) and the small panel (its sheet).

use faraday_create::{NewKind, Press as C, Step};
use faraday_key_making::{Press as M, Way};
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

/// No key loaded, the card's hex pad filled with 32 zero digits: a key being made.
fn rolled(size: (u16, u16, u16)) -> Run {
    let mut run = at_keys(Run::start_at(size.0, size.1, size.2));
    for press in [
        C::Making(M::Words(12)),
        C::OtherWays,
        C::Making(M::Way(Way::Hex.index())),
    ] {
        run.rest();
        run.touch(&create_press(press));
    }
    for _ in 0..32 {
        run.rest();
        run.touch(&create_press(C::Making(M::Hex('0'))));
    }
    run.rest();
    run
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

/// Whether the digits rolled for the key are still held: the pad says how many of the 32.
fn rolls_held(run: &Run) -> bool {
    run.texts().iter().any(|t| t == "32 of 32 digits")
}

fn back(run: &mut Run) {
    run.touch_where(|p| p.kind() == "faraday-present.Back" || *p == Press::App(AppPress::Back));
    run.rest();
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

/// Invariant: Back over the digits rolled for a key asks first and names them: Keep going stays on Keys with the digits kept, and Go back leaves the step and puts the making away, so Keys asks again from the start.
/// Regression: Back leaving Keys with the rolls held out of sight, or dropping them without asking.
/// Owner: app
#[test]
fn back_over_a_key_being_made_asks_first_and_names_it() {
    for size in [WIDE, NARROW] {
        let mut run = rolled(size);
        assert!(rolls_held(&run), "{size:?}: the digits stand");
        back(&mut run);
        assert!(
            shows(&run, "Go back?"),
            "{size:?}: Back asks: {:?}",
            run.texts()
        );
        assert!(
            run.texts()
                .iter()
                .any(|t| t.contains("This clears the entries")),
            "{size:?}: it names what goes: {:?}",
            run.texts()
        );
        run.touch(&create(F::ClearNot));
        run.rest();
        assert!(!shows(&run, "Go back?"), "{size:?}: Keep going answers it");
        assert!(rolls_held(&run), "{size:?}: the digits are kept");
        back(&mut run);
        run.touch(&create(F::ClearSure));
        run.rest();
        assert!(
            heading_reads(&mut run, "Step 3 of 5"),
            "{size:?}: Go back went back: {:?}",
            run.texts()
        );
        run.touch(&create_press(C::Backup(faraday_forms::Form::Words.code())));
        run.rest();
        assert!(
            heading_reads(&mut run, "Step 4 of 5"),
            "{size:?}: on Keys again"
        );
        assert!(!rolls_held(&run), "{size:?}: the making begins afresh");
    }
}

/// Invariant: A row of Your choices pressed over a key being made asks first as Back does: Go back opens that step and puts the making away.
/// Regression: A row of Your choices leaving Keys with the digits held out of sight.
/// Owner: app
#[test]
fn a_row_of_your_choices_over_a_key_being_made_asks_first() {
    for size in [WIDE, NARROW] {
        let mut run = rolled(size);
        choices_shown(size, &mut run);
        run.touch(&create(F::Open(Step::Kind)));
        run.rest();
        assert!(
            shows(&run, "Go back?"),
            "{size:?}: the row asks: {:?}",
            run.texts()
        );
        run.touch(&create(F::ClearSure));
        run.rest();
        assert!(
            heading_reads(&mut run, "Step 2 of 5"),
            "{size:?}: Kind is open: {:?}",
            run.texts()
        );
    }
}

/// Invariant: Entering Make a new wallet from Home's tile and leaving it by Cancel each turn through the page's fade (the pane and the step become one card and back), never a cut.
/// Regression: A flow entered or left in one frame.
/// Owner: app
#[test]
fn entering_and_leaving_the_flow_fade() {
    for size in [WIDE, NARROW] {
        let mut run = Run::start_at(size.0, size.1, size.2);
        run.watch_text();
        run.rest();
        assert!(!run.runtime.seen().turning, "{size:?}: at rest on Home");
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Make,
        ))));
        assert!(run.runtime.seen().turning, "{size:?}: entering fades");
        run.rest();
        assert!(
            heading_reads(&mut run, "Step 1"),
            "{size:?}: in the flow: {:?}",
            run.texts()
        );
        super::press_cancel(&mut run, |p| *p == create(F::Cancel));
        assert!(run.runtime.seen().turning, "{size:?}: leaving fades");
    }
}
