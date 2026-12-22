//! What the review's fee bump costs (`docs/COMPARE.md` §4.3): the other transaction of Files is
//! inspected when it comes in, and not again while the spend and Files stand as they are.

use faraday_app_test::{TestView, counted, forget_counts};
use faraday_bip::keys::Network;
use faraday_crypto::work::Work;
use faraday_kernel::StepFlow;
use faraday_kernel::session::FileKind;
use faraday_port::bytes::Bytes;

use crate::{Own, Press, Spend};

/// A fee bump's original as Bitcoin Core made it, and Core's replacement of it.
const ORIGINAL: &str = include_str!("../../../../tools/vectors/psbt/bump-core-original.psbt");
const REPLACEMENT: &str = include_str!("../../../../tools/vectors/psbt/bump-core-replacement.psbt");

fn raw(psbt: &str) -> Bytes {
    let bytes = faraday_bip::base64::decode(psbt.trim()).expect("the fixture is base64");
    Bytes::new(bytes.to_vec())
}

fn inspections() -> usize {
    counted()
        .iter()
        .filter(|w| **w == Work::PsbtInspect)
        .count()
}

/// Invariant: With a replacement under review, its original coming into Files is inspected once, and a press that changes neither the spend nor Files inspects nothing.
/// Regression: The fee bump result made again at each press of the review, an inspection of every other transaction of Files each time.
/// Owner: app
#[test]
fn a_press_that_changes_nothing_inspects_no_other_file() {
    let view = TestView::device_on(Network::Testnet)
        .with_selftest_passed()
        .with_key(faraday_testkit::TestSeed {
            name: "Change",
            words: "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
        })
        .with_inbox_file("original.psbt", FileKind::Psbt);
    let cx = view.ctx();
    let id = cx.view.session.inbox()[0].id;
    let mut s = Spend::new();
    let offer = Own::Offer {
        name: faraday_port::Text::of("replacement.psbt"),
        bytes: raw(REPLACEMENT),
    };
    let _ = s.own(offer, &cx);
    assert!(s.others.made().is_empty(), "the original is not read yet");

    forget_counts();
    let _ = s.own(Own::OtherRead(id, Ok(raw(ORIGINAL))), &cx);
    assert_eq!(s.others.made().len(), 1, "the original is compared");
    assert_eq!(inspections(), 1, "the original, once");

    forget_counts();
    for _ in 0..2 {
        let _ = s.own(Own::from(Press::ToggleTable), &cx);
    }
    assert_eq!(s.others.made().len(), 1);
    assert_eq!(inspections(), 0);
}
