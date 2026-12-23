//! The online app: a published sample is refused on Mainnet, the frame carries the line of a job
//! no flow starts, and the Demo's Sweep sheet ends as its page is left.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{Carried, Feature, PracticeSamples, route};

use crate::{Msg, Online, OnlineApp, Page, Press};

/// What Practice takes is the session's to check; the app is given the set and nothing in it.
static TAKEN: PracticeSamples = PracticeSamples {
    handouts: &[],
    public: &[],
    nodes: &[],
    signer: None,
    texts: &[],
};

fn started(view: &TestView) -> OnlineApp {
    <Online as Feature>::start(&mut Carried::empty(), &view.ctx()).0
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
    let lined = |view: TestView| {
        let app = started(&view);
        view.showing(|v, show| {
            crate::frame_model(
                &app,
                None,
                (None, None),
                false,
                (0, None, false, false),
                v,
                show,
                |p| p,
                |_| Press::Back,
            )
            .busy
            .is_some()
        })
    };
    let loading = TestView::demo().with_running(JobKind("strip.load"));
    assert!(lined(loading));
    let signing = TestView::demo().with_running(JobKind("session.sign"));
    assert!(!lined(signing));
    assert!(!lined(TestView::demo()));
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

/// Invariant: In Faraday Demo, Back over the Sweep sheet a carded key opened closes it and erases the key, the page staying; leaving the page under it for another takes the sheet off the screen and keeps the key, the page shown again puts the sheet up again, and a lock erases it.
/// Regression: Back left the page under the sheet and the sheet stayed up with the key; the sheet stayed up over the next page; or the page left erased the key read (A13).
/// Owner: app
#[test]
fn the_demos_carded_sweep_sheet_ends_with_back_and_is_kept_with_its_page() {
    let view = TestView::demo().with_selftest_passed();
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
    assert!(!state.device().sweep_open(), "off the screen");
    assert!(faraday_kernel::AtLock::holds(state.device()).typed, "kept");
    send_at(&mut state, Press::Open(home).into(), &cx);
    assert!(state.device().sweep_open(), "up again on its page");
    send_at(&mut state, Press::Open(wallets).into(), &cx);
    faraday_kernel::AtLock::at_lock(&mut state);
    assert!(sweep_gone(&state));
}

/// Invariant: A press chosen from the strip's More, which lists the aids of the page on show, closes More after it; a press of the strip's own leaves the menu to the strip.
/// Regression: More stayed open over the page once an aid was chosen, so what the aid did stood under the list.
/// Owner: app
#[test]
fn a_press_chosen_from_the_strips_more_closes_it() {
    let view = TestView::demo().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let more = faraday_strip::Menu::More;
    let open: Msg = Press::Strip(faraday_strip::Press::Menu(more)).into();
    send_at(&mut state, open, &cx);
    assert!(state.strip().menu() == Some(more), "the strip's own press");
    let aid = faraday_device::Press::Home(faraday_home::Press::Tips);
    send_at(&mut state, Press::Device(aid).into(), &cx);
    assert!(state.strip().menu().is_none(), "More closed after the aid");
}
