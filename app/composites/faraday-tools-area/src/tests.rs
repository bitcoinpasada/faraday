//! What the Tools page draws and what a press on a tile does.

use faraday_app_test::{TestView, hits_of, seen, with_show};
use faraday_kernel::session::FileKind;
use faraday_kernel::{AtLock, Carried, Ctx, Feature, FlowMsg, Gate, ScanFor, Tool};
use faraday_port::event::Key;
use faraday_testkit::{kits, test_seeds};
use faraday_text::secret::SecretText;

use crate::{Ask, Asker, Body, Msg, Out, Page, Press, Refusal, State, Tools, body};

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

/// What the calculators page shows in its field.
fn calculator_field(state: &State, cx: &Ctx<'_>) -> (faraday_calculators::Tool, String) {
    with_show(|show| match body(state, Page::Tools, &cx.view, show) {
        Body::Tools(m) => (m.tool, m.field.text.to_owned()),
        _ => unreachable!("the calculators page is the calculators' body"),
    })
}

fn typed(c: char) -> faraday_text_field::Msg {
    faraday_text_field::Msg::Key(Key::Char(c))
}

/// Invariant: A key typed on a calculator reaches its field through the Tools area and shows, and a lock empties the field.
/// Regression: The Tools area leaves the calculators' line at `false`, so a key typed on a calculator is dropped and a typed secret key survives a lock.
/// Owner: app
#[test]
fn a_message_reaches_the_calculators_and_a_lock_wipes_it() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    let _ = Tools::update(
        &mut state,
        Msg::Calculators(faraday_calculators::Msg::Field(typed('a'))),
        &cx,
    );
    assert_eq!(calculator_field(&state, &cx).1, "a");
    assert!(state.holds().typed);
    state.at_lock();
    assert_eq!(calculator_field(&state, &cx).1, "");
    assert!(!state.holds().typed);
}

/// Invariant: A tile of a calculator opens the Tools page on that calculator.
/// Regression: A tile opened the page but the calculators stayed on Hashes, so Units opened as Hashes.
/// Owner: app
#[test]
fn a_calculator_tile_opens_that_calculator() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    assert_eq!(
        calculator_field(&state, &cx).0,
        faraday_calculators::Tool::Hashes
    );
    let (refused, outs) = press(&mut state, &cx, Tool::Units);
    assert!(refused.is_none());
    assert!(opens(&outs, Page::Tools));
    assert_eq!(
        calculator_field(&state, &cx).0,
        faraday_calculators::Tool::Units
    );
}

/// Invariant: A text brought to Decode a Lightning invoice reaches it through the Tools area, and a lock empties the field.
/// Regression: The Tools area leaves Lightning's line at `false`, so what is pasted in the invoice field is dropped, and a lock leaves it for the next person.
/// Owner: app
#[test]
fn a_message_reaches_lightning_and_a_lock_wipes_it() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    let _ = Tools::update(
        &mut state,
        Msg::Lightning(faraday_lightning::Msg::Invoice(FlowMsg::Own(
            faraday_lightning::InvoiceOwn::Field(typed('l')),
        ))),
        &cx,
    );
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.holds().typed);
}

/// Invariant: A key typed in the OTS check's hash field reaches it through the Tools area, and a lock empties the field.
/// Regression: The Tools area leaves the OTS check's line at `false`, so the typing is dropped, and a lock leaves a typed hash.
/// Owner: app
#[test]
fn a_message_reaches_the_ots_check_and_a_lock_wipes_it() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    let ots = |own| Msg::OtsCheck(FlowMsg::Own(own));
    let _ = Tools::update(
        &mut state,
        ots(faraday_ots_check::Own::Focus(
            faraday_ots_check::Field::Hash,
        )),
        &cx,
    );
    let _ = Tools::update(
        &mut state,
        ots(faraday_ots_check::Own::Field(typed('a'))),
        &cx,
    );
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.holds().typed);
}

/// Invariant: A scan answers only the child that asked, once; a scan nobody asked for is dropped.
/// Regression: A scanned secret reached whichever child was open, or a second scan reached the child again.
/// Owner: app
#[test]
fn a_scan_answers_the_child_that_asked_once() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    let _ = Tools::update(&mut state, Msg::Scanned(SecretText::of("abc")), &cx);
    assert_eq!(calculator_field(&state, &cx).1, "");
    let ask = Msg::Asked(Ask::Scan(Asker::Calculators, ScanFor::Text));
    let outs = seen(Tools::update(&mut state, ask, &cx)).outs;
    assert!(matches!(outs.as_slice(), [Out::Scan(_)]));
    let _ = Tools::update(&mut state, Msg::Scanned(SecretText::of("abc")), &cx);
    assert!(state.asked.scanned().is_none());
    let _ = Tools::update(
        &mut state,
        Msg::Asked(Ask::Scan(Asker::OtsCheck, ScanFor::Text)),
        &cx,
    );
    let _ = Tools::update(&mut state, Msg::Left, &cx);
    assert!(state.asked.scanned().is_none());
}

