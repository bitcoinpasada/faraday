//! The online app: a page is opened by its destination, the strip's first loaded wallet is
//! shown on the Wallets page, and a published sample is refused on Mainnet.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{Carried, Feature, PracticeSamples, route};

use crate::{Msg, Online, OnlineApp, Page, Press};

/// What Practice takes is the session's to check; the app is given the set and nothing in it.
static TAKEN: PracticeSamples = PracticeSamples {
    handouts: &[],
    public: &[],
    nodes: &[],
    signer: None,
};

fn started(view: &TestView) -> OnlineApp {
    <Online as Feature>::start(&mut Carried::empty(), &view.ctx()).0
}

/// Sends `msg` through the app and everything it sends itself, as the runtime does.
fn send(state: &mut OnlineApp, msg: Msg, view: &TestView) {
    let mut waiting = vec![msg];
    while let Some(msg) = waiting.pop() {
        let fx = route::<Online>(state, msg, &view.ctx());
        waiting.extend(seen(fx).thens);
    }
}

/// Invariant: A destination's press opens its page and Back returns to the page before.
/// Regression: The online app ignores the destination presses, or Back leaves the page shown.
/// Owner: app
#[test]
fn a_destination_opens_its_page_and_back_returns() {
    let view = TestView::demo();
    let mut state = started(&view);
    let wallets = Page::Device(faraday_device::Page::WALLETS);
    send(&mut state, Press::Open(wallets).into(), &view);
    assert_eq!(state.frame().nav().shown(), wallets);
    send(&mut state, Press::Back.into(), &view);
    assert_eq!(
        state.frame().nav().shown(),
        Page::Device(faraday_device::Page::Home)
    );
}

/// Invariant: The first wallet a load of the strip added is shown: the Wallets page opens.
/// Regression: The strip's `Out::Show` is dropped and the page stays on Home after Load ticked.
/// Owner: app
#[test]
fn the_strips_first_wallet_is_shown_on_the_wallets_page() {
    let kit = faraday_testkit::kits()
        .into_iter()
        .find(|k| k.id == "spending")
        .unwrap();
    let view = TestView::demo()
        .with_samples(&TAKEN)
        .with_loaded_wallet(kit);
    let id = view.ctx().view.session.wallets()[0].id;
    let mut state = started(&view);
    send(&mut state, Msg::ShowWallet(id), &view);
    assert_eq!(
        state.frame().nav().shown(),
        Page::Device(faraday_device::Page::Wallets(
            faraday_wallets_area::Page::Wallets
        ))
    );
}

/// Invariant: On Mainnet, where a public sample is never kept, the strip's Samples menu and Load ticked are refused through the online app.
/// Regression: The online app does not ask the strip, so a Mainnet session is offered a published sample.
/// Owner: app
#[test]
fn a_sample_is_refused_on_mainnet() {
    let view = TestView::device_on(faraday_bip::keys::Network::Mainnet)
        .with_samples(&TAKEN)
        .with_selftest_passed();
    let state = started(&view);
    let refused = |press: faraday_strip::Press| {
        Online::refuses(&state, &Msg::Strip(press.into()), &view.ctx().view)
    };
    assert!(matches!(
        refused(faraday_strip::Press::Load),
        Some(crate::Refusal::Strip(faraday_strip::Refusal::NotPractice))
    ));
    assert!(refused(faraday_strip::Press::Menu(faraday_strip::Menu::Samples)).is_some());
}

/// Invariant: While a job no step flow starts runs (the samples loading after the sheet closed), Faraday Demo's frame carries its line along the window's foot; a step flow's own job gives the frame no line, since the flow's fill draws it, and no job gives none.
/// Regression: The frame's busy line stays empty, so the samples load with nothing on screen once their sheet closes; or the frame doubles the line a flow already draws.
/// Owner: app
#[test]
fn the_frame_carries_the_line_of_a_job_no_flow_starts() {
    use faraday_kernel::JobKind;
    let line = |view: TestView| {
        let app = started(&view);
        view.showing(|v, show| {
            crate::frame_model(&app, None, false, v, show, |p| p)
                .busy
                .map(|b| b.line().as_str().to_string())
        })
    };
    let loading = TestView::demo().with_running(JobKind("strip.load"));
    assert_eq!(
        line(loading).as_deref(),
        Some(faraday_strings::EN.working_samples)
    );
    let signing = TestView::demo().with_running(JobKind("session.sign"));
    assert_eq!(line(signing), None);
    assert_eq!(line(TestView::demo()), None);
}

