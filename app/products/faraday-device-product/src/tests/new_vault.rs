//! Make a new vault, a step flow the container draws: made by drawn presses alone on the small
//! panel and on a wide window, refused in `main`'s order (by the press and by Enter), walked back
//! a step at a time, left by Cancel with nothing kept, and by the sidebar or Home kept until a
//! lock.

#![cfg(test)]

use faraday_pass_field::{Press as PassPress, Which};
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_vault_list::{CreatePress, Press as ListPress};

use super::Run;
use super::add_randomness_menu::there_and_back;
use crate::{AppPress, Press};

/// The session's fixed randomness in these runs.
const RANDOM: [u8; 32] = [9; 32];

fn list(press: ListPress) -> Press {
    Press::Vaults(faraday_vaults::Press::List(press))
}

pub(super) fn flow(press: FlowPress<faraday_vault_list::Step, CreatePress>) -> Press {
    list(ListPress::Flow(press))
}

pub(super) fn passphrase_box(which: Which) -> Press {
    flow(FlowPress::Own(CreatePress::Pass(0, PassPress::Box(which))))
}

impl Run {
    /// The device's runtime on a `width` by `height` display, the session's randomness given,
    /// with Make a new vault open, as Vaults pressed with no vault file in Files opens it.
    pub(super) fn at_new_vault(width: u16, height: u16, dpi: u16) -> Run {
        Run::at_new_vault_on(std::path::Path::new(""), width, height, dpi)
    }

    /// As [`Run::at_new_vault`], with the stick folders of `kit` plugged in from the start.
    fn at_new_vault_on(kit: &std::path::Path, width: u16, height: u16, dpi: u16) -> Run {
        let mut fixtures = faraday_fixture_adapters::Fixtures::device(kit);
        fixtures.display_of(width, height, dpi);
        fixtures.randomness(RANDOM);
        let _runtime = faraday_runtime::Runtime::new(
            crate::Device,
            std::sync::Arc::new(super::NoWake),
            faraday_runtime::Workers::Inline,
        );
        let mut run = Run::start_with(fixtures, width, height);
        // Vaults from the navigation where it is drawn (a wide window), else from Home's place.
        let nav = Press::App(AppPress::Open(crate::Page::Vaults(
            faraday_vaults::Page::Vaults,
        )));
        if run.draws_where(|p| *p == nav) {
            run.touch(&nav);
        } else {
            run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
                faraday_home::Press::Place(faraday_home::Place::Vaults),
            ))));
        }
        run.watch_text();
        run
    }

    /// Types `text` into passphrase box `which`, pressed first as a person does.
    pub(super) fn type_into(&mut self, which: Which, text: &str) {
        self.touch(&passphrase_box(which));
        for c in text.chars() {
            self.input(faraday_port::event::Input::Key(
                faraday_port::event::Key::Char(c),
            ));
        }
        // The small panel's keyboard rises, and the page follows the box above it.
        self.rest();
    }

    fn shows(&self, line: &str) -> bool {
        self.texts().iter().any(|t| t.contains(line))
    }
}

/// Make a vault on a display of this size by drawn presses alone: the passphrase typed twice and
/// Create vault, the container's Continue; the made vault is left locked and its Unlock opens.
fn made_by_presses(width: u16, height: u16, dpi: u16) {
    let mut run = Run::at_new_vault(width, height, dpi);
    assert!(run.shows(EN.vault_create_a_vault));
    run.type_into(Which::First, "correct horse");
    run.type_into(Which::Again, "correct horse");
    run.touch(&flow(FlowPress::continue_hit()));
    run.rest();
    let unlock = faraday_vaults::ANCHORS[1];
    assert_eq!(run.page(), (unlock.scope, unlock.n));
}

/// Invariant: a vault is made from Make a new vault by drawn presses alone, its passphrase typed twice and Create vault pressed, on the small panel and on a wide window, and it ends locked at its Unlock.
/// Regression: Create a vault was a hand-drawn form with its own Create and Cancel buttons, off the step-flow container.
/// Owner: app
#[test]
fn a_vault_is_made_by_drawn_presses_on_the_small_panel() {
    made_by_presses(480, 640, 286);
}

