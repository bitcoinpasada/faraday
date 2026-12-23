//! Make a new vault opens by itself once the backup flow's sticks are brought in and every vault of
//! the plan is new (`docs/BACKUP-FLOW.md` §4.3), by the presses a person makes: the Pull sheet first
//! while a stick is in.

use faraday_port::event::Input;
use faraday_present::FlowPress;
use faraday_strings::{EN, fill};
use faraday_vault_list::{Card, CreatePress, Press as ListPress};

use super::backup_flow_make::{forward, is_own};
use super::backup_flow_way_in::{backup_flow_page, drawn, press_the_tile, put_one_off};
use super::backup_kef_paper::{plug, pull_sheet};
use super::{Kit, Run};
use crate::Press;

/// A press of Make a new vault's form.
fn form(press: CreatePress) -> Press {
    Press::Vaults(faraday_vaults::Press::List(ListPress::Flow(
        FlowPress::Own(press),
    )))
}

fn form_up(run: &Run) -> bool {
    run.draws_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::List(ListPress::Flow(_)))
        )
    })
}

/// Invariant: Continue on Bring in the sticks with a stick still in and only new vaults in the plan opens the Pull sheet; once the stick is out, Make a new vault opens by itself under the plan's name for the first vault. Back from it is the Vaults card with Make for that vault, which opens nothing by itself again, and whose Make with a stick in asks for the stick the same way.
/// Regression: The person was left on the Vaults card, where the only thing to do was to press Make; or the form opened with the stick in and asked for it only at its last press.
/// Owner: app
#[test]
fn make_a_new_vault_opens_by_itself_once_the_stick_is_out() {
    let kit = Kit::with_an_empty_stick();
    let mut run = Run::start_kit(&kit.0, 1366, 768, 96);
    plug(&mut run, false);
    run.watch_text();
    press_the_tile(&mut run);
    forward(&mut run);
    put_one_off(&mut run);
    put_one_off(&mut run);
    plug(&mut run, true);
    forward(&mut run);
    assert!(pull_sheet(&run), "the Pull sheet: {:?}", run.texts());
    assert!(!form_up(&run));

    plug(&mut run, false);
    assert!(!pull_sheet(&run), "it goes with the stick");
    assert!(form_up(&run), "the form: {:?}", run.texts());
    run.touch(&form(CreatePress::Card(Card::Name)));
    run.rest();
    let name = fill(EN.backup_flow_vault_n, &["1"]);
    assert!(drawn(&run, &name), "its name: {:?}", run.texts());

    for _ in 0..4 {
        if run.page() != backup_flow_page() {
            run.input(Input::Back);
            run.rest();
        }
    }
    assert_eq!(run.page(), backup_flow_page(), "Back from the form");
    assert!(drawn(&run, EN.backup_flow_card_vaults) && !form_up(&run));
    plug(&mut run, true);
    let make = is_own(|b| matches!(b, faraday_backup_flow::Press::Create(0)));
    run.touch_where(make);
    run.rest();
    assert!(pull_sheet(&run) && !form_up(&run), "{:?}", run.texts());
    plug(&mut run, false);
    assert!(form_up(&run), "Make, once the stick is out");
}
