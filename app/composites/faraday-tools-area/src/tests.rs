//! What the Tools page draws and what a press on a tile does.

use faraday_app_test::{TestView, hits_of, seen, with_show};
use faraday_kernel::session::FileKind;
use faraday_kernel::{AtLock, Carried, Ctx, Feature, FlowMsg, Tool};
use faraday_testkit::{kits, test_seeds};

use crate::{Body, Msg, Out, Page, Press, Refusal, State, Tools, body};

fn started(cx: &Ctx<'_>) -> State {
    Tools::start(&mut Carried::empty(), cx).0
}

/// Every press the Tools page draws.
fn drawn(state: &State, cx: &Ctx<'_>) -> Vec<Press> {
    with_show(|show| {
        let model = body(state, Page::Catalog, &cx.view, show);
        let Body::Catalog(_) = &model else {
            unreachable!("the catalog page is the catalog's body")
        };
        hits_of((1000, 30000), |ui| {
            <Body<'_> as faraday_present::Drawn<Press>>::draw(&model, ui);
        })
        .into_iter()
        .map(|hit| hit.press)
        .collect()
    })
}

fn goes(outs: &[Out], tool: Tool) -> bool {
    matches!(outs, [Out::Go(t)] if *t == tool)
}

fn opens(outs: &[Out], page: Page) -> bool {
    matches!(outs, [Out::Open(p)] if *p == page)
}

/// Presses a tile the page draws: why the press is refused, or what it sends up.
fn press(state: &mut State, cx: &Ctx<'_>, tool: Tool) -> (Option<Refusal>, Vec<Out>) {
    let press = Press::Catalog(tool);
    assert!(
        drawn(state, cx).contains(&press),
        "the page draws no such tile"
    );
    let msg = Msg::from(press);
    if let Some(refusal) = Tools::refuses(state, &msg, &cx.view) {
        return (Some(refusal), Vec::new());
    }
    (None, seen(Tools::update(state, msg, cx)).outs)
}

/// Invariant: A message to a child of the Tools area that is not built is answered with nothing, so a press or a stray message never reaches a stub's `todo!()`.
/// Regression: the composite routed every message to its child, and a message to the OTS check panicked in its stub update.
/// Owner: app
#[test]
fn a_message_to_a_child_that_is_not_built_does_nothing() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    let fx = Tools::update(&mut state, Msg::OtsCheck(FlowMsg::Forward), &cx);
    assert!(seen(fx).order.is_empty());
    assert!(Tools::refuses(&state, &Msg::OtsCheck(FlowMsg::Forward), &cx.view).is_none());
}

/// Invariant: Back up a wallet, drawn with no wallet loaded, is refused when pressed; with a wallet loaded it opens.
/// Regression: the tile opened Back up with nothing to back up.
/// Owner: app
#[test]
fn back_up_a_wallet_is_refused_with_no_wallet() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    assert!(matches!(
        press(&mut state, &cx, Tool::BackUpWallet),
        (Some(Refusal::NoWallet), _)
    ));
    let view = TestView::device()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[1].clone());
    let cx = view.ctx();
    assert!(goes(
        &press(&mut state, &cx, Tool::BackUpWallet).1,
        Tool::BackUpWallet
    ));
}

/// Invariant: Sweep a key, drawn in Practice, is refused when pressed; outside Practice it opens.
/// Regression: the tile opened a sweep in a mode that makes no secrets.
/// Owner: app
#[test]
fn sweep_is_refused_in_practice() {
    let view = TestView::demo();
    let cx = view.ctx();
    let mut state = started(&cx);
    assert!(matches!(
        press(&mut state, &cx, Tool::Sweep),
        (Some(Refusal::Practice), _)
    ));
    let view = TestView::device();
    let cx = view.ctx();
    assert!(goes(&press(&mut state, &cx, Tool::Sweep).1, Tool::Sweep));
}

