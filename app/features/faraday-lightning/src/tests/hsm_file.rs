//! Core Lightning's words step takes an `hsm_secret` of Files from the pick inside Your choices:
//! each file it may be, and no other.

use faraday_app_test::TestView;
use faraday_bip::keys::Network;
use faraday_kernel::session::FileKind;
use faraday_kernel::{Carried, Feature, FileId, FlowMsg, StepFlow, route};
use faraday_present::FlowPress;

use crate::{
    InvoiceFlow, Lightning, LightningFlow, LightningOwn, LightningPress, LightningRefusal,
    NodeSource, Page, Press, State,
};

/// The page on Core Lightning's words step.
fn at_words(view: &TestView) -> State {
    let cx = view.ctx();
    let mut state = State {
        page: Page::Lightning,
        lightning: <LightningFlow as Feature>::start(&mut Carried::empty(), &cx).0,
        invoice: <InvoiceFlow as Feature>::start(&mut Carried::empty(), &cx).0,
    };
    let _ = route::<LightningFlow>(
        &mut state.lightning,
        FlowMsg::Own(LightningOwn::Pick(NodeSource::CoreLightning)),
        &cx,
    );
    state
}

/// The files whose press the page draws.
fn drawn(view: &TestView, state: &State) -> Vec<FileId> {
    view.showing(|v, s| {
        let model = <Lightning as faraday_present::Present>::present(state, v, s);
        faraday_app_test::hits_of((1600, 1100), |ui| {
            <Lightning as faraday_present::Page>::draw(&model, ui);
        })
        .into_iter()
        .filter_map(|h| match h.press {
            Press::Lightning(FlowPress::Own(LightningPress::File(id))) => Some(id),
            _ => None,
        })
        .collect()
    })
}

/// Invariant: Core Lightning's words step offers each file of Files an hsm_secret may be, its bytes, a text or words, and leaves out a file of another kind; with a stick in the way the row stays and its press is refused.
/// Regression: An hsm_secret in Files has no row anywhere, so only typed words reach Core Lightning, a PSBT is offered as one, or a node key is read from a file with a stick attached.
/// Owner: app
#[test]
fn core_lightnings_words_step_picks_an_hsm_secret_of_files() {
    let view = TestView::device_on(Network::Testnet)
        .with_selftest_passed()
        .with_inbox_file("hsm_secret", FileKind::Other)
        .with_inbox_file("pay.psbt", FileKind::Psbt)
        .with_inbox_file("hsm_secret.txt", FileKind::Text)
        .with_inbox_file("hsm_words", FileKind::Words);
    let offered = [100, 102, 103].map(FileId::minted);
    let state = at_words(&view);
    assert_eq!(drawn(&view, &state), offered);
    let stuck = view.with_stick_attached();
    assert_eq!(drawn(&stuck, &state), offered, "the gate answers its press");
    assert_eq!(
        StepFlow::refuses(
            state.lightning.inner(),
            &LightningOwn::File(FileId::minted(100)),
            &stuck.ctx().view
        ),
        Some(LightningRefusal::Stick)
    );
}
