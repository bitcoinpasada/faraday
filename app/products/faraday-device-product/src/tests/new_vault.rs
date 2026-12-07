//! Make a new vault, a step flow the container draws: made by drawn presses alone on the small
//! panel and on a wide window, refused in `main`'s order, and left by Cancel with nothing kept.

#![cfg(test)]

use faraday_pass_field::{Press as PassPress, Which};
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_vault_list::{CreatePress, Press as ListPress};

use super::Run;
use crate::{AppPress, Press};

/// The session's fixed randomness in these runs.
const RANDOM: [u8; 32] = [9; 32];

fn list(press: ListPress) -> Press {
    Press::Vaults(faraday_vaults::Press::List(press))
}

fn flow(press: FlowPress<faraday_vault_list::Step, CreatePress>) -> Press {
    list(ListPress::Flow(press))
}

fn passphrase_box(which: Which) -> Press {
    flow(FlowPress::Own(CreatePress::Pass(0, PassPress::Box(which))))
}

impl Run {
    /// The device's runtime on a `width` by `height` display, the session's randomness given,
    /// with Make a new vault opened from the vault list by its drawn New vault.
    fn at_new_vault(width: u16, height: u16, dpi: u16) -> Run {
        let mut fixtures = faraday_fixture_adapters::Fixtures::device(std::path::Path::new(""));
        fixtures.display_of(width, height, dpi);
        fixtures.randomness(RANDOM);
        let runtime = faraday_runtime::Runtime::new(
            crate::Device,
            std::sync::Arc::new(super::NoWake),
            faraday_runtime::Workers::Inline,
        );
        let mut run = Run {
            runtime,
            fixtures,
            last: Vec::new(),
            size: (width, height),
        };
        run.settle();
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
        run.touch(&list(ListPress::Create));
        run.watch_text();
        run
    }

    /// Types `text` into passphrase box `which`, pressed first as a person does.
    fn type_into(&mut self, which: Which, text: &str) {
        self.touch(&passphrase_box(which));
        for c in text.chars() {
            self.input(faraday_port::event::Input::Key(
                faraday_port::event::Key::Char(c),
            ));
        }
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

/// Invariant: Cancel on Make a new vault with a passphrase typed asks first, and once confirmed the flow is left for the vault list with nothing of the form kept: New vault opens a blank one.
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
    assert!(run.draws_where(|p| *p == list(ListPress::Create)));
    run.touch(&list(ListPress::Create));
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