/// A private key of the network Faraday Demo is on (testnet).
const WIF: &str = "cMahea7zqjxrtgAbB7LSGbcQUr1uX1ojuat9jZodMN87JcbXMTcA";

/// Sends `msg` and everything it sends itself in `cx`, as the runtime does.
fn send_at(state: &mut OnlineApp, msg: Msg, cx: &faraday_kernel::Ctx<'_>) {
    let mut waiting = vec![msg];
    while let Some(msg) = waiting.pop() {
        waiting.extend(seen(route::<Online>(state, msg, cx)).thens);
    }
}

/// The Sweep sheet up over Home on a private key, as a carded key's Sweep way opens it.
fn swept_over_home(cx: &faraday_kernel::Ctx<'_>) -> OnlineApp {
    let mut state = <Online as Feature>::start(&mut Carried::empty(), cx).0;
    let home = Page::Device(faraday_device::Page::Home);
    send_at(&mut state, Press::Open(home).into(), cx);
    let code = faraday_port::bytes::Bytes::new(WIF.as_bytes().to_vec());
    let sweep = faraday_device::Msg::Wallets(faraday_wallets_area::Msg::sweep_card(code));
    send_at(&mut state, Msg::Device(sweep), cx);
    assert!(state.device().sweep_open(), "the Sweep sheet is up");
    assert!(faraday_kernel::AtLock::holds(state.device()).typed);
    state
}

fn sweep_gone(state: &OnlineApp) -> bool {
    !state.device().sweep_open() && !faraday_kernel::AtLock::holds(state.device()).typed
}

/// Invariant: In Faraday Demo, Back over the Sweep sheet a carded key opened closes it and erases the key, the page staying; leaving the page under it for another erases it too.
/// Regression: Back left the page under the sheet and the sheet stayed up with the key; a page left told only its own area, so the wallets area kept the key.
/// Owner: app
#[test]
fn the_demos_carded_sweep_sheet_ends_with_back_or_the_page() {
    let view = TestView::demo();
    let mut cx = view.ctx();
    // Practice refuses a private key on the Sweep sheet; the Demo's Testnet mode takes one.
    cx.view.mode.practice = false;
    let home = Page::Device(faraday_device::Page::Home);
    let mut state = swept_over_home(&cx);
    send_at(&mut state, Press::Back.into(), &cx);
    assert!(sweep_gone(&state));
    assert_eq!(state.frame().nav().shown(), home, "the page stays");
    let mut state = swept_over_home(&cx);
    let wallets = Page::Device(faraday_device::Page::WALLETS);
    send_at(&mut state, Press::Open(wallets).into(), &cx);
    assert_eq!(state.frame().nav().shown(), wallets);
    assert!(sweep_gone(&state));
}

/// Invariant: A choice from the strip's More that is not the strip's own (an aid of the sheet on show) does what it says and closes More; the strip's own choice from it (Samples) opens what it says.
/// Regression: More stays open over the page after its aid was pressed, or a choice of Samples from More is closed again at once.
/// Owner: app
#[test]
fn a_choice_from_more_closes_its_menu() {
    let view = TestView::demo().with_samples(&TAKEN).with_selftest_passed();
    let mut state = started(&view);
    let more = || Press::Strip(faraday_strip::Press::Menu(faraday_strip::Menu::More));
    send(&mut state, more().into(), &view);
    assert_eq!(state.strip().menu(), Some(faraday_strip::Menu::More));
    let wallets = Page::Device(faraday_device::Page::WALLETS);
    send(&mut state, Press::Open(wallets).into(), &view);
    assert_eq!(state.frame().nav().shown(), wallets);
    assert_eq!(state.strip().menu(), None);
    send(&mut state, more().into(), &view);
    let samples = faraday_strip::Press::Menu(faraday_strip::Menu::Samples);
    send(&mut state, Press::Strip(samples).into(), &view);
    assert_eq!(state.strip().menu(), Some(faraday_strip::Menu::Samples));
}
