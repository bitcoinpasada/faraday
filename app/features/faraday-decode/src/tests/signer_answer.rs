//! Check a signer's file answer in Your choices: a file changed or gone from Files is said at the
//! end of the answer, however long the file's name.

use faraday_app_test::TestView;
use faraday_kernel::{Feature, FlowMsg, session};
use faraday_strings::fill;

use crate::{Decode, Msg, SignerOwn, Slot, State};

const SENT: &str = include_str!("../../../../../tools/vectors/psbt/signer-core-sent.psbt");
const NAME: &str = "a-transaction-signed-by-the-coordinator-with-a-long-name.psbt";

/// Invariant: An answer of Check a signer's Your choices whose file changed or left Files is drawn whole.
/// Regression: The file's name, then that it changed or left Files, was cut at the row's end, so the warning was not drawn (main a7fef6f08).
/// Owner: app
#[test]
fn a_file_answer_says_it_left_files_however_long_the_name() {
    let held = TestView::device()
        .with_selftest_passed()
        .with_inbox_file(NAME, session::FileKind::Psbt);
    let cx = held.ctx();
    let id = cx.view.session.inbox()[0].id;
    let mut state = Decode::start(&mut faraday_kernel::Carried::empty(), &cx).0;
    let signer = |state: &mut State, own: SignerOwn, view: &TestView| {
        let _ = Decode::update(state, Msg::Signer(FlowMsg::Own(own)), &view.ctx());
    };
    signer(&mut state, SignerOwn::Open, &held);
    let bytes = SENT.trim().as_bytes().to_vec();
    signer(
        &mut state,
        SignerOwn::Read(id, Ok(faraday_crypto::Secret::new(bytes))),
        &held,
    );
    signer(&mut state, SignerOwn::Pick(Slot::Sent, id), &held);
    // Opened again once the file is gone.
    let gone = TestView::device().with_selftest_passed();
    signer(&mut state, SignerOwn::Open, &gone);
    let said = fill(faraday_strings::EN.signer_file_differs, &[NAME]);
    let joined = |texts: &str| texts.split_whitespace().collect::<String>();
    // A window wide enough for Your choices to stand beside the card.
    let texts = gone.showing(|v, s| {
        let model = Decode::present_signer(&state, v, s);
        faraday_app_test::texts_of((1300, 700), |ui| {
            <crate::SignerFlow as faraday_present::Page>::draw(&model, ui);
        })
    });
    assert!(
        joined(&texts.join(" ")).contains(&joined(&said)),
        "{texts:?}"
    );
}
