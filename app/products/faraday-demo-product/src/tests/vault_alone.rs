//! Vaults with no vault file in Faraday Demo: Practice keeps the page, whose strip offers the
//! samples; on Testnet, with none on offer, Make a new vault opens by itself.

use faraday_present::FlowPress;

use super::Run;
use super::vault_dice::press;
use crate::Press;

/// A press of Make a new vault's own bar, card or foot.
fn of_the_form(p: &Press) -> bool {
    matches!(
        p,
        Press::Vaults(faraday_vaults::Press::List(
            faraday_vault_list::Press::Flow(_)
        ))
    )
}

fn press_vaults(run: &mut Run) {
    run.touch(&Press::App(faraday_online::Press::Open(
        faraday_online::Page::Vaults(faraday_kernel::vaults::Page::Vaults),
    )));
    run.rest();
}

/// Invariant: In Faraday Demo Vaults pressed with no vault file keeps its page in Practice, which has samples to offer; on Testnet it opens Make a new vault, whose Cancel goes back to the page Vaults was pressed on.
/// Regression: The Demo sent the press to no one, so Testnet showed an empty list; or Practice went past the page its samples are offered on (main c1603fb1f).
/// Owner: app
#[test]
fn vaults_opens_make_a_new_vault_where_no_samples_are_offered() {
    let mut run = Run::start();
    press_vaults(&mut run);
    assert!(!run.draws_where(&of_the_form), "Practice keeps the page");
    run.touch(&Press::App(faraday_online::Press::Open(
        faraday_online::Page::Settings(faraday_settings::Page::Settings),
    )));
    run.rest();
    run.touch(&Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    )));
    run.rest();
    run.touch(&Press::App(faraday_online::Press::Device(
        faraday_device::Press::Power(faraday_power::Press::Lock),
    )));
    run.rest();
    let from = run.page();
    press_vaults(&mut run);
    assert!(run.draws_where(&of_the_form), "Testnet has no samples");
    run.touch_where(&|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::List(
                faraday_vault_list::Press::Flow(FlowPress::Cancel)
            ))
        )
    });
    run.rest();
    assert_eq!(run.page(), from);
    assert!(!run.draws_where(&of_the_form));
}

/// Invariant: In Faraday Demo's small window, where Cancel is a row of the ⋮, Cancel on Make a new vault with a passphrase typed puts the menu away and asks; the yes leaves the form.
/// Regression: The menu stayed up over the question, so Cancel seemed to do nothing and the passphrase stayed.
/// Owner: app
#[test]
fn cancel_in_the_menu_asks_in_the_menus_place() {
    let list = |p| Press::Vaults(faraday_vaults::Press::List(p));
    let form = |p| list(faraday_vault_list::Press::Flow(p));
    let mut run = Run::start_at(480, 640, 286);
    press(
        &mut run,
        Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Vaults),
        ))),
    );
    press(&mut run, list(faraday_vault_list::Press::Create));
    let first = faraday_pass_field::Press::Box(faraday_pass_field::Which::First);
    press(
        &mut run,
        form(FlowPress::Own(faraday_vault_list::CreatePress::Pass(
            0, first,
        ))),
    );
    for c in "correct horse".chars() {
        run.input(faraday_port::event::Input::Key(
            faraday_port::event::Key::Char(c),
        ));
    }
    run.rest();
    let cancel = form(FlowPress::Cancel);
    assert!(!run.on_screen(&cancel), "Cancel is in the menu here");
    run.touch(&Press::App(faraday_online::Press::More));
    run.rest();
    run.touch(&cancel);
    run.rest();
    let sure = form(FlowPress::CancelSure);
    assert!(run.draws_where(&|p| *p == sure), "Cancel asks");
    run.touch(&sure);
    run.rest();
    assert!(!run.draws_where(&of_the_form));
}
