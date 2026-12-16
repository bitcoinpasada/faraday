//! Vaults with no vault file in Faraday Demo: Practice keeps the page, whose strip offers the
//! samples; on Testnet, with none on offer, Make a new vault opens by itself.

use faraday_present::FlowPress;

use super::Run;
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
