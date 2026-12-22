//! Lightning's rules: what Decode a Lightning invoice reads and refuses, and what a lock leaves.

use faraday_app_test::{TestView, with_show};
use faraday_bip::keys::Network;
use faraday_codec::bolt12;
use faraday_kernel::reveal::Answer;
use faraday_kernel::{AtLock, Carried, Ctx, Feature, FlowMsg, StepFlow, route};
use faraday_kernel::{FileId, Gate, Notice, session};
use faraday_organisms::content::Block;
use faraday_pass_field::By;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_testkit::{TestSeed, test_seeds};

mod hsm_file;
mod pick;
mod sources;

use crate::present::invoice_rows;
use crate::{
    FIELD_MAX, InvoiceFlow, InvoiceOwn, LightningFlow, LightningOwn, LightningRefusal,
    LightningStep, Msg, NodeSource, Out, Page, Read, State,
};

const INVOICES: &str = include_str!("../../../../tools/vectors/lightning-bolt11/invoice-test.json");
const OFFERS: &str = include_str!("../../../../tools/vectors/lightning-bolt12/offers-test.json");

/// The published BOLT 11 invoice whose description holds `of`.
fn published(of: &str) -> String {
    text_after(INVOICES, of, "\"invoice\": \"")
}

/// The published BOLT 12 offer whose description holds `of`.
fn published_offer(of: &str) -> String {
    text_after(OFFERS, of, "\"bolt12\": \"")
}