/// Invariant: The device check's answer shows Lightning's private key only for the gate it asked under, once, and not after the page is left.
/// Regression: Any cleared gate showed Lightning's private key, or an answer after a Back still showed the node key.
/// Owner: app
#[test]
fn a_cleared_gate_answers_only_the_ask_under_it() {
    use faraday_lightning::{LightningOwn, NodeSource, SHOW_GATE};
    let view = TestView::device().with_key(test_seeds()[0]);
    let cx = view.ctx();
    let fp = cx
        .view
        .session
        .keys()
        .info(0)
        .map(|i| i.fingerprint.0)
        .unwrap_or_default();
    let own = |m| Msg::Lightning(faraday_lightning::Msg::Lightning(FlowMsg::Own(m)));
    let mut state = started(&cx);
    let _ = Tools::update(
        &mut state,
        own(LightningOwn::Pick(NodeSource::Key(fp))),
        &cx,
    );
    let gate = Gate::app(SHOW_GATE);
    let _ = Tools::update(&mut state, Msg::Asked(Ask::Reveal(gate)), &cx);
    let _ = Tools::update(&mut state, Msg::Cleared(Gate::app(SHOW_GATE + 1)), &cx);
    assert!(!state.lightning.private_key_shown());
    let _ = Tools::update(&mut state, Msg::Cleared(gate), &cx);
    assert!(state.lightning.private_key_shown());
    // Hidden again, the same answer a second time shows nothing.
    let _ = Tools::update(&mut state, own(LightningOwn::Hide), &cx);
    let _ = Tools::update(&mut state, Msg::Cleared(gate), &cx);
    assert!(!state.lightning.private_key_shown());
    // The page left between the ask and the answer.
    let _ = Tools::update(
        &mut state,
        own(LightningOwn::Pick(NodeSource::Key(fp))),
        &cx,
    );
    let _ = Tools::update(&mut state, Msg::Asked(Ask::Reveal(gate)), &cx);
    let _ = Tools::update(&mut state, Msg::Left, &cx);
    let _ = Tools::update(
        &mut state,
        own(LightningOwn::Pick(NodeSource::Key(fp))),
        &cx,
    );
    let _ = Tools::update(&mut state, Msg::Cleared(gate), &cx);
    assert!(!state.lightning.private_key_shown());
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

/// Invariant: A tile whose tool is not wired (Sweep a key) is not drawn, found or opened, whatever the mode.
/// Regression: the tile was drawn and its press went up to a composite that dropped it, so it did nothing.
/// Owner: app
#[test]
fn a_tool_not_wired_has_no_tile_and_a_stale_press_opens_nothing() {
    for view in [TestView::demo(), TestView::device()] {
        let cx = view.ctx();
        let mut state = started(&cx);
        assert!(!drawn(&state, &cx).contains(&Press::Catalog(Tool::Sweep)));
        let outs = seen(Tools::update(
            &mut state,
            Msg::from(Press::Catalog(Tool::Sweep)),
            &cx,
        ))
        .outs;
        assert!(outs.is_empty());
    }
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
    assert!(goes(&press(&mut state, &cx, Tool::Vaults).1, Tool::Vaults));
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
    assert!(goes(&press(&mut state, &cx, Tool::Check).1, Tool::Check));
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
}

/// Invariant: A key typed on the calculators page reaches the calculator's field and one typed on the OTS check page reaches its hash field, and one typed on Lightning reaches the words' field on its words card and none on its source card.
/// Regression: The area had no arm for a typed key, then none for Lightning, so no calculator's field and no Core Lightning words could be typed in on the device.
/// Owner: app
#[test]
fn a_key_typed_on_a_tools_page_reaches_its_field() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    let _ = Tools::update(&mut state, Msg::Key(Page::Lightning, Key::Char('q')), &cx);
    assert!(!state.holds().typed, "the source card has no field");
    let lightning = |own| Msg::Lightning(faraday_lightning::Msg::Lightning(FlowMsg::Own(own)));
    let _ = Tools::update(
        &mut state,
        lightning(faraday_lightning::LightningOwn::Pick(
            faraday_lightning::NodeSource::CoreLightning,
        )),
        &cx,
    );
    let _ = Tools::update(&mut state, Msg::Key(Page::Lightning, Key::Char('q')), &cx);
    assert!(state.holds().typed, "the words card's field takes it");
    state.at_lock();
    let _ = Tools::update(&mut state, Msg::Key(Page::Tools, Key::Char('q')), &cx);
    assert_eq!(calculator_field(&state, &cx).1, "q");
    state.at_lock();
    let ots = |own| Msg::OtsCheck(FlowMsg::Own(own));
    let _ = Tools::update(
        &mut state,
        ots(faraday_ots_check::Own::Focus(
            faraday_ots_check::Field::Hash,
        )),
        &cx,
    );
    let _ = Tools::update(&mut state, Msg::Key(Page::OtsCheck, Key::Char('q')), &cx);
    assert!(state.holds().typed);
}
