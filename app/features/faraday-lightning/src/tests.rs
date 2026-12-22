//! Lightning's rules: what Decode a Lightning invoice reads and refuses, and what a lock leaves.

use faraday_app_test::{TestView, with_show};
use faraday_kernel::reveal::Answer;
use faraday_kernel::{AtLock, Carried, Ctx, Feature, FlowMsg, StepFlow, route};
use faraday_kernel::{FactsChanged, FileId, Gate, Notice, session};
use faraday_organisms::content::Block;
use faraday_pass_field::By;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_testkit::test_seeds;

mod hsm_file;
mod pick;
mod sources;

use crate::present::invoice_rows;
use crate::{
    InvoiceFlow, InvoiceOwn, InvoiceStep, LightningFlow, LightningOwn, LightningRefusal,
    LightningStep, Msg, NodeSource, Out, Page, Read, State,
};

const VECTORS: &str = include_str!("../../../../tools/vectors/lightning-bolt11/invoice-test.json");

/// The published BOLT 11 invoice whose description holds `of`.
fn published(of: &str) -> String {
    let at = VECTORS.find(of).unwrap_or(0);
    let rest = &VECTORS[at..];
    let from = rest.find("\"invoice\": \"").map_or(0, |i| i + 12);
    let rest = &rest[from..];
    rest[..rest.find('"').unwrap_or(0)].to_string()
}