fn text_after(vectors: &str, of: &str, field: &str) -> String {
    let (_, rest) = vectors.split_once(of).expect("the vector");
    let (_, rest) = rest.split_once(field).expect("its text");
    rest.split('"').next().unwrap_or_default().to_string()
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

/// Invariant: The amount drawn is the one the invoice or offer asks for: whole satoshis as satoshis, an amount with a part of a satoshi in millisatoshis and not rounded, a currency's with its decimal point.
/// Regression: The part of a satoshi is dropped, millisatoshis are drawn as satoshis, or 100.00 dollars is drawn as 10000 or as 100.0.
/// Owner: app
#[test]
fn an_amount_is_drawn_as_the_invoice_or_offer_asks_it() {
    let cases = [
        (published("cup of coffee"), "250000"),
        (published("0.00967878534 BTC"), "967878534"),
        (published_offer("with currency"), "100.00"),
    ];
    for (text, amount) in cases {
        let mut flow = InvoiceFlow::new();
        with_cx(|cx| brought(&mut flow, &text, cx));
        with_show(|show| {
            let drawn = flow.rows(show.strings()).iter().find_map(|b| match b {
                Block::Fact { label, value, .. }
                    if label.as_str() == show.strings().invoice_amount =>
                {
                    Some(value.as_str().to_string())
                }
                _ => None,
            });
            let drawn = drawn.unwrap_or_default();
            assert!(drawn.split(' ').any(|w| w == amount), "{drawn}");
        });
    }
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

/// Invariant: A text longer than any offer is refused as too long, never cut to the field and read as a shorter one.
/// Regression: The field holds no more than an offer may have, so a longer text is read by its first part.
/// Owner: app
#[test]
fn a_text_too_long_for_the_field_is_refused_and_not_read_cut_short() {
    let long = published_offer("with currency") + &"q".repeat(FIELD_MAX);
    with_cx(|cx| {
        let mut flow = InvoiceFlow::new();
        brought(&mut flow, &long, cx);
        assert!(matches!(
            flow.read(),
            Some(Read::OfferRefused(bolt12::Error::TooLong))
        ));
    });
}

/// Invariant: A description carrying a line break, a control character or a mark that turns the reading direction is shown on one line, without them.
/// Regression: A line break in an invoice's description draws as another row, and so can pose as a field the invoice does not have (main c535fcc16)
/// Owner: app
#[test]
fn a_description_with_a_line_break_shows_on_one_line() {
    let coffee = published("cup of coffee");
    let Ok(mut invoice) = faraday_codec::bolt11::decode(&coffee) else {
        panic!("the published invoice was refused");
    };
    invoice.description = Some("coffee\nPayee\r\u{7}\u{202e}02ab".to_string());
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

/// Invariant: A loaded key's Core Lightning node is the one Core Lightning's own test suite names for its words, and its ldk-node node the one the keys work out for ldk-node.
/// Regression: The two rows give each other's node, so a person keeps or shows the node id of the wrong wallet.
/// Owner: app
#[test]
fn a_loaded_key_gives_each_rows_own_node() {
    let abandon = TestSeed {
        name: "abandon",
        words: "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
    };
    let view = TestView::device_on(Network::Testnet).with_key(abandon);
    let cx = view.ctx();
    let keys = cx.view.session.keys();
    let fp = keys.info(0).expect("a key").fingerprint.0;
    let ldk = keys.lightning_node(cx.compute, 0).expect("words");
    let ldk = faraday_crypto::hex::encode_string(ldk.expect("a node").public());
    for (source, id) in [
        (NodeSource::Key(fp), ldk.as_str()),
        (
            NodeSource::KeyCln(fp),
            "03653e90c1ce4660fd8505dd6d643356e93cfe202af109d382787639dd5890e87d",
        ),
    ] {
        let mut flow = LightningFlow::new();
        let _ = flow.own(LightningOwn::Pick(source), &cx);
        assert_eq!(flow.at(), LightningStep::Node);
        assert_eq!(node_id(&flow).as_deref(), Some(id));
    }
}

/// The node id found, as hex.
fn node_id(flow: &LightningFlow) -> Option<String> {
    flow.node().map(|n| {
        faraday_crypto::hex::encode_string(n.public())
            .as_str()
            .to_string()
    })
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

/// The node card draws the private key's row masked.
fn masked(flow: &LightningFlow, cx: &Ctx<'_>) -> bool {
    let drawn = private_drawn(flow, cx).expect("the private key's row");
    assert!(!drawn.is_empty());
    drawn.chars().all(|c| c == '\u{2022}')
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

/// Invariant: The node card draws the private key masked until the device check answers its drawn Show's own ask; another gate's answer shows nothing, the answer after the Devices sheet's hide shows it, and Show again hides it, asking nothing.
/// Regression: Show puts the private key on screen without the device check, any gate's answer shows it, or the Devices sheet's hide dropped the ask so a second Show was needed.
/// Owner: app
#[test]
fn the_private_key_shows_only_once_the_device_check_clears_it() {
    with_key(TestView::device(), |cx, fp| {
        let mut flow = LightningFlow::new();
        let _ = flow.own(LightningOwn::Pick(NodeSource::Key(fp)), cx);
        assert!(masked(&flow, cx));
        let gate = show_asked(&mut flow, cx);
        answer(&mut flow, Gate::app(gate.get() + 1), cx);
        assert!(masked(&flow, cx) && !flow.holds_private());
        // The Devices sheet the ask brings up hides the page before the answer comes.
        let _ = StepFlow::notice(&mut flow, &Notice::Hide, cx);
        assert!(masked(&flow, cx));
        answer(&mut flow, gate, cx);
        assert!(!masked(&flow, cx) && flow.shown());
        let hide = drawn_show(&flow, cx);
        assert!(faraday_app_test::seen(flow.own(hide, cx)).outs.is_empty());
        assert!(masked(&flow, cx) && !flow.holds_private());
    });
}

/// A way the private key leaves the screen, by name.
type Way<'a> = (&'a str, &'a dyn Fn(&mut LightningFlow));

/// Invariant: A private key on show goes, its hex with it, at a hide, Back, the page left and a node picked again, and the node opened after is masked; an ask out when the page is left or a node picked again opens nothing late.
/// Regression: The private key is still shown when the page is opened again, or a late answer shows it on a page the person had left.
/// Owner: app
#[test]
fn a_private_key_on_show_is_masked_when_the_node_is_opened_again() {
    with_key(TestView::device(), |cx, fp| {
        let pick = |flow: &mut LightningFlow| {
            let _ = flow.own(LightningOwn::Pick(NodeSource::Key(fp)), cx);
        };
        let left = |flow: &mut LightningFlow| {
            let _ = faraday_app_test::left(flow, cx);
        };
        let ways: [Way<'_>; 5] = [
            ("the hide notice", &|flow| {
                let _ = StepFlow::notice(flow, &Notice::Hide, cx);
            }),
            ("a hide", &AtLock::hide),
            ("Back", &|flow| {
                let _ = flow.back();
            }),
            ("the page left", &left),
            ("a node picked again", &pick),
        ];
        for (way, off) in ways {
            let mut flow = LightningFlow::new();
            pick(&mut flow);
            let gate = show_asked(&mut flow, cx);
            answer(&mut flow, gate, cx);
            assert!(!masked(&flow, cx) && flow.holds_private());
            off(&mut flow);
            assert!(!flow.holds_private(), "{way}");
            assert!(flow.open(LightningStep::Node));
            assert!(masked(&flow, cx), "{way}");
        }
        for (way, off) in [
            ("the page left", &left as &dyn Fn(&mut LightningFlow)),
            ("a node picked again", &pick),
        ] {
            let mut flow = LightningFlow::new();
            pick(&mut flow);
            let gate = show_asked(&mut flow, cx);
            off(&mut flow);
            answer(&mut flow, gate, cx);
            assert!(masked(&flow, cx) && !flow.holds_private(), "late: {way}");
        }
    });
}

/// Invariant: In Practice a node's private key is not shown, saved into a vault or written to a file.
/// Regression: Practice shows a private key, or lets one be kept as though it were a real node's.
/// Owner: app
#[test]
fn practice_refuses_to_show_or_keep_a_private_key() {
    with_key(TestView::demo(), |cx, fp| {
        let mut flow = LightningFlow::new();
        let _ = flow.own(LightningOwn::Pick(NodeSource::Key(fp)), cx);
        assert!(flow.node().is_some());
        for (press, refusal) in [
            (LightningOwn::Show, LightningRefusal::Practice),
            (LightningOwn::Save, LightningRefusal::PracticeKeep),
            (LightningOwn::Out, LightningRefusal::PracticeKeep),
        ] {
            assert_eq!(flow.refuses(&press, &cx.view), Some(refusal));
        }
    });
}

/// Invariant: A lock empties the node key and takes its private key off the screen; nothing is held after it.
/// Regression: A node key or its private key is still held or shown after a lock.
/// Owner: app
#[test]
fn a_lock_empties_the_node_and_its_private_key() {
    with_key(TestView::device(), |cx, fp| {
        let mut state = State {
            page: Page::Lightning,
            lightning: <LightningFlow as Feature>::start(&mut Carried::empty(), cx).0,
            invoice: <InvoiceFlow as Feature>::start(&mut Carried::empty(), cx).0,
        };
        let _ = route::<LightningFlow>(
            &mut state.lightning,
            FlowMsg::Own(LightningOwn::Pick(NodeSource::Key(fp))),
            cx,
        );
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
        assert_eq!(state.holds(), faraday_kernel::Holds::NONE);
    });
}

/// Invariant: With a stick in the way a character typed into the words or the passphrase goes nowhere.
/// Regression: Either field is made as a public one, and the words of a key are typed with a stick attached.
/// Owner: app
#[test]
fn a_stick_in_the_way_takes_no_typing_of_words_or_passphrase() {
    let view = TestView::device().with_stick_attached();
    let cx = view.ctx();
    let mut flow = LightningFlow::new();
    let _ = flow.own(LightningOwn::Pick(NodeSource::CoreLightning), &cx);
    let _ = flow.own(
        LightningOwn::Words(faraday_text_field::Msg::Key(Key::Char('a'))),
        &cx,
    );
    let _ = flow.own(
        LightningOwn::Pass(faraday_pass_field::Msg::Key(Key::Char('a'), By::Screen)),
        &cx,
    );
    assert!(flow.words().is_empty(), "no word typed");
    assert!(flow.pass().is_empty(), "no passphrase typed");
}

/// Invariant: Core Lightning's words and passphrase typed give the node its own test suite names for them, and words that are none are refused with a line and no node.
/// Regression: The passphrase typed is left out, so another wallet's node is shown as this one's, or wrong words give a node.
/// Owner: app
#[test]
fn core_lightnings_words_and_passphrase_typed_give_its_node() {
    let view = TestView::device_on(Network::Testnet);
    let cx = view.ctx();
    let mut flow = LightningFlow::new();
    let _ = flow.own(LightningOwn::Pick(NodeSource::CoreLightning), &cx);
    fill_words(&mut flow, "abandon abandon abandon", &cx);
    let _ = flow.own(LightningOwn::Read, &cx);
    assert!(flow.node().is_none());
    assert!(flow.error().is_some());
    assert_eq!(flow.at(), LightningStep::Words);
    fill_words(&mut flow, RITUAL, &cx);
    for c in "test_passphrase".chars() {
        let _ = flow.own(
            LightningOwn::Pass(faraday_pass_field::Msg::Key(Key::Char(c), By::Screen)),
            &cx,
        );
    }
    let _ = flow.own(LightningOwn::Read, &cx);
    assert_eq!(
        node_id(&flow).as_deref(),
        Some("039020371fb803cd4ce1e9a909b502d7b0a9e0f10cccc35c3e9be959c52d3ba6bd")
    );
    assert_eq!(flow.at(), LightningStep::Node);
}

const RITUAL: &str = "ritual idle hat sunny universe pluck key alpha wing cake have wedding";

fn fill_words(flow: &mut LightningFlow, words: &str, cx: &Ctx<'_>) {
    let _ = flow.own(
        LightningOwn::Words(faraday_text_field::Msg::Fill(
            faraday_text::secret::SecretText::of(words),
        )),
        cx,
    );
}

const SPANISH: &str = "ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco abierto";

/// Invariant: A loaded key whose words are Spanish gives its ldk-node key but no Core Lightning key: choosing it as Core Lightning's gives no node and says why.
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
    assert!(flow.error().is_some());
}

/// Invariant: Cancelling drops Core Lightning's typed words and the passphrase; leaving the page keeps both for the page shown again, until a lock.
/// Regression: A Cancel or a lock kept the words and the passphrase, or a leave dropped them, so the person coming back found the words gone.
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

/// Invariant: Words changed after they gave a node leave no node: the Node card opens again only once they are read again.
/// Regression: A node stays on the page, to be shown, saved or written out, under words that do not make it.
/// Owner: app
#[test]
fn words_changed_after_their_node_was_found_drop_it() {
    let view = TestView::device_on(Network::Testnet);
    let cx = view.ctx();
    let mut flow = LightningFlow::new();
    let _ = flow.own(LightningOwn::Pick(NodeSource::CoreLightning), &cx);
    fill_words(&mut flow, RITUAL, &cx);
    let _ = flow.own(LightningOwn::Read, &cx);
    let _ = flow.back();
    assert!(
        flow.open(LightningStep::Node),
        "unchanged, it is still there"
    );
    let _ = flow.back();
    let _ = flow.own(
        LightningOwn::Words(faraday_text_field::Msg::Key(Key::Backspace)),
        &cx,
    );
    assert!(flow.node().is_none());
    assert!(!flow.open(LightningStep::Node));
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
        assert!(!masked(&flow, cx), "the key shows");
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