/// Invariant: Sign a message, drawn with no single-key wallet whose key is here, is refused when pressed; once one is loaded it opens, and while its key waits for its backup it is refused again.
/// Regression: the tile opened Sign a message with no wallet to sign for, or only wallets whose key waits for its backup.
/// Owner: app
#[test]
fn sign_a_message_needs_a_single_key_wallet_whose_key_is_here() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    assert!(matches!(
        press(&mut state, &cx, Tool::SignMessage),
        (Some(Refusal::NoSingleKey), _)
    ));
    let loaded = || {
        TestView::device()
            .with_key(test_seeds()[0])
            .with_loaded_wallet(kits()[1].clone())
    };
    let view = loaded();
    let cx = view.ctx();
    assert!(goes(
        &press(&mut state, &cx, Tool::SignMessage).1,
        Tool::SignMessage
    ));
    let view = loaded().with_held_key();
    let cx = view.ctx();
    assert!(matches!(
        press(&mut state, &cx, Tool::SignMessage),
        (Some(Refusal::WaitsBackup), _)
    ));
}

/// Invariant: Check a signed message, drawn with no message file in Files and no sample, is refused when pressed; with a message file waiting it opens.
/// Regression: the tile opened Check a signed message with nothing to check.
/// Owner: app
#[test]
fn check_a_signed_message_needs_a_message_to_check() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    assert!(matches!(
        press(&mut state, &cx, Tool::CheckMessage),
        (Some(Refusal::CopySigned), _)
    ));
    let view = TestView::device().with_inbox_file("hello.txt", FileKind::Message);
    let cx = view.ctx();
    assert!(goes(
        &press(&mut state, &cx, Tool::CheckMessage).1,
        Tool::CheckMessage
    ));
}

/// Invariant: A vault tile with no vault open is drawn and still opens when pressed, so it can lead into making or unlocking one.
/// Regression: the tile was refused for want of a vault, so no vault could be made from it.
/// Owner: app
#[test]
fn a_vault_tile_with_no_vault_still_opens() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    assert!(goes(&press(&mut state, &cx, Tool::Codes).1, Tool::Codes));
    assert!(goes(
        &press(&mut state, &cx, Tool::KeepassExport).1,
        Tool::KeepassExport
    ));
}

/// Invariant: A tile of the composite's own children opens that child's page, and every other tile sends its tool up.
/// Regression: the Invoice tile sent a tool up that no composite holds, so it opened nothing.
/// Owner: app
#[test]
fn a_tile_opens_its_childs_page_or_sends_its_tool_up() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    assert!(opens(
        &press(&mut state, &cx, Tool::Invoice).1,
        Page::Invoice
    ));
    assert!(opens(&press(&mut state, &cx, Tool::Hashes).1, Page::Tools));
    assert!(goes(&press(&mut state, &cx, Tool::Scan).1, Tool::Scan));
}

/// Invariant: What is typed in Find a tool narrows the tiles to those that match every word, by name, standard or everyday word, and a line says so when none match.
/// Regression: Find a tool left every tile drawn, or matched "bip85" only as typed with its hyphen.
/// Owner: app
#[test]
fn find_a_tool_narrows_the_tiles() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    for c in "bip85".chars() {
        let _ = Tools::update(&mut state, Msg::Typed(c), &cx);
    }
    let shown = drawn(&state, &cx);
    assert!(shown.contains(&Press::Catalog(Tool::Bip85)));
    assert!(!shown.contains(&Press::Catalog(Tool::Sign)));
    for c in "zzzz".chars() {
        let _ = Tools::update(&mut state, Msg::Typed(c), &cx);
    }
    assert!(
        !drawn(&state, &cx)
            .iter()
            .any(|p| matches!(p, Press::Catalog(_)))
    );
    let _ = Tools::update(&mut state, Msg::Press(Press::Clear), &cx);
    assert!(drawn(&state, &cx).contains(&Press::Catalog(Tool::Sign)));
}

/// Invariant: Find a tool holds at most 40 characters, takes no control character, and tells the bar what is typed.
/// Regression: a control character or a long paste filled the field.
/// Owner: app
#[test]
fn find_a_tool_holds_forty_characters_and_no_control() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    let _ = Tools::update(&mut state, Msg::Typed('\n'), &cx);
    assert_eq!(state.find().as_str(), "");
    let mut last = Vec::new();
    for _ in 0..45 {
        last = seen(Tools::update(&mut state, Msg::Typed('a'), &cx)).outs;
    }
    assert_eq!(state.find().as_str().chars().count(), 40);
    assert!(matches!(&last[..], [Out::Search { focused: true, .. }]));
    state.at_lock();
    assert_eq!(state.find().as_str().chars().count(), 40);
}
