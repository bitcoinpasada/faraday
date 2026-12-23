//! What the Tools page draws and what a press on a tile does.

use faraday_app_test::{TestView, hits_of, seen, with_show};
use faraday_kernel::session::FileKind;
use faraday_kernel::{AtLock, Carried, Ctx, Feature, FlowMsg, Gate, ScanFor, Tool, route};
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_testkit::{kits, test_seeds};
use faraday_text::secret::SecretText;

use crate::{Ask, Asker, Body, Msg, Out, Page, Press, Refusal, State, Tools, body};

fn started(cx: &Ctx<'_>) -> State {
    Tools::start(&mut Carried::empty(), cx).0
}

/// Every press the Tools page draws.
fn drawn(state: &State, cx: &Ctx<'_>) -> Vec<Press> {
    with_show(|show| {
        let model = body(
            state,
            Page::Catalog,
            &cx.view,
            show,
            crate::Waits::default(),
        );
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

/// Invariant: Only the tile of the key whose backup flow waits says Continue: the GPG key's, Secure Boot's, both or neither.
/// Regression: The line stood on the other key's tile too, or on neither, so a person began again beside a flow half done.
/// Owner: app
#[test]
fn a_waiting_flows_own_tile_alone_says_continue() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let state = started(&cx);
    let own = |tool| crate::tile(&faraday_strings::EN, tool).line;
    for (gpg, secure_boot) in [(false, false), (true, false), (false, true), (true, true)] {
        let waits = crate::Waits { gpg, secure_boot };
        let lines = with_show(|show| {
            let model = body(&state, Page::Catalog, &cx.view, show, waits);
            faraday_app_test::texts_of((2000, 30000), |ui| {
                <Body<'_> as faraday_present::Drawn<Press>>::draw(&model, ui);
            })
        });
        let count = |t: &str| lines.iter().filter(|l| *l == t).count();
        let waiting = usize::from(gpg) + usize::from(secure_boot);
        assert_eq!(
            count(faraday_strings::EN.backup_flow_continue_make),
            waiting
        );
        assert_eq!(count(own(Tool::GpgKey)), usize::from(!gpg), "{lines:?}");
        assert_eq!(
            count(own(Tool::SecureBoot)),
            usize::from(!secure_boot),
            "{lines:?}"
        );
    }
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

/// The calculator open, and what its card shows in its field.
fn calculator_field(state: &State, cx: &Ctx<'_>) -> (faraday_calculators::Tool, String) {
    let calculators = state.calculators.inner();
    let text = with_show(|show| {
        faraday_present::ShowFlow::card(calculators, &cx.view, show)
            .0
            .iter()
            .find_map(|b| match b {
                faraday_organisms::content::Block::Field(f) => Some(f.text.as_str().to_owned()),
                _ => None,
            })
            .unwrap_or_default()
    });
    (calculators.tool(), text)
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
        Msg::Calculators(FlowMsg::Own(faraday_calculators::Own::Field(typed('a')))),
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

/// Invariant: A scan answers only the child that asked, once; a scan nobody asked for, or one asked before the page was left, is dropped.
/// Regression: A scanned secret reached whichever child was open, or a second scan reached the child again.
/// Owner: app
#[test]
fn a_scan_answers_the_child_that_asked_once() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    // Convert an xpub takes a scanned code; Hashes, which stands first, takes none.
    let _ = press(&mut state, &cx, Tool::ConvertXpub);
    let scan = |state: &mut State, text: &str| {
        let _ = route::<Tools>(state, Msg::Scanned(SecretText::of(text)), &cx);
    };
    let ask = |state: &mut State| {
        let ask = Msg::Asked(Ask::Scan(Asker::Calculators, ScanFor::ToolText));
        let outs = seen(route::<Tools>(state, ask, &cx)).outs;
        assert!(matches!(outs.as_slice(), [Out::Scan(_)]));
    };
    scan(&mut state, "abc");
    assert_eq!(calculator_field(&state, &cx).1, "");
    ask(&mut state);
    scan(&mut state, "abc");
    assert_eq!(calculator_field(&state, &cx).1, "abc");
    scan(&mut state, "xyz");
    assert_eq!(calculator_field(&state, &cx).1, "abc");
    ask(&mut state);
    let _ = route::<Tools>(&mut state, Msg::Left, &cx);
    scan(&mut state, "xyz");
    assert_eq!(calculator_field(&state, &cx).1, "abc");
}

/// Invariant: The device check's answer shows Lightning's private key only for the gate it asked under, once, and not after the ask is dropped or the page is left.
/// Regression: Any cleared gate showed Lightning's private key, or an answer after a Back or a cancelled Devices sheet still showed the node key.
/// Owner: app
#[test]
fn a_cleared_gate_answers_only_the_ask_under_it() {
    use faraday_lightning::{LightningOwn, NodeSource};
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
    // Show pressed through the area: the ask goes up, under the gate Lightning minted.
    let show = |state: &mut State| -> Gate {
        let mut waiting = vec![own(LightningOwn::Show)];
        let mut outs = Vec::new();
        while let Some(m) = waiting.pop() {
            let fx = seen(Tools::update(state, m, &cx));
            outs.extend(fx.outs);
            waiting.extend(fx.thens);
        }
        match outs.as_slice() {
            [Out::Reveal(g)] => *g,
            _ => panic!("Show asks the device check"),
        }
    };
    let _ = Tools::update(
        &mut state,
        own(LightningOwn::Pick(NodeSource::Key(fp))),
        &cx,
    );
    let gate = show(&mut state);
    let _ = Tools::update(&mut state, Msg::Cleared(Gate::app(gate.get() + 1)), &cx);
    assert!(!state.lightning.private_key_shown());
    let _ = Tools::update(&mut state, Msg::Cleared(gate), &cx);
    assert!(state.lightning.private_key_shown());
    // Hidden again, the same answer a second time shows nothing.
    let _ = Tools::update(&mut state, own(LightningOwn::Show), &cx);
    let _ = Tools::update(&mut state, Msg::Cleared(gate), &cx);
    assert!(!state.lightning.private_key_shown());
    // The ask dropped at the Devices sheet.
    let gate = show(&mut state);
    let _ = Tools::update(&mut state, Msg::Dropped, &cx);
    let _ = Tools::update(&mut state, Msg::Cleared(gate), &cx);
    assert!(!state.lightning.private_key_shown());
    // The page left between the ask and the answer.
    let gate = show(&mut state);
    let _ = Tools::update(&mut state, Msg::Left, &cx);
    let _ = Tools::update(
        &mut state,
        own(LightningOwn::Pick(NodeSource::Key(fp))),
        &cx,
    );
    let _ = Tools::update(&mut state, Msg::Cleared(gate), &cx);
    assert!(!state.lightning.private_key_shown());
}

/// Invariant: Sign a message, drawn with no single-key wallet whose key is here, is refused when pressed; once one is loaded it opens, and while its key waits for its backup it is refused again.
/// Regression: the tile opened Sign a message with no wallet to sign for, or only wallets whose key waits for its backup.
/// Owner: app
/// Slow (over 0.1 s): the wallet is loaded twice over, deriving its keys.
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

/// Invariant: A tile that needs an open vault, with none open, is not refused and still opens, so it can lead into making or unlocking one.
/// Regression: The tile was refused for want of a vault, so no vault could be made from it.
/// Owner: app
#[test]
fn a_vault_tile_with_no_vault_still_opens() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    for tool in [Tool::Codes, Tool::KeepassExport] {
        let (refused, outs) = press(&mut state, &cx, tool);
        assert!(refused.is_none());
        assert!(goes(&outs, tool));
    }
}

/// Invariant: A key typed in a calculator's field, in the OTS check's hash field or in the words' field of Lightning's words card is held by that field's feature, and the area says so.
/// Regression: The area had no way for a typed key, then none for Lightning, so no calculator's field and no Core Lightning words could be typed in on the device.
/// Owner: app
#[test]
fn a_key_typed_on_a_tools_page_reaches_its_field() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    let q = || Typed {
        key: Key::Char('q'),
        by: KeyBy::Hardware,
    };
    let lightning = |own| Msg::Lightning(faraday_lightning::Msg::Lightning(FlowMsg::Own(own)));
    let _ = Tools::update(
        &mut state,
        lightning(faraday_lightning::LightningOwn::Pick(
            faraday_lightning::NodeSource::CoreLightning,
        )),
        &cx,
    );
    let _ = Tools::update(
        &mut state,
        lightning(faraday_lightning::LightningPress::WordsKey(q()).into()),
        &cx,
    );
    assert!(state.holds().typed, "the words card's field takes it");
    state.at_lock();
    let key = faraday_calculators::Press::FieldKey(q()).into();
    let _ = Tools::update(&mut state, Msg::Calculators(FlowMsg::Own(key)), &cx);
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
    let key = faraday_ots_check::Press::FieldKey(q()).into();
    let _ = Tools::update(&mut state, ots(key), &cx);
    assert!(state.holds().typed);
}
