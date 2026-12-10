//! Lightning node key's node key out through the secrets sheet, from a loaded key's node on the
//! Node card, by presses alone.

use faraday_lightning::{LightningPress, NodeSource};
use faraday_present::FlowPress;

use super::{Run, vaults_list_page, with_the_key_loaded};
use crate::{AppPress, Press};

pub(super) fn lightning(is: impl Fn(&LightningPress) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Tools(
                faraday_tools_area::Press::Lightning(faraday_lightning::Press::Lightning(
                    FlowPress::Own(l)
                ))
            ))) if is(l)
        )
    }
}

/// Invariant: A loaded key's node on Lightning node key's Node card offers Out, and Out hands the node key to the secrets sheet, which asks before anything is written.
/// Regression: Out was dropped by the device instead of reaching the secrets sheet, so the node key could not leave as a file.
/// Owner: app
#[test]
fn a_keys_node_out_opens_the_secrets_sheet() {
    let mut run = with_the_key_loaded();
    run.open_tool(faraday_kernel::Tool::LightningNode);
    run.touch_where(lightning(|l| {
        matches!(l, LightningPress::Pick(NodeSource::Key(_)))
    }));
    run.rest();
    let before = run.sheets();
    run.touch_where(lightning(|l| matches!(l, LightningPress::Out)));
    run.rest();
    assert_eq!(
        run.sheets(),
        before + 1,
        "Out did not open the secrets sheet"
    );
}

/// The Node card of the loaded key's node.
fn on_the_node_card(mut run: Run) -> Run {
    run.open_tool(faraday_kernel::Tool::LightningNode);
    run.touch_where(lightning(|l| {
        matches!(l, LightningPress::Pick(NodeSource::Key(_)))
    }));
    run.rest();
    run
}

/// Invariant: With no vault open the Node card draws the way to one in Save's place and no Save into, Out stays beside it, and a press on the way opens the vaults page.
/// Regression: The card drew a dimmed Save into with no way to a vault, so the node key could not be saved from the page.
/// Owner: app
#[test]
fn with_no_vault_open_the_node_card_leads_to_the_vaults() {
    let mut run = on_the_node_card(with_the_key_loaded());
    let is = |which: fn(&LightningPress) -> bool| lightning(move |l| which(l));
    assert!(
        run.draws_where(is(|l| matches!(l, LightningPress::Vault))),
        "the way to a vault is drawn"
    );
    assert!(
        !run.draws_where(is(|l| matches!(l, LightningPress::Save))),
        "no Save into with no vault open"
    );
    assert!(
        run.draws_where(is(|l| matches!(l, LightningPress::Out))),
        "Out stays"
    );
    run.touch_where(is(|l| matches!(l, LightningPress::Vault)));
    run.rest();
    assert_eq!(run.page(), vaults_list_page());
}