/// Invariant: a vault is made from Make a new vault by drawn presses alone on a wide window, where Your choices stands beside the card.
/// Regression: Create a vault was a hand-drawn form with its own Create and Cancel buttons, off the step-flow container.
/// Owner: app
#[test]
fn a_vault_is_made_by_drawn_presses_on_a_wide_window() {
    made_by_presses(1366, 768, 96);
}

/// Invariant: On the Pi's panel Make a new vault's passphrases offer Add randomness in the ⋮, and Back from it returns to the form with the passphrase typed.
/// Regression: The row was missing, so a person on the small panel could not add their own randomness to what Create vault was about to draw.
/// Owner: app
#[test]
fn a_new_vaults_menu_adds_randomness_and_keeps_the_passphrase() {
    let mut run = Run::at_new_vault(480, 640, 286);
    run.type_into(Which::First, "correct horse");
    there_and_back(&mut run);
    run.type_into(Which::Again, "correct horse");
    run.touch(&flow(FlowPress::continue_hit()));
    run.rest();
    let unlock = faraday_vaults::ANCHORS[1];
    assert_eq!(run.page(), (unlock.scope, unlock.n), "{:?}", run.texts());
}

/// Invariant: Create vault refuses in `main`'s order, by its drawn press: an empty passphrase first, then one not typed twice alike, and nothing is made while it refuses.
/// Regression: a refusal was worded for a later cause while an earlier one still held, or a refused Create began a make.
/// Owner: app
#[test]
fn create_vault_refuses_in_order() {
    let mut run = Run::at_new_vault(1366, 768, 96);
    let create = flow(FlowPress::continue_hit());
    run.touch(&create);
    run.rest();
    assert!(run.shows(EN.vaults_every_passphrase), "{:?}", run.texts());
    run.type_into(Which::First, "correct horse");
    run.type_into(Which::Again, "correct horsf");
    run.touch(&create);
    run.rest();
    assert!(run.shows(EN.vaults_each_passphrase), "{:?}", run.texts());
    assert!(!run.shows(EN.vaults_every_passphrase));
    assert_eq!(run.page(), {
        let a = faraday_vaults::ANCHORS[0];
        (a.scope, a.n)
    });
}

/// Invariant: Cancel on Make a new vault with a passphrase typed asks first, and once confirmed the flow is left for the page Vaults was pressed on with nothing of the form kept: Vaults opens a blank one.
/// Regression: Create a vault had its own Cancel, off the container, which asked nothing before a typed passphrase was lost.
/// Owner: app
#[test]
fn cancel_asks_then_leaves_nothing_kept() {
    let mut run = Run::at_new_vault(1366, 768, 96);
    // Opened from the list, no item waits: the card carries no "Then:" chip.
    let then = EN.vault_then.trim_end_matches("{}");
    assert!(!run.texts().iter().any(|t| t.starts_with(then)));
    run.type_into(Which::First, "correct horse");
    run.touch(&flow(FlowPress::Cancel));
    let sure = flow(FlowPress::CancelSure);
    assert!(run.draws_where(|p| *p == sure));
    run.touch(&sure);
    run.rest();
    let home = faraday_home::ANCHORS[0];
    assert_eq!(run.page(), (home.scope, home.n));
    run.touch(&Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    ))));
    run.rest();
    run.touch(&flow(FlowPress::continue_hit()));
    run.rest();
    assert!(run.shows(EN.vaults_every_passphrase));
}

/// Invariant: Enter on the second box of the passphrase starts Create vault as its drawn press does, and the made vault ends locked at its Unlock.
/// Regression: Enter on the last box went nowhere once Create vault became the container's Continue.
/// Owner: app
#[test]
fn enter_on_the_second_box_makes_the_vault() {
    let mut run = Run::at_new_vault(480, 640, 286);
    run.type_into(Which::First, "correct horse");
    run.type_into(Which::Again, "correct horse");
    run.input(faraday_port::event::Input::Key(
        faraday_port::event::Key::Enter,
    ));
    run.rest();
    let unlock = faraday_vaults::ANCHORS[1];
    assert_eq!(run.page(), (unlock.scope, unlock.n));
}

