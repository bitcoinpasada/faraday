//! Lightning node key's source step as a pick: the loaded keys' two nodes each, drawn by the
//! pane's pick rows, and the rows the pick refuses.

use faraday_app_test::TestView;
use faraday_kernel::{Carried, Feature};
use faraday_present::FlowPress;
use faraday_testkit::{TestSeed, test_seeds};

use crate::{Lightning, LightningPress, NodeSource, Press};

/// The node presses the source step draws on a window of `size`.
fn drawn_nodes(view: &TestView, size: (u16, u16)) -> Vec<NodeSource> {
    let (state, _) = <Lightning as Feature>::start(&mut Carried::empty(), &view.ctx());
    view.showing(|v, s| {
        let model = <Lightning as faraday_present::Present>::present(&state, v, s);
        faraday_app_test::hits_of(size, |ui| {
            <Lightning as faraday_present::Page>::draw(&model, ui);
        })
        .into_iter()
        .filter_map(|h| match h.press {
            Press::Lightning(FlowPress::Own(LightningPress::Pick(n))) => Some(n),
            _ => None,
        })
        .collect()
    })
}

/// Invariant: Each loaded key offers its ldk-node and its Core Lightning node as rows of the source step's pick, on a wide window and on the small panel alike; a key whose words are not English stays listed but its Core Lightning row takes no press, while its ldk-node row does.
/// Regression: A loaded key's nodes are missing from the pick where no pane stands, or Core Lightning's node of non-English words is offered and fails only after the press.
/// Owner: app
#[test]
fn the_source_step_picks_a_keys_nodes_and_refuses_core_lightning_for_other_words() {
    let view = TestView::device()
        .with_key(test_seeds()[0])
        .with_key(TestSeed {
            name: "Spanish",
            words: super::SPANISH,
        });
    let cx = view.ctx();
    let keys = cx.view.session.keys();
    let fp = |i| keys.info(i).map(|k| k.fingerprint.0).unwrap_or_default();
    let (english, spanish) = (fp(0), fp(1));
    for size in [(1600, 1100), (480, 640)] {
        let nodes = drawn_nodes(&view, size);
        assert!(nodes.contains(&NodeSource::Key(english)), "{size:?}");
        assert!(nodes.contains(&NodeSource::KeyCln(english)), "{size:?}");
        assert!(nodes.contains(&NodeSource::Key(spanish)), "{size:?}");
        assert!(!nodes.contains(&NodeSource::KeyCln(spanish)), "{size:?}");
    }
}
