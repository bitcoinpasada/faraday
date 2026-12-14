//! Core Lightning's words step takes an `hsm_secret` of Files from the pick inside Your choices:
//! each file it may be as Use and its name, and the line that says none is there.

use faraday_app_test::TestView;
use faraday_bip::keys::Network;
use faraday_kernel::session::FileKind;
use faraday_kernel::{Carried, Feature, FileId, FlowMsg, StepFlow, route};
use faraday_present::FlowPress;

use crate::{
    InvoiceFlow, Lightning, LightningFlow, LightningOwn, LightningPress, LightningRefusal,
    NodeSource, Page, Press, State,
};

/// The two sizes the page is drawn at: a wide window, where the pair stands, and the small panel.
const SIZES: [(u16, u16); 2] = [(1600, 1100), (480, 640)];

/// A device on Testnet whose self-test passed.
fn device() -> TestView {
    TestView::device_on(Network::Testnet).with_selftest_passed()
}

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

/// The files whose press the page draws on a window of `size`, and the lines of text it draws.
fn drawn(view: &TestView, state: &State, size: (u16, u16)) -> (Vec<FileId>, Vec<String>) {
    view.showing(|v, s| {
        let model = <Lightning as faraday_present::Present>::present(state, v, s);
        let files = faraday_app_test::hits_of(size, |ui| {
            <Lightning as faraday_present::Page>::draw(&model, ui);
        })
        .into_iter()
        .filter_map(|h| match h.press {
            Press::Lightning(FlowPress::Own(LightningPress::File(id))) => Some(id),
            _ => None,
        })
        .collect();
        let texts = faraday_app_test::texts_of(size, |ui| {
            <Lightning as faraday_present::Page>::draw(&model, ui);
        });
        (files, texts)
    })
}

/// Invariant: Core Lightning's words step offers each file of Files an hsm_secret may be as Use and its name, a press taking it, and leaves out a file of another kind, on a wide window and on the small panel; with a stick in the way the row stays and the gate answers its press with why.
/// Regression: An hsm_secret in Files has no row anywhere, so only typed words reach Core Lightning, or a PSBT is offered as one.
/// Owner: app
#[test]
fn core_lightnings_words_step_picks_an_hsm_secret_of_files() {
    let use_it = faraday_strings::EN
        .lightning_use_file
        .replace("{}", "hsm_secret");
    let view = device()
        .with_inbox_file("hsm_secret", FileKind::Other)
        .with_inbox_file("pay.psbt", FileKind::Psbt);
    let state = at_words(&view);
    for size in SIZES {
        let (files, texts) = drawn(&view, &state, size);
        assert_eq!(files, vec![FileId::minted(100)], "{size:?}");
        assert!(texts.iter().any(|t| *t == use_it), "{size:?}: {texts:?}");
    }
    let stuck = view.with_stick_attached();
    for size in SIZES {
        let (files, texts) = drawn(&stuck, &state, size);
        assert_eq!(
            files,
            vec![FileId::minted(100)],
            "{size:?}: the gate answers it"
        );
        assert!(texts.iter().any(|t| *t == use_it), "{size:?}: {texts:?}");
    }
    assert!(matches!(
        StepFlow::refuses(
            state.lightning.inner(),
            &LightningOwn::File(FileId::minted(100)),
            &stuck.ctx().view
        ),
        Some(LightningRefusal::Stick)
    ));
}

/// Invariant: With no file in Files, Core Lightning's words step says No hsm_secret in Files, on a wide window and on the small panel.
/// Regression: The step draws nothing about Files, and the person cannot tell an hsm_secret would have been offered.
/// Owner: app
#[test]
fn with_no_file_the_words_step_says_no_hsm_secret_is_in_files() {
    let none = faraday_strings::EN.lightning_no_hsm_file;
    let view = device();
    let state = at_words(&view);
    for size in SIZES {
        let (files, texts) = drawn(&view, &state, size);
        assert!(files.is_empty(), "{size:?}");
        assert!(texts.iter().any(|t| t == none), "{size:?}: {texts:?}");
    }
}