/// Which of Make a new vault's steps is open, by what its card draws: the size rows,
/// the machines, the costs, or the passphrase's box.
fn open_step(run: &Run) -> Option<faraday_vault_list::Step> {
    use faraday_vault_list::{Card, Step};
    let card = |c: fn(&Card) -> bool| {
        run.draws_where(|p| matches!(p, Press::Vaults(faraday_vaults::Press::List(ListPress::Flow(FlowPress::Own(CreatePress::Card(k))))) if c(k)))
    };
    if card(|k| matches!(k, Card::SizeRow(_))) {
        Some(Step::Preset)
    } else if card(|k| matches!(k, Card::Here | Card::Machine(_))) {
        Some(Step::Where)
    } else if card(|k| matches!(k, Card::Preset(_))) {
        Some(Step::Cost)
    } else if run.draws_where(|p| *p == passphrase_box(Which::First)) {
        Some(Step::Phrases)
    } else {
        None
    }
}

/// Invariant: Enter on the last passphrase box is Create vault's press: a refusal shows once, at the container's foot, and goes at the next key; with the passphrase fixed, Create vault makes the vault.
/// Regression: Enter went around the flow's Continue and the card drew its own refusal line, which stayed after the passphrase was fixed and stood with the foot's.
/// Owner: app
#[test]
fn enter_refuses_once_at_the_foot_and_the_reason_goes() {
    let mut run = Run::at_new_vault(1366, 768, 96);
    run.type_into(Which::First, "correct horse");
    run.type_into(Which::Again, "correct horsf");
    let enter = faraday_port::event::Input::Key(faraday_port::event::Key::Enter);
    run.input(enter);
    run.rest();
    let reason = |run: &Run| {
        run.texts()
            .iter()
            .filter(|t| t.contains(EN.vaults_each_passphrase))
            .count()
    };
    assert_eq!(reason(&run), 1, "{:?}", run.texts());
    run.input(faraday_port::event::Input::Key(
        faraday_port::event::Key::Backspace,
    ));
    run.input(faraday_port::event::Input::Key(
        faraday_port::event::Key::Char('e'),
    ));
    run.rest();
    assert_eq!(reason(&run), 0, "{:?}", run.texts());
    run.touch(&flow(FlowPress::continue_hit()));
    run.rest();
    let unlock = faraday_vaults::ANCHORS[1];
    assert_eq!(run.page(), (unlock.scope, unlock.n));
}

/// Invariant: after Customise, Back and Escape go back one step at a time inside Make a new vault (Unlock cost to Opens on, Opens on to Size, the passphrases to Unlock cost), never out of it, and the passphrase typed is kept: Create vault makes the vault.
/// Regression: with Customise the size step left the order, so Back from Opens on left the flow and dropped the typed passphrases without asking.
/// Owner: app
#[test]
fn back_after_customise_stays_in_the_flow_and_keeps_the_passphrase() {
    let mut run = Run::at_new_vault(480, 640, 286);
    run.type_into(Which::First, "correct horse");
    run.type_into(Which::Again, "correct horse");
    let back = faraday_port::event::Input::Back;
    let escape = faraday_port::event::Input::Key(faraday_port::event::Key::Escape);
    use faraday_vault_list::Step;
    let on = |run: &Run, step: Step| open_step(run) == Some(step);
    assert!(on(&run, Step::Phrases), "{:?}", run.texts());
    run.input(back);
    run.rest();
    assert!(on(&run, Step::Preset), "{:?}", run.texts());
    let customise = flow(FlowPress::Own(CreatePress::Card(
        faraday_vault_list::Card::Customise,
    )));
    run.touch(&customise);
    run.rest();
    assert!(on(&run, Step::Where), "{:?}", run.texts());
    // Opens on: Back opens Size, inside the flow.
    run.input(escape);
    run.rest();
    assert!(on(&run, Step::Preset), "{:?}", run.texts());
    run.touch(&customise);
    run.touch(&flow(FlowPress::continue_hit()));
    run.rest();
    assert!(on(&run, Step::Cost), "{:?}", run.texts());
    // Unlock cost: Back opens Opens on.
    run.input(back);
    run.rest();
    assert!(on(&run, Step::Where), "{:?}", run.texts());
    run.touch(&flow(FlowPress::continue_hit()));
    run.touch(&flow(FlowPress::continue_hit()));
    run.rest();
    assert!(on(&run, Step::Phrases), "{:?}", run.texts());
    // The passphrases: Back opens Unlock cost, and Continue comes back to them.
    run.input(escape);
    run.rest();
    assert!(on(&run, Step::Cost), "{:?}", run.texts());
    run.touch(&flow(FlowPress::continue_hit()));
    run.rest();
    assert!(on(&run, Step::Phrases), "{:?}", run.texts());
    run.touch(&flow(FlowPress::continue_hit()));
    run.rest();
    let unlock = faraday_vaults::ANCHORS[1];
    assert_eq!(run.page(), (unlock.scope, unlock.n));
}