fn with_cx<R>(f: impl FnOnce(&Ctx<'_>) -> R) -> R {
    let tv = TestView::demo();
    let cx = tv.ctx();
    f(&cx)
}

/// A device on Mainnet, not Practice, with the first test seed loaded.
fn with_key<R>(view: TestView, f: impl FnOnce(&Ctx<'_>, [u8; 4]) -> R) -> R {
    let tv = view.with_key(test_seeds()[0]);
    let cx = tv.ctx();
    let fp = cx
        .view
        .session
        .keys()
        .info(0)
        .map(|i| i.fingerprint.0)
        .unwrap_or_default();
    f(&cx, fp)
}

fn type_in(flow: &mut InvoiceFlow, text: &str, cx: &Ctx<'_>) {
    for c in text.chars() {
        let _ = flow.own(
            InvoiceOwn::Field(faraday_text_field::Msg::Key(Key::Char(c))),
            cx,
        );
    }
}

fn brought(flow: &mut InvoiceFlow, text: &str, cx: &Ctx<'_>) {
    let _ = flow.own(InvoiceOwn::Brought(Text::of(text)), cx);
}

/// Invariant: A published BOLT 11 invoice brought in is decoded at once and its amount, in satoshis, and its payee are read as the standard says; the Result card opens on it.
/// Regression: A valid invoice is refused, or read with another amount, or the card stays on the field.
/// Owner: app
#[test]
fn a_published_invoice_is_taken_apart() {
    let coffee = published("cup of coffee");
    with_cx(|cx| {
        let mut flow = InvoiceFlow::new();
        brought(&mut flow, &coffee, cx);
        assert_eq!(flow.at(), InvoiceStep::Result);
        match flow.read() {
            Some(Read::Invoice(i)) => assert_eq!(i.amount_msat, Some(250_000_000)),
            _ => panic!("the published invoice was not read"),
        }
        with_show(|show| {
            let rows = flow.rows(show.strings());
            let shown: Vec<String> = rows
                .iter()
                .filter_map(|b| match b {
                    Block::Fact { value, .. } => Some(value.as_str().to_string()),
                    _ => None,
                })
                .collect();
            assert!(shown.iter().any(|v| v == "250000 sat"));
        });
    });
}

/// Invariant: An invoice whose text was changed is refused with a line saying so and no row of it is shown.
/// Regression: A corrupted invoice reads as valid, or the refusal is not shown.
/// Owner: app
#[test]
fn a_changed_invoice_is_refused_and_shows_its_reason() {
    let mut text = published("cup of coffee");
    let last = text.pop().unwrap_or('q');
    text.push(if last == 'q' { 'p' } else { 'q' });
    with_cx(|cx| {
        let mut flow = InvoiceFlow::new();
        brought(&mut flow, &text, cx);
        assert!(matches!(flow.read(), Some(Read::Refused(_))));
        with_show(|show| {
            let rows = flow.rows(show.strings());
            assert_eq!(rows.len(), 1);
            assert!(matches!(rows[0], Block::Refused(_)));
        });
    });
}

/// Invariant: A text that starts `lno1`, with or after `lightning:`, is read as an offer and refused by the offer reader's reasons, never as an invoice.
/// Regression: An offer is judged as a BOLT 11 invoice and shown a wrong refusal.
/// Owner: app
#[test]
fn an_offer_is_read_as_an_offer() {
    with_cx(|cx| {
        let mut flow = InvoiceFlow::new();
        brought(&mut flow, "lightning:LNO1qqqqqqqq", cx);
        assert!(matches!(flow.read(), Some(Read::OfferRefused(_))));
    });
}

/// Invariant: A description carrying a line break or a control character is shown on one line.
/// Regression: A line break in an invoice's description draws as another row, and so can pose as a field the invoice does not have (main c535fcc16)
/// Owner: app
#[test]
fn a_description_with_a_line_break_shows_on_one_line() {
    let coffee = published("cup of coffee");
    let Ok(mut invoice) = faraday_codec::bolt11::decode(&coffee) else {
        panic!("the published invoice was refused");
    };
    invoice.description = Some("coffee\nPayee\r\u{7}02ab".to_string());
    with_show(|show| {
        let rows = invoice_rows(&invoice, show.strings());
        let described = rows.iter().find_map(|b| match b {
            Block::Fact { label, value, .. }
                if label.as_str() == show.strings().invoice_description =>
            {
                Some(value.as_str().to_string())
            }
            _ => None,
        });
        assert_eq!(described.as_deref(), Some("coffeePayee02ab"));
    });
}

/// Invariant: White space typed into the field is not taken, and Enter decodes what is there; a change to the text drops what was read.
/// Regression: A space typed into an invoice breaks it, Enter does nothing, or an invoice's old reading stays under changed text.
/// Owner: app
#[test]
fn typing_takes_no_white_space_and_enter_decodes() {
    let coffee = published("cup of coffee");
    with_cx(|cx| {
        let mut flow = InvoiceFlow::new();
        type_in(&mut flow, &format!(" {coffee} \t"), cx);
        assert_eq!(flow.field().secret().as_str(), coffee);
        assert!(flow.read().is_none());
        let _ = flow.own(
            InvoiceOwn::Field(faraday_text_field::Msg::Key(Key::Enter)),
            cx,
        );
        assert!(matches!(flow.read(), Some(Read::Invoice(_))));
        let _ = flow.own(
            InvoiceOwn::Field(faraday_text_field::Msg::Key(Key::Backspace)),
            cx,
        );
        assert!(flow.read().is_none());
    });
}

/// Invariant: Decode with nothing in the field reads nothing and stays on the field.
/// Regression: An empty field is read as a refused invoice.
/// Owner: app
#[test]
fn decode_with_an_empty_field_reads_nothing() {
    with_cx(|cx| {
        let mut flow = InvoiceFlow::new();
        let _ = flow.own(InvoiceOwn::Decode, cx);
        assert!(flow.read().is_none());
        assert_eq!(flow.at(), InvoiceStep::Input);
    });
}

/// Invariant: A lock empties the field and what it read, and nothing is held after it.
/// Regression: An invoice pasted, or a mistyped secret typed into the field, is still there after a lock.
/// Owner: app
#[test]
fn a_lock_empties_the_invoice() {
    let coffee = published("cup of coffee");
    with_cx(|cx| {
        let mut state = State {
            page: Page::Invoice,
            lightning: <LightningFlow as Feature>::start(&mut Carried::empty(), cx).0,
            invoice: <InvoiceFlow as Feature>::start(&mut Carried::empty(), cx).0,
        };
        let _ = route::<InvoiceFlow>(
            &mut state.invoice,
            FlowMsg::Own(InvoiceOwn::Brought(Text::of(&coffee))),
            cx,
        );
        assert!(state.invoice.inner().read().is_some());
        state.at_lock();
        assert!(state.invoice.inner().read().is_none());
        assert!(state.invoice.inner().field().is_empty());
        assert_eq!(state.holds(), faraday_kernel::Holds::NONE);
    });
}

/// Invariant: Each loaded key with words gives its node key in both forms, ldk-node's and Core Lightning's, and the card moves to the node; a key that is not loaded is refused as having no seed.
/// Regression: A loaded key's node is not found, the card stays on the sources, or an unknown key gives a node.
/// Owner: app
#[test]
fn a_loaded_key_gives_its_node_both_ways() {
    with_key(TestView::device(), |cx, fp| {
        for source in [NodeSource::Key(fp), NodeSource::KeyCln(fp)] {
            let mut flow = LightningFlow::new();
            let _ = flow.own(LightningOwn::Pick(source), cx);
            assert_eq!(flow.at(), LightningStep::Node);
            assert!(flow.node().is_some());
        }
        let flow = LightningFlow::new();
        assert_eq!(
            flow.refuses(&LightningOwn::Pick(NodeSource::Key([0; 4])), &cx.view),
            Some(LightningRefusal::ThisKey)
        );
    });
}

/// The private key's value as the node card draws it, if the card has the row.
fn private_drawn(flow: &LightningFlow, cx: &Ctx<'_>) -> Option<String> {
    use faraday_present::ShowFlow;
    let label = faraday_strings::EN.lightning_private_key;
    with_show(|show| {
        ShowFlow::card(flow, &cx.view, show)
            .0
            .into_iter()
            .find_map(|b| match b {
                Block::Reveal(m) => m
                    .rows()
                    .find(|(l, _)| l.as_str() == label)
                    .map(|(_, v)| v.to_string()),
                _ => None,
            })
    })
}

/// What the node card's drawn Show (or Hide) sends, as a person presses it; it must be offered.
fn drawn_show(flow: &LightningFlow, cx: &Ctx<'_>) -> LightningOwn {
    use faraday_organisms::{Offered, RevealForm};
    use faraday_present::{FlowPress, ShowFlow};
    with_show(|show| {
        ShowFlow::card(flow, &cx.view, show)
            .0
            .into_iter()
            .find_map(|b| match b {
                Block::Reveal(m) => match m.form() {
                    RevealForm::Button {
                        offered: Offered::Yes(FlowPress::Own(p)),
                        ..
                    } => Some(LightningOwn::from(p.clone())),
                    _ => None,
                },
                _ => None,
            })
    })
    .unwrap_or_else(|| panic!("the node card draws an offered Show"))
}

/// Show pressed on the drawn card: the gate it asks the device check under.
fn show_asked(flow: &mut LightningFlow, cx: &Ctx<'_>) -> Gate {
    let show = drawn_show(flow, cx);
    match faraday_app_test::seen(flow.own(show, cx)).outs.as_slice() {
        [Out::Reveal(g)] => *g,
        _ => panic!("Show asks the device check"),
    }
}

fn answer(flow: &mut LightningFlow, gate: Gate, cx: &Ctx<'_>) {
    let _ = flow.own(LightningOwn::Reveal(Answer::cleared(gate)), cx);
}

/// Invariant: The node card draws the private key masked until the device check answers its drawn Show's own latest ask; an unasked answer, another gate's or one after Left shows nothing, the answer after the Devices sheet's hide shows it, Show again hides it, the hex is held only while it shows (gone at a hide, Show again and a node picked again), and after Left it is masked again on return.
/// Regression: Show puts the private key on screen without the device check, any gate's answer shows it, the Devices sheet's hide dropped the ask so a second Show was needed, or it is still shown when the page is opened again.
/// Owner: app
#[test]
fn the_private_key_shows_only_once_the_device_check_clears_it() {
    let mask = "\u{2022}".repeat(8);
    let mask = mask.as_str();
    with_key(TestView::device(), |cx, fp| {
        let mut flow = LightningFlow::new();
        let _ = flow.own(LightningOwn::Pick(NodeSource::Key(fp)), cx);
        assert_eq!(private_drawn(&flow, cx).as_deref(), Some(mask));
        answer(&mut flow, Gate::app(8), cx);
        assert_eq!(private_drawn(&flow, cx).as_deref(), Some(mask));
        let gate = show_asked(&mut flow, cx);
        answer(&mut flow, Gate::app(gate.get() + 1), cx);
        assert_eq!(private_drawn(&flow, cx).as_deref(), Some(mask));
        answer(&mut flow, gate, cx);
        let clear = private_drawn(&flow, cx).unwrap_or_default();
        assert!(!clear.is_empty() && !clear.contains('\u{2022}'), "{clear}");
        assert!(flow.shown() && flow.holds_private());
        // Show again (the drawn Hide) hides it, asking nothing, and the hex goes.
        let hide = drawn_show(&flow, cx);
        assert!(faraday_app_test::seen(flow.own(hide, cx)).outs.is_empty());
        assert_eq!(private_drawn(&flow, cx).as_deref(), Some(mask));
        assert!(!flow.holds_private());
        // The Devices sheet's hide between the ask and the answer keeps the ask: it opens.
        let gate = show_asked(&mut flow, cx);
        let _ = StepFlow::notice(&mut flow, &Notice::Hide, cx);
        assert_eq!(private_drawn(&flow, cx).as_deref(), Some(mask));
        answer(&mut flow, gate, cx);
        assert!(flow.shown() && flow.holds_private());
        AtLock::hide(&mut flow);
        assert_eq!(private_drawn(&flow, cx).as_deref(), Some(mask));
        assert!(!flow.holds_private());
        // Shown, then the node picked again: the hex goes with the node.
        let gate = show_asked(&mut flow, cx);
        answer(&mut flow, gate, cx);
        assert!(flow.holds_private());
        let _ = flow.own(LightningOwn::Pick(NodeSource::Key(fp)), cx);
        assert!(!flow.holds_private());
        assert_eq!(private_drawn(&flow, cx).as_deref(), Some(mask));
        // Shown, then Left: masked when the page is opened again.
        let gate = show_asked(&mut flow, cx);
        answer(&mut flow, gate, cx);
        let _ = faraday_app_test::left(&mut flow, cx);
        let _ = flow.own(LightningOwn::Pick(NodeSource::Key(fp)), cx);
        assert_eq!(private_drawn(&flow, cx).as_deref(), Some(mask));
        // Asked, then Left, then the late answer: masked.
        let gate = show_asked(&mut flow, cx);
        let _ = faraday_app_test::left(&mut flow, cx);
        let _ = flow.own(LightningOwn::Pick(NodeSource::Key(fp)), cx);
        answer(&mut flow, gate, cx);
        assert_eq!(private_drawn(&flow, cx).as_deref(), Some(mask));
        assert!(!flow.shown());
    });
}

/// Invariant: In Practice Show is refused, and a Show with no node found is refused.
/// Regression: Practice shows a private key, or Show with no node found asks the device check.
/// Owner: app
#[test]
fn practice_and_an_empty_page_refuse_show() {
    with_key(TestView::demo(), |cx, fp| {
        let mut flow = LightningFlow::new();
        let _ = flow.own(LightningOwn::Pick(NodeSource::Key(fp)), cx);
        assert_eq!(
            flow.refuses(&LightningOwn::Show, &cx.view),
            Some(LightningRefusal::Practice)
        );
    });
    with_key(TestView::device(), |cx, _| {
        let flow = LightningFlow::new();
        assert_eq!(
            flow.refuses(&LightningOwn::Show, &cx.view),
            Some(LightningRefusal::NoNode)
        );
    });
}

/// Invariant: A lock empties the node key, the words and the passphrase, and takes the private key off the screen; nothing is held after it.
/// Regression: A node key, its private key or Core Lightning's typed words are still held or shown after a lock.
/// Owner: app
#[test]
fn a_lock_empties_the_node_and_the_words() {
    with_key(TestView::device(), |cx, fp| {
        let mut state = State {
            page: Page::Lightning,
            lightning: <LightningFlow as Feature>::start(&mut Carried::empty(), cx).0,
            invoice: <InvoiceFlow as Feature>::start(&mut Carried::empty(), cx).0,
        };
        let pick = |s| FlowMsg::Own(LightningOwn::Pick(s));
        let _ = route::<LightningFlow>(&mut state.lightning, pick(NodeSource::Key(fp)), cx);
        let _ = route::<LightningFlow>(&mut state.lightning, pick(NodeSource::CoreLightning), cx);
        let _ = route::<LightningFlow>(
            &mut state.lightning,
            FlowMsg::Own(LightningOwn::Words(faraday_text_field::Msg::Fill(
                faraday_text::secret::SecretText::of("abandon abandon"),
            ))),
            cx,
        );
        assert!(!state.lightning.inner().words().is_empty());
        let _ = route::<LightningFlow>(&mut state.lightning, pick(NodeSource::Key(fp)), cx);
        let asked = faraday_app_test::seen(route::<LightningFlow>(
            &mut state.lightning,
            FlowMsg::Own(LightningOwn::Show),
            cx,
        ));
        let [Out::Reveal(gate)] = asked.outs.as_slice() else {
            panic!("Show asks the device check")
        };
        let _ = route::<LightningFlow>(
            &mut state.lightning,
            FlowMsg::Own(LightningOwn::Reveal(Answer::cleared(*gate))),
            cx,
        );
        assert!(state.lightning.inner().node().is_some());
        assert!(state.lightning.inner().shown());
        assert_ne!(state.holds(), faraday_kernel::Holds::NONE);
        state.at_lock();
        assert!(state.lightning.inner().node().is_none());
        assert!(!state.lightning.inner().shown());
        assert!(state.lightning.inner().words().is_empty());
        assert_eq!(state.holds(), faraday_kernel::Holds::NONE);
    });
}

/// Invariant: With a stick in the way a character typed into the words or the passphrase goes nowhere (both are secret fields and refuse it), and a stick arriving clears the words and the node.
/// Regression: Words of a key are typed with a stick attached, or a node stays on show after a stick arrives.
/// Owner: app
#[test]
fn a_stick_in_the_way_takes_no_typing_and_clears_the_node() {
    with_key(TestView::device().with_stick_attached(), |cx, fp| {
        let mut flow = LightningFlow::new();
        let _ = flow.own(LightningOwn::Pick(NodeSource::CoreLightning), cx);
        let _ = flow.own(
            LightningOwn::Words(faraday_text_field::Msg::Key(Key::Char('a'))),
            cx,
        );
        let _ = flow.own(
            LightningOwn::Pass(faraday_pass_field::Msg::Key(Key::Char('a'), By::Screen)),
            cx,
        );
        assert!(flow.words().is_empty(), "no word typed");
        assert!(flow.pass().is_empty(), "no passphrase typed");
        let _ = flow.own(LightningOwn::Pick(NodeSource::Key(fp)), cx);
        assert!(flow.node().is_some());
        let _ = flow.notice(&Notice::Facts(FactsChanged::Sticks), cx);
        assert!(flow.node().is_none());
        assert_eq!(flow.at(), LightningStep::Source);
    });
}

/// Invariant: Core Lightning's words typed are read into a node key, and wrong words or a published sample's are refused with a line and no node.
/// Regression: Typed words give no node, or wrong words give one.
/// Owner: app
#[test]
fn core_lightning_words_make_a_node_and_wrong_words_none() {
    with_key(TestView::device(), |cx, _| {
        let mut flow = LightningFlow::new();
        let _ = flow.own(LightningOwn::Pick(NodeSource::CoreLightning), cx);
        assert_eq!(flow.at(), LightningStep::Words);
        let fill = |flow: &mut LightningFlow, words: &str| {
            let _ = flow.own(
                LightningOwn::Words(faraday_text_field::Msg::Fill(
                    faraday_text::secret::SecretText::of(words),
                )),
                cx,
            );
        };
        fill(&mut flow, "abandon abandon abandon");
        let _ = flow.own(LightningOwn::Read, cx);
        assert!(flow.node().is_none());
        assert!(flow.error().is_some());
        assert_eq!(flow.at(), LightningStep::Words);
        // A published sample's words are refused on Mainnet, as a node of a sample.
        fill(&mut flow, test_seeds()[0].words);
        let _ = flow.own(LightningOwn::Read, cx);
        assert!(flow.node().is_none());
        assert!(flow.error().is_some());
        fill(
            &mut flow,
            "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong",
        );
        let _ = flow.own(LightningOwn::Read, cx);
        assert!(flow.node().is_some());
        assert_eq!(flow.at(), LightningStep::Node);
    });
}

const SPANISH: &str = "ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco abierto";

/// Invariant: Core Lightning's words typed in another language than English are refused with the not-English line and give no node.
/// Regression: Spanish words were read as English words, or refused with the line of words that are no words.
/// Owner: app
#[test]
fn core_lightning_words_in_another_language_are_refused_by_name() {
    with_key(TestView::device(), |cx, _| {
        let mut flow = LightningFlow::new();
        let _ = flow.own(LightningOwn::Pick(NodeSource::CoreLightning), cx);
        let _ = flow.own(
            LightningOwn::Words(faraday_text_field::Msg::Fill(
                faraday_text::secret::SecretText::of(SPANISH),
            )),
            cx,
        );
        let _ = flow.own(LightningOwn::Read, cx);
        assert!(flow.node().is_none());
        assert_eq!(
            flow.error().map(Text::as_str),
            Some(faraday_strings::EN.lightning_hsm_not_english)
        );
        assert_eq!(flow.at(), LightningStep::Words);
    });
}

/// Invariant: A loaded key whose words are Spanish gives its ldk-node key but no Core Lightning key: choosing it as Core Lightning's gives no node and says the words must be English.
/// Regression: A key of another language than English was read as Core Lightning's English words, left a node of the key chosen before on show, or was refused with nothing said.
/// Owner: app
#[test]
fn a_loaded_key_in_another_language_gives_no_core_lightning_node() {
    let view = TestView::device().with_key(faraday_testkit::TestSeed {
        name: "Spanish",
        words: SPANISH,
    });
    let cx = view.ctx();
    let fp = cx
        .view
        .session
        .keys()
        .info(0)
        .map(|i| i.fingerprint.0)
        .unwrap_or_default();
    let mut flow = LightningFlow::new();
    let _ = flow.own(LightningOwn::Pick(NodeSource::Key(fp)), &cx);
    assert!(flow.node().is_some());
    let _ = flow.own(LightningOwn::Pick(NodeSource::KeyCln(fp)), &cx);
    assert!(flow.node().is_none());
    assert_eq!(flow.at(), LightningStep::Node);
    assert_eq!(
        flow.error().map(|e| e.as_str().to_string()),
        Some(faraday_strings::EN.lightning_hsm_not_english.to_string())
    );
}

/// Invariant: Cancelling drops the node key, Core Lightning's typed words and the passphrase; leaving the page keeps the words and the passphrase for the page shown again, until a lock; either takes the private key off the screen, and coming back asks the device check again before any private key is drawn.
/// Regression: A Cancel or a lock kept the node, the words and the passphrase; a leave dropped them, so the person coming back found the words gone; or the next visit drew the private key at once.
/// Owner: app
#[test]
fn cancelling_drops_the_node_and_the_words_and_leaving_keeps_them_until_a_lock() {
    with_key(TestView::device(), |cx, _| {
        for cancel in [false, true] {
            let mut state = State {
                page: Page::Lightning,
                lightning: <LightningFlow as Feature>::start(&mut Carried::empty(), cx).0,
                invoice: <InvoiceFlow as Feature>::start(&mut Carried::empty(), cx).0,
            };
            let own = |m| FlowMsg::Own(m);
            let _ = route::<LightningFlow>(
                &mut state.lightning,
                own(LightningOwn::Pick(NodeSource::CoreLightning)),
                cx,
            );
            let _ = route::<LightningFlow>(
                &mut state.lightning,
                own(LightningOwn::Words(faraday_text_field::Msg::Fill(
                    faraday_text::secret::SecretText::of("abandon abandon"),
                ))),
                cx,
            );
            for c in ['a', 'b'] {
                let _ = route::<LightningFlow>(
                    &mut state.lightning,
                    own(LightningOwn::Pass(faraday_pass_field::Msg::Key(
                        Key::Char(c),
                        By::Screen,
                    ))),
                    cx,
                );
            }
            assert!(!state.lightning.inner().words().is_empty());
            assert!(!state.lightning.inner().pass().is_empty());
            if cancel {
                let _ = route::<LightningFlow>(&mut state.lightning, FlowMsg::Cancel, cx);
            } else {
                let _ = <crate::Lightning as Feature>::notice(&mut state, &Notice::Left, cx);
                AtLock::hide(&mut state);
                let flow = state.lightning.inner();
                assert!(
                    !flow.words().is_empty(),
                    "the words are kept across a leave"
                );
                assert!(
                    !flow.pass().is_empty(),
                    "the passphrase is kept across a leave"
                );
                assert!(!flow.shown());
                assert!(state.holds().typed);
                AtLock::at_lock(&mut state);
            }
            let flow = state.lightning.inner();
            assert!(flow.words().is_empty());
            assert!(flow.pass().is_empty());
            assert_eq!(state.holds(), faraday_kernel::Holds::NONE);
            // Coming back by the tile finds no node and nothing shown; after a Cancel, on the
            // sources.
            let _ =
                <crate::Lightning as Feature>::update(&mut state, Msg::Show(Page::Lightning), cx);
            let flow = state.lightning.inner();
            if cancel {
                assert_eq!(flow.at(), LightningStep::Source);
            }
            assert!(flow.node().is_none());
            assert!(!flow.shown());
        }
    });
}

/// Invariant: A read of words that fails leaves no node line from the key chosen before it.
/// Regression: The node of a loaded key stayed on the page after a failed read of typed words.
/// Owner: app
#[test]
fn a_failed_read_clears_the_node_line() {
    with_key(TestView::device(), |cx, fp| {
        let mut flow = LightningFlow::new();
        let _ = flow.own(LightningOwn::Pick(NodeSource::Key(fp)), cx);
        assert!(flow.node().is_some());
        let _ = flow.own(LightningOwn::Read, cx);
        assert!(flow.node().is_none());
        assert!(flow.error().is_some());
    });
}

/// Invariant: Leaving the invoice page keeps what was read for the page shown again; Cancel drops the invoice's text and what was read of it, and the page opens on the empty field.
/// Regression: A decoded invoice was gone when the person came back to the page, or was still on the page after Cancel.
/// Owner: app
#[test]
fn leaving_the_invoice_page_keeps_it_and_cancel_starts_it_afresh() {
    let coffee = published("cup of coffee");
    with_cx(|cx| {
        let mut flow = InvoiceFlow::new();
        brought(&mut flow, &coffee, cx);
        assert_eq!(flow.at(), InvoiceStep::Result);
        let _ = faraday_app_test::left(&mut flow, cx);
        assert_eq!(flow.at(), InvoiceStep::Result);
        assert!(flow.read().is_some());
        let _ = faraday_app_test::discarded(&mut flow);
        assert_eq!(flow.at(), InvoiceStep::Input);
        assert!(flow.read().is_none());
        assert!(flow.field().is_empty());
    });
}

/// Invariant: Showing the node's private key works nothing out: the press that asks the device check and its answer count no costly work, the key being lent from the session while it shows.
/// Regression: The node key was derived again for the answer or for each message while it showed, a costly call on the path of a press that shows a secret.
/// Owner: app
#[test]
fn showing_the_private_key_works_nothing_out() {
    with_key(TestView::device(), |cx, fp| {
        let mut flow = LightningFlow::new();
        let _ = flow.own(LightningOwn::Pick(NodeSource::Key(fp)), cx);
        faraday_app_test::forget_counts();
        let gate = show_asked(&mut flow, cx);
        answer(&mut flow, gate, cx);
        assert_ne!(
            private_drawn(&flow, cx).as_deref(),
            Some("\u{2022}".repeat(8).as_str()),
            "the key shows"
        );
        assert_eq!(faraday_app_test::counted(), [], "nothing worked out");
    });
}

/// Invariant: After Clear, only the file asked for since fills the field; an earlier file's late text is dropped.
/// Regression: Clear counted the asks again from one, so the file asked for before it was read in place of the one asked for after.
/// Owner: app
#[test]
fn a_file_asked_for_before_clear_never_fills_the_field_after_it() {
    let coffee = published("cup of coffee");
    let file = |text: &str| {
        faraday_kernel::Done::Session(session::Done::ReadFile(Ok(Bytes::new(
            text.as_bytes().to_vec(),
        ))))
    };
    with_cx(|cx| {
        let mut flow = InvoiceFlow::new();
        let ask = |flow: &mut InvoiceFlow, n| {
            faraday_app_test::seen(flow.own(InvoiceOwn::File(FileId::minted(n)), cx))
                .changes
                .remove(0)
        };
        let give = |flow: &mut InvoiceFlow, change, text: &str| match faraday_app_test::done(
            change,
            file(text),
        ) {
            FlowMsg::Own(m) => {
                let _ = flow.own(m, cx);
            }
            _ => panic!("the answer is the page's own message"),
        };
        let before = ask(&mut flow, 1);
        let _ = flow.own(InvoiceOwn::Clear, cx);
        let after = ask(&mut flow, 2);
        give(&mut flow, before, "lno1");
        assert!(flow.field().is_empty());
        give(&mut flow, after, &format!("{coffee}\n"));
        assert!(matches!(flow.read(), Some(Read::Invoice(_))));
    });
}
