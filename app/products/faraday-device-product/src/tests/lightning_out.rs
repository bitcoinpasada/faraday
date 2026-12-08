//! Lightning node key's node key out through the secrets sheet, from a loaded key's node on the
//! Node card, by presses alone.

use faraday_lightning::{LightningPress, NodeSource};
use faraday_present::FlowPress;

use super::with_the_key_loaded;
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