/// Leaves the vault pages by the drawn page press `is` picks while Make a new vault is up with a
/// passphrase typed and shown behind its eye, and opens Vaults again: the page away draws none of
/// it, the flow comes back on its passphrase step with the passphrase kept and masked, and its
/// eye opened again draws it.
fn left_by(width: u16, height: u16, dpi: u16, is: impl Fn(&Press) -> bool) {
    const TYPED: &str = "correct horse";
    let mut run = Run::at_new_vault(width, height, dpi);
    run.touch(&flow(FlowPress::Own(CreatePress::Pass(0, PassPress::Eye))));
    run.type_into(Which::First, TYPED);
    assert!(
        run.shows(TYPED),
        "the passphrase typed is drawn behind its open eye"
    );
    // The small panel's keyboard covers the places at the foot: Escape in the box puts it away.
    if !run.draws_where(&is) {
        run.input(faraday_port::event::Input::Key(
            faraday_port::event::Key::Escape,
        ));
        run.rest();
    }
    let hit = run
        .runtime
        .hits()
        .iter()
        .find(|h| is(&h.press))
        .map(|h| h.press.clone());
    let Some(leave) = hit else {
        panic!("no such press drawn");
    };
    run.touch(&leave);
    run.rest();
    assert_ne!(run.page(), {
        let a = faraday_vaults::ANCHORS[0];
        (a.scope, a.n)
    });
    assert!(
        !run.texts().iter().any(|t| t.contains(TYPED)),
        "the page away draws none of it"
    );
    let nav = Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    )));
    if run.draws_where(|p| *p == nav) {
        run.touch(&nav);
    } else {
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Vaults),
        ))));
    }
    run.rest();
    assert!(
        run.draws_where(|p| *p == passphrase_box(Which::First)),
        "the flow is resumed on its passphrase step: {:?}",
        run.texts()
    );
    assert!(
        !run.texts().iter().any(|t| t.contains(TYPED)),
        "the passphrase is masked on return: {:?}",
        run.texts()
    );
    run.touch(&flow(FlowPress::Own(CreatePress::Pass(0, PassPress::Eye))));
    run.rest();
    assert!(
        run.shows(TYPED),
        "the passphrase is kept: {:?}",
        run.texts()
    );
}

/// Invariant: leaving Make a new vault by the sidebar for another area, a passphrase typed, keeps the flow off the screen: Vaults opened again resumes it on its passphrase step, the passphrase masked until its eye is opened.
/// Regression: a page change emptied the flow, so the person coming back typed the passphrase again; or the flow came back with the passphrase on screen without its eye (main 0eccbc55f).
/// Owner: app
#[test]
fn the_sidebar_keeps_the_flow_for_vaults_opened_again() {
    left_by(1366, 768, 96, |p| {
        matches!(
            p,
            Press::App(AppPress::Open(crate::Page::Device(
                faraday_device::Page::Tools(_)
            )))
        )
    });
}

