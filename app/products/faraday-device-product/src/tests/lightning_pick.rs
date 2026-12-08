//! Lightning node key's source step is a pick: the loaded keys' nodes are the pane's pick rows
//! where the pair stands and stand in the step's card on the small panel; a key with no BIP-39
//! words stays listed and takes no press. Driven by drawn presses alone.

use faraday_lightning::{LightningPress, NodeSource};
use faraday_present::FlowPress;

use super::vaults_marks::xprv_typed_on;
use super::{Run, open_keys_page, with_typed_at};
use crate::{AppPress, Press};

fn flow_press(p: &Press) -> Option<&FlowPress<faraday_lightning::LightningStep, LightningPress>> {
    match p {
        Press::App(AppPress::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Lightning(faraday_lightning::Press::Lightning(f)),
        ))) => Some(f),
        _ => None,
    }
}

fn node(p: &Press) -> Option<NodeSource> {
    match flow_press(p) {
        Some(FlowPress::Own(LightningPress::Pick(n))) => Some(*n),
        _ => None,
    }
}

/// The key nodes Lightning's source step draws a press for.
fn key_rows(run: &Run) -> Vec<NodeSource> {
    run.runtime
        .hits()
        .iter()
        .filter_map(|h| node(&h.press))
        .filter(|n| matches!(n, NodeSource::Key(_) | NodeSource::KeyCln(_)))
        .collect()
}

fn hit_of(run: &Run, is: impl Fn(&Press) -> bool) -> Option<(i32, i32)> {
    run.runtime
        .hits()
        .iter()
        .find(|h| is(&h.press))
        .map(|h| (h.rect.x, h.rect.y))
}

/// Invariant: With a key of words and a key with no BIP-39 words loaded, Lightning's source step draws the words key's two nodes as pick rows and none for the other key beside the card where the pair stands, and on the small panel draws a words key's two rows above the card's own node types; pressing the ldk-node row moves on to the node, and Back comes back to the pick.
/// Regression: The pick drawn in neither place, a key without words offered a node that fails after the press, the pick drawn after the card's controls, or Back that does not land on the pick.
/// Owner: app
#[test]
fn lightnings_source_step_is_a_pick_of_the_loaded_keys() {
    for (w, h, dpi) in [(1600, 1100, 160), (480, 640, 286)] {
        let mut run = with_typed_at((w, h, dpi), super::ORDINARY);
        // Add a key's xprv form is reached on the wide window; the small panel's run holds the
        // words key alone.
        if w > 1000 {
            xprv_typed_on(&mut run);
        }
        open_keys_page(&mut run, faraday_kernel::Tool::LightningNode);
        let rows = key_rows(&run);
        assert_eq!(rows.len(), 2, "{w}x{h}: {rows:?}");
        assert!(rows.iter().any(|n| matches!(n, NodeSource::Key(_))));
        assert!(rows.iter().any(|n| matches!(n, NodeSource::KeyCln(_))));
        let row = hit_of(&run, |p| matches!(node(p), Some(NodeSource::Key(_))));
        let lnd = hit_of(&run, |p| node(p) == Some(NodeSource::Aezeed));
        let (row, lnd) = (row.expect("the row"), lnd.expect("the LND type"));
        if w > 1000 {
            assert!(
                row.0 < lnd.0,
                "the pick stands in the pane at the card's left"
            );
        } else {
            assert!(
                row.1 < lnd.1,
                "the pick stands before the card's own blocks"
            );
        }
        run.touch_where(|p| matches!(node(p), Some(NodeSource::Key(_))));
        run.rest();
        assert!(key_rows(&run).is_empty(), "{w}x{h}: the step moved on");
        // The bar's Back: the flow's own, or the app's where the bar carries it.
        run.touch_where(|p| {
            matches!(flow_press(p), Some(FlowPress::Back)) || *p == Press::App(AppPress::Back)
        });
        run.rest();
        assert_eq!(key_rows(&run).len(), 2, "{w}x{h}: Back lands on the pick");
    }
}
