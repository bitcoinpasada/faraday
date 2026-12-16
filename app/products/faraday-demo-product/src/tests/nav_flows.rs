//! The navigation around a flow in Faraday Demo, whose frame is the online composite's: a key
//! being made leads nowhere and says why, a flow opened from Tools keeps Tools lit, and a press
//! on Wallets goes to the flow in progress there and cycles flow, menu, flow.

use faraday_create::NewKind;
use faraday_key_making::{Press as M, Way};
use faraday_keygen::Press as P;
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::Run;
use crate::Press;

type KeysPress = faraday_keys_area::Press;

fn open(page: faraday_device::Page) -> Press {
    Press::App(faraday_online::Press::Open(faraday_online::Page::Device(
        page,
    )))
}

fn device(press: faraday_device::Press) -> Press {
    Press::App(faraday_online::Press::Device(press))
}

fn on_card(press: FlowPress<faraday_keygen::Step, P>) -> Press {
    device(faraday_device::Press::Keys(KeysPress::KeyGen(press)))
}

fn create(press: FlowPress<faraday_create::Step, faraday_create::Press>) -> Press {
    device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Create(press),
    ))
}

#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads what the frame drew"
)]
fn watch_ink(run: &mut Run) {
    run.runtime.record_ink(true);
    for _ in 0..5 {
        run.fixtures.advance(100);
        run.settle();
    }
}

fn texts(run: &Run) -> Vec<String> {
    faraday_app_test::ink_in(run.runtime.seen().ink, (0, 0, 4000, 4000)).0
}

fn rest(run: &mut Run) {
    for _ in 0..5 {
        run.fixtures.advance(100);
        run.settle();
    }
}

/// Invariant: In Faraday Demo a key being made leads nowhere and says why: a press on a destination changes nothing, and the foot says to wait.
/// Regression: The Demo's frame took every destination's press over a key being made.
/// Owner: app
#[test]
fn the_demos_key_being_made_leads_nowhere_and_says_why() {
    let mut run = Run::start_at(1280, 800, 96);
    watch_ink(&mut run);
    run.touch(&open(faraday_device::Page::TOOLS));
    run.touch_where(&|p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
                faraday_tools_area::Press::Catalog(faraday_kernel::Tool::NewKey)
            )))
        )
    });
    rest(&mut run);
    run.touch_where(&|p| *p == on_card(FlowPress::Own(P::Start(0))));
    rest(&mut run);
    run.touch_where(&|p| *p == on_card(FlowPress::Own(P::Making(M::Words(12)))));
    let way = Way::Device.index();
    run.touch_where(&|p| *p == on_card(FlowPress::Own(P::Making(M::Way(way)))));
    rest(&mut run);
    run.touch_where(&|p| *p == on_card(FlowPress::Own(P::Making(M::Draw))));
    rest(&mut run);
    let here = run.page();
    assert!(!texts(&run).iter().any(|t| t == EN.flow_refused_running));
    run.touch(&open(faraday_device::Page::Home));
    rest(&mut run);
    assert_eq!(run.page(), here, "the press led away");
    assert!(
        texts(&run).iter().any(|t| t == EN.flow_refused_running),
        "the press said nothing"
    );
}

/// Invariant: In Faraday Demo a press on Wallets goes to the flow in progress there, opens the tab's menu from the flow, and returns to the flow once more.
/// Regression: The Demo's tab always opened its menu.
/// Owner: app
#[test]
fn the_demos_tab_press_cycles_flow_menu_flow() {
    let mut run = Run::start();
    let in_flow = |run: &Run| run.on_screen(&create(FlowPress::Back));
    run.touch(&Press::App(faraday_online::Press::StartMenu));
    rest(&mut run);
    run.touch(&device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    )));
    rest(&mut run);
    run.touch_where(&|p| {
        *p == create(FlowPress::Own(faraday_create::Press::Vault(
            faraday_present::vault_first::VaultPress::No,
        )))
    });
    rest(&mut run);
    run.touch_where(&|p| {
        *p == create(FlowPress::Own(faraday_create::Press::Kind(
            NewKind::NativeSegwit.index(),
        )))
    });
    rest(&mut run);
    assert!(in_flow(&run), "Make a new wallet is open");
    run.touch(&open(faraday_device::Page::Home));
    rest(&mut run);
    assert!(!in_flow(&run));
    run.touch(&open(faraday_device::Page::WALLETS));
    rest(&mut run);
    assert!(in_flow(&run), "the tab goes to its flow");
    run.touch(&open(faraday_device::Page::WALLETS));
    rest(&mut run);
    assert!(!in_flow(&run), "pressed on the flow it opens the menu");
    run.touch(&open(faraday_device::Page::WALLETS));
    rest(&mut run);
    assert!(in_flow(&run), "pressed once more it returns");
}