/// Invariant: leaving Make a new vault for Home, a passphrase typed, keeps the flow off the screen on the wide window and on the small panel: Vaults opened again resumes it, the passphrase masked until its eye is opened.
/// Regression: a page change emptied the flow, so the person coming back typed the passphrase again; or the flow came back with the passphrase on screen without its eye.
/// Owner: app
#[test]
fn home_keeps_the_flow_for_vaults_opened_again() {
    let home = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Open(crate::Page::Device(
                faraday_device::Page::Home
            )))
        )
    };
    left_by(1366, 768, 96, home);
    left_by(480, 640, 286, home);
}

/// Make a new vault opened with the stick of an empty kit pulled out first (a field takes no key
/// while one is in), and "zebrapass" typed into the first passphrase box with its eye open.
fn zebrapass_shown_on_make_a_new_vault(kit: &super::Kit) -> Run {
    use faraday_fixture_adapters::Scripted;
    let stick = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
    let mut run = Run::at_new_vault_on(&kit.0, 480, 640, 286);
    run.fixtures.input(&[Scripted::Stick(stick, false)]);
    run.settle();
    run.rest();
    run.touch(&flow(FlowPress::Own(CreatePress::Pass(0, PassPress::Eye))));
    run.type_into(Which::First, "zebrapass");
    assert!(
        run.shows("zebrapass"),
        "the passphrase typed is drawn: {:?}",
        run.texts()
    );
    run
}

/// Puts away any sheet still up by its drawn Cancel, checks by its drawn title that the page is
/// still Make a new vault's passphrase step, and opens the eye again: every sheet over the page
/// closed it.
fn back_on_the_passphrase_with_the_eye_open(run: &mut Run) {
    let away = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Power(
                faraday_power::Press::Away
            )))
        )
    };
    if run.sheets() > 0 {
        run.touch_where(away);
        run.rest();
    }
    assert_eq!(run.sheets(), 0, "no sheet is up: {:?}", run.texts());
    assert!(
        run.draws_where(|p| *p == passphrase_box(Which::First)),
        "the page is still the passphrase step: {:?}",
        run.texts()
    );
    run.touch(&flow(FlowPress::Own(CreatePress::Pass(0, PassPress::Eye))));
    run.rest();
}

/// Invariant: a stick put in empties the passphrase typed on Make a new vault: pulled out again, the page still on the passphrase step and its eye opened again, the passphrase is not drawn.
/// Regression: Make a new vault's owner did not pass a stick's arrival on to its passphrase fields, so a passphrase typed there survived a stick put in; only the runtime's one call empties every field.
/// Owner: app
#[test]
fn a_stick_put_in_empties_the_passphrase_typed_on_make_a_new_vault() {
    use faraday_fixture_adapters::Scripted;
    let stick = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
    let kit = super::Kit::with_an_empty_stick();
    let mut run = zebrapass_shown_on_make_a_new_vault(&kit);
    run.fixtures.input(&[Scripted::Stick(stick.clone(), true)]);
    run.settle();
    run.rest();
    assert_eq!(run.sheets(), 1, "the stick raised the Lock sheet");
    run.fixtures.input(&[Scripted::Stick(stick, false)]);
    run.settle();
    run.rest();
    back_on_the_passphrase_with_the_eye_open(&mut run);
    assert!(
        !run.shows("zebrapass"),
        "the passphrase is gone: {:?}",
        run.texts()
    );
}

/// Invariant: the Power sheet opened from the menu over Make a new vault and put away, with no stick put in, keeps the passphrase typed: its eye opened again, the passphrase is drawn.
/// Regression: a sheet over the page emptied the passphrase field, so the person lost what they typed to any sheet, or the stick's test above passed only because the sheet closed the eye.
/// Owner: app
#[test]
fn the_power_sheet_put_away_keeps_the_passphrase_typed_on_make_a_new_vault() {
    let kit = super::Kit::with_an_empty_stick();
    let mut run = zebrapass_shown_on_make_a_new_vault(&kit);
    run.touch(&Press::App(AppPress::More));
    run.rest();
    run.touch(&Press::App(AppPress::Power));
    run.rest();
    assert_eq!(run.sheets(), 1, "the Power sheet is up: {:?}", run.texts());
    back_on_the_passphrase_with_the_eye_open(&mut run);
    assert!(
        run.shows("zebrapass"),
        "the passphrase is kept: {:?}",
        run.texts()
    );
}
