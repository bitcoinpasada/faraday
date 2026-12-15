//! Decode's rules: what is refused, when a fee is stated, where the amounts going in may come
//! from, what the typed field takes and what a lock wipes.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::bitcoin::{Amount, Transaction, TxOut};
use faraday_kernel::shared::{Changed, session};
use faraday_kernel::{AtLock, Ending, Feature, FlowMsg, Notice, StepFlow, WalletId};
use faraday_text::Text;
use faraday_text::secret::SecretText;

use faraday_organisms::content::Block;
use faraday_port::event::Key;
use faraday_present::{FlowPress, ShowFlow};
use faraday_text_field::Msg as FieldMsg;

use crate::model::{Row, Tone};
use crate::state::Shown;
use crate::tx::{self, AmountsFrom, Read, Refused, Source};
use crate::typed::{TYPED_MAX, Typed, Why};
use crate::{Decode, DecodeFlow, DecodeOwn, DecodePress, DecodeStep, Msg, Out, State};

mod on_the_pick;

/// The first transaction ever sent, as the hex of its bytes.
const TX: &str = "0100000001c997a5e56e104102fa209c6a852dd90660a20b2d9c352423edce25857fcd3704000000004847304402204e45e16932b8af514961a1d3a1a25fdf3f4f7732e9d624c6c61548ab5fb8cd410220181522ec8eca07de4860a4acdd12909d831cc56cbbac4622082221a8768d1d0901ffffffff0200ca9a3b00000000434104ae1a62fe09c5f51b13905f07f06b99a2f7159b2225f374cd378d71302fa28414e7aab37397f554a7df5f142c21c1b7303b8a0626f1baded5c72a704f7e6cd84cac00286bee0000000043410411db93e1dcdb8a016b49840f8c53bc1eb68a382e97b1482ecad7b148a6909a5cb2e0eaddfb84ccf9744464f82e160bfa9b8b64f9d4c03f999b8643f656b412a3ac00000000";

/// A PSBT of Bitcoin Core's bump tests: one input, its amount stated.
const PSBT: &str = include_str!("../../../../tools/vectors/psbt/bump-core-original.psbt");
const PSBT_ADDED: &str = include_str!("../../../../tools/vectors/psbt/bump-core-added.psbt");

fn psbt(text: &str) -> faraday_psbt::Psbt {
    match tx::read(test_compute(), text.as_bytes(), true) {
        Some(Read::Psbt(p)) => p,
        _ => panic!("the vector is a PSBT"),
    }
}

fn no_wallets(tx: &Transaction, prevouts: &[Option<TxOut>]) -> Result<tx::Decoded, Refused> {
    tx::decode(
        test_compute(),
        tx,
        prevouts,
        &[],
        faraday_bip::keys::Network::Mainnet,
        Source::Typed,
    )
}

fn paying(values: &[u64]) -> Transaction {
    let mut tx = psbt(PSBT).unsigned_tx().clone();
    tx.output = values
        .iter()
        .map(|&v| TxOut {
            value: Amount::from_sat(v),
            script_pubkey: tx.output[0].script_pubkey.clone(),
        })
        .collect();
    tx
}

/// Invariant: Outputs over the most money there is, one or in total, are refused without a panic or a wrapped sum.
/// Regression: An output total that overflowed a u64 panicked or showed a small fee (main 50cce374a).
/// Owner: app
#[test]
fn outputs_over_the_most_money_are_refused() {
    let max = Amount::MAX_MONEY.to_sat();
    assert!(matches!(
        no_wallets(&paying(&[max + 1]), &[]),
        Err(Refused::OutputsOverMaxMoney)
    ));
    assert!(matches!(
        no_wallets(&paying(&[max, max]), &[]),
        Err(Refused::OutputsOverMaxMoney)
    ));
    assert!(matches!(
        no_wallets(&paying(&[u64::MAX, u64::MAX]), &[]),
        Err(Refused::OutputsOverMaxMoney)
    ));
    assert!(no_wallets(&paying(&[max]), &[]).is_ok());
}

/// Invariant: Input amounts over the most money, one or in total, are refused.
/// Regression: Stated input amounts were summed unchecked and the total wrapped (main 50cce374a).
/// Owner: app
#[test]
fn inputs_over_the_most_money_are_refused() {
    let tx = paying(&[1]);
    let big = |sat| {
        Some(TxOut {
            value: Amount::from_sat(sat),
            script_pubkey: tx.output[0].script_pubkey.clone(),
        })
    };
    let max = Amount::MAX_MONEY.to_sat();
    assert!(matches!(
        no_wallets(&tx, &[big(max + 1)]),
        Err(Refused::InputsOverMaxMoney)
    ));
    let mut two = tx.clone();
    two.input.push(two.input[0].clone());
    assert!(matches!(
        no_wallets(&two, &[big(max), big(max)]),
        Err(Refused::InputsOverMaxMoney)
    ));
}

/// Invariant: A fee is stated only when every input's amount is stated and the inputs cover the outputs.
/// Regression: A fee was shown from the amounts that were stated while another input's was not, or as a wrapped difference.
/// Owner: app
#[test]
fn a_fee_is_stated_only_from_every_input_amount() {
    let p = psbt(PSBT);
    let tx = p.unsigned_tx().clone();
    let all = tx::prevouts_of(&p);
    assert!(all.iter().all(Option::is_some));
    let out: u64 = tx.output.iter().map(|o| o.value.to_sat()).sum();
    let paid_in = all[0].as_ref().map_or(0, |o| o.value.to_sat());
    assert_eq!(
        no_wallets(&tx, &all).map(|d| d.fee),
        Ok(Some(paid_in - out))
    );
    assert_eq!(no_wallets(&tx, &[None]).map(|d| d.fee), Ok(None));
    assert_eq!(no_wallets(&tx, &[]).map(|d| d.fee), Ok(None));
    // Inputs short of the outputs state no fee.
    let short = [Some(TxOut {
        value: Amount::from_sat(paid_in.min(out) - 1),
        script_pubkey: tx.output[0].script_pubkey.clone(),
    })];
    assert_eq!(no_wallets(&tx, &short).map(|d| d.fee), Ok(None));
    // One input's amount stated and covering the outputs, another's not: no fee.
    let mut two = tx.clone();
    two.input.push(two.input[0].clone());
    assert_eq!(
        no_wallets(&two, &[all[0].clone(), None]).map(|d| d.fee),
        Ok(None)
    );
}

/// Invariant: Amounts come only from a PSBT whose unsigned transaction is exactly this one, and PSBTs stating different amounts give none.
/// Regression: Another transaction's PSBT, or the first of two disagreeing ones, supplied the amounts (main a7742cd3b).
/// Owner: app
#[test]
fn amounts_come_only_from_the_same_unsigned_transaction() {
    let p = psbt(PSBT);
    let tx = p.unsigned_tx().clone();
    let name = Source::File(Text::of("a.psbt"));
    let (amounts, from) = tx::amounts_in(&tx, &[(name.clone(), &p)]);
    assert!(matches!(from, AmountsFrom::Psbt(Source::File(n)) if n.as_str() == "a.psbt"));
    assert!(amounts.iter().all(Option::is_some));
    // A PSBT of another transaction states nothing for this one.
    let other = psbt(PSBT_ADDED);
    assert!(!tx::same_unsigned(other.unsigned_tx(), &tx));
    let (amounts, from) = tx::amounts_in(&tx, &[(name.clone(), &other)]);
    assert!(amounts.is_empty() && matches!(from, AmountsFrom::None));
    // The same transaction stating another amount for its input.
    let mut changed = p.inner().clone();
    if let Some(u) = changed.inputs[0].witness_utxo.as_mut() {
        u.value += Amount::from_sat(1);
    }
    changed.inputs[0].non_witness_utxo = None;
    let changed = faraday_psbt::Psbt::from(changed);
    let (amounts, from) = tx::amounts_in(&tx, &[(name.clone(), &p), (name, &changed)]);
    assert!(amounts.is_empty() && matches!(from, AmountsFrom::Disagree));
}

/// BIP-375's own test vector: a version 2 PSBT that pays a silent payment address.
const PSBT_SILENT: &str = "cHNidP8B+wQCAAAAAQIEAgAAAAEEAQEBBQEBAQYBAAABDiAYpxdmOwurFLEqGncTI/8eQHndUy5d0T4o6hCBxwCYSgEPBAAAAAABAQqghgEAAAAAAAFSIgICyBe7dSGvw16pbzv7Jw5utQ3f+lVgYnuWH+wA8pllCL9HMEQCIHLzeIUvuENyYHLyUHbw53Vg7UwuBHFm7mpibHW/2znWAiAhKq5fCVdONB9YhvX/8y9XFuq5AwpKU3nmAWtqTULcJAEBAwQBAAAAIgYCyBe7dSGvw16pbzv7Jw5utQ3f+lVgYnuWH+wA8pllCL8IAAAAgAAAAAABEAT+////Ih0Cekh/wZ+3aYd7h0LW6hgRjzxOcrHqjG3mAqetSkHb4GghA+yk/xG3KOLg9gzmIilDpv9VudlfYnv5qZ0IS8hy1QpbIh4Cekh/wZ+3aYd7h0LW6hgRjzxOcrHqjG3mAqetSkHb4GhAihOzmFVF9yvW6JcUrrkJs+NUqEKpu4tWzQ7e0h34oZlZizEiikngvX6VzhBT98WyistUOmhwdgDjzomCLuMgIQABAwgYcwEAAAAAAAEEIlEgMm31D+Cge3rLcgcL6ztjLrmtFbppXMHlqmqgB7YUb9gBCUICekh/wZ+3aYd7h0LW6hgRjzxOcrHqjG3mAqetSkHb4GgDYeGx6d5eQssgB/fKVLng1X7ROTj61W0/GeV1E6j84DkA";

/// Invariant: A PSBT with a BIP-375 silent payment field is not decoded, in version 0 or version 2, in bytes or base64, and the same PSBT without the field is.
/// Regression: Decode took such a PSBT apart where every other reader of what the device takes in refuses it as "Not a PSBT or a transaction".
/// Owner: app
#[test]
fn a_psbt_with_a_silent_payment_field_is_not_decoded() {
    let c = test_compute();
    let v2 = faraday_psbt::v2::PsbtV2::parse_base64(c, PSBT_SILENT);
    let Ok(v2) = v2 else {
        panic!("BIP-375's vector parses as version 2");
    };
    assert!(v2.has_silent_fields());
    assert!(tx::read(c, PSBT_SILENT.as_bytes(), true).is_none());
    assert!(tx::read(c, &v2.to_bytes(), false).is_none());
    // A version 0 PSBT of Bitcoin Core's, with one BIP-375 field type among its unknown fields.
    let mut with = psbt(PSBT);
    assert!(tx::read(c, with.to_base64().as_bytes(), true).is_some());
    with.inner_mut().unknown.insert(
        faraday_bip::bitcoin::psbt::raw::Key {
            type_value: 0x07,
            key: vec![],
        },
        vec![0],
    );
    assert!(tx::read(c, with.to_base64().as_bytes(), true).is_none());
    assert!(tx::read(c, &with.to_bytes(), false).is_none());
}

fn typed_with(cx: &faraday_kernel::Ctx<'_>, text: &str) -> Typed {
    let mut t = Typed::new();
    t.apply(FieldMsg::Fill(SecretText::of(text)), cx);
    t
}

/// A key of the field, as the composite sends it.
fn key(state: &mut State, cx: &faraday_kernel::Ctx<'_>, key: Key) {
    let _ = Decode::update(state, Msg::key(key), cx);
}

type Fx = faraday_kernel::Effects<Msg, Out>;

/// A press on the flow's card.
fn press(state: &mut State, cx: &faraday_kernel::Ctx<'_>, p: DecodePress) -> Fx {
    Decode::update(state, Msg::from(FlowPress::Own(p)), cx)
}

/// One of the runner's own messages: the container's Continue, Back.
fn run(state: &mut State, cx: &faraday_kernel::Ctx<'_>, m: FlowMsg<DecodeStep, DecodeOwn>) -> Fx {
    Decode::update(state, Msg::Flow(m), cx)
}

fn pasted(state: &mut State, cx: &faraday_kernel::Ctx<'_>, text: &str) -> Fx {
    Decode::update(state, Msg::pasted(SecretText::of(text)), cx)
}

fn start(cx: &faraday_kernel::Ctx<'_>) -> State {
    Decode::start(&mut faraday_kernel::Carried::empty(), cx).0
}

/// The field's text and why it refused the last text, while it is open.
fn typed(state: &State) -> Option<&Typed> {
    state.flow().typed()
}

fn type_text(state: &mut State, cx: &faraday_kernel::Ctx<'_>, text: &str) {
    for ch in text.chars() {
        key(state, cx, Key::Char(ch));
    }
}

/// Invariant: The field holds no more than a megabyte; a paste over it or an empty one changes nothing and says why, and typing past it is refused with the same words.
/// Regression: A paste over the cap replaced the text, or the field grew without a bound, or a refused character gave no reason.
/// Owner: app
#[test]
fn the_field_holds_no_more_than_its_cap() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&cx);
    let _ = press(&mut state, &cx, DecodePress::TypeIt);
    let _ = pasted(&mut state, &cx, "abc");
    let at = |state: &State| {
        typed(state)
            .map(|t| (t.text().to_owned(), t.refused()))
            .unwrap_or_default()
    };
    let _ = pasted(&mut state, &cx, "");
    assert_eq!(at(&state), ("abc".to_owned(), Some(Why::PastedNothing)));
    let big = SecretText::of(&"a".repeat(TYPED_MAX + 1));
    let _ = Decode::update(&mut state, Msg::pasted(big), &cx);
    assert_eq!(at(&state), ("abc".to_owned(), Some(Why::TooLarge)));
    let full = SecretText::of(&"a".repeat(TYPED_MAX));
    let _ = Decode::update(&mut state, Msg::pasted(full), &cx);
    assert_eq!(at(&state).0.len(), TYPED_MAX);
    assert_eq!(at(&state).1, None);
    key(&mut state, &cx, Key::Char('b'));
    assert_eq!(at(&state), ("a".repeat(TYPED_MAX), Some(Why::TooLarge)));
    key(&mut state, &cx, Key::Backspace);
    key(&mut state, &cx, Key::Char('b'));
    assert!(at(&state).0.ends_with('b') && at(&state).1.is_none());
}

/// Invariant: The caret is moved with the arrow keys and a character typed there is put in the middle of the text, and Enter reads the text as Next does.
/// Regression: Typing only appended and backspaced at the end, so a mistyped character far back meant deleting everything after it, and Enter did nothing.
/// Owner: app
#[test]
fn a_character_is_mended_mid_text_and_enter_is_next() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&cx);
    let _ = press(&mut state, &cx, DecodePress::TypeIt);
    type_text(&mut state, &cx, "0100x00");
    key(&mut state, &cx, Key::Left);
    key(&mut state, &cx, Key::Left);
    key(&mut state, &cx, Key::Backspace);
    key(&mut state, &cx, Key::Char('0'));
    assert_eq!(typed(&state).map(Typed::text), Some("0100000"));
    // The head of a transaction put in front of what was pasted, then Enter.
    let mut state = start(&cx);
    let _ = press(&mut state, &cx, DecodePress::TypeIt);
    let _ = pasted(&mut state, &cx, &TX[2..]);
    key(&mut state, &cx, Key::Home);
    type_text(&mut state, &cx, "01");
    assert_eq!(typed(&state).map(Typed::text), Some(TX));
    assert!(state.flow().shown().is_none());
    key(&mut state, &cx, Key::Enter);
    assert!(state.flow().shown().is_some());
}

/// Invariant: A key or a fill typed into Decode's field is withheld from a log and a replay: the message never reads as public.
/// Regression: The field's message was a public variant, so the characters of a mistyped secret travelled as public.
/// Owner: app
#[test]
fn a_typed_key_is_never_public() {
    use faraday_kernel::Message;
    assert!(Msg::key(Key::Char('x')).public().is_none());
    assert!(Msg::pasted(SecretText::of("x")).public().is_none());
    let own = |m: DecodeOwn| FlowMsg::<DecodeStep, DecodeOwn>::Own(m);
    assert!(
        own(DecodeOwn::Field(FieldMsg::Key(Key::Char('x'))))
            .public()
            .is_none()
    );
    assert!(
        own(DecodeOwn::Scanned(SecretText::of("x")))
            .public()
            .is_none()
    );
    assert!(own(DecodeOwn::Clear).public().is_some());
}

/// What the field draws of the text: the Transaction card's field.
fn drawn(view: &TestView, state: &State) -> String {
    view.showing(|v, s| {
        let card = state.flow().card(v, s);
        let text = card.0.iter().find_map(|b| match b {
            Block::Field(f) => Some(f.text.as_str().to_owned()),
            _ => None,
        });
        text.unwrap_or_else(|| panic!("the field is on show"))
    })
}

/// Invariant: A long text in the field is drawn as the characters round the caret and never whole, and the window follows the caret; a short text is drawn whole.
/// Regression: The page handed the kit's field the whole text, up to a megabyte, to be measured on every frame.
/// Owner: app
#[test]
fn a_long_text_is_drawn_as_a_window_round_the_caret() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&cx);
    let _ = press(&mut state, &cx, DecodePress::TypeIt);
    type_text(&mut state, &cx, "abc");
    assert_eq!(drawn(&view, &state), "abc");
    let long = format!(
        "{}{}{}",
        "a".repeat(5000),
        "b".repeat(5000),
        "c".repeat(5000)
    );
    let _ = pasted(&mut state, &cx, &long);
    let at_end = drawn(&view, &state);
    assert!(at_end.len() < 1000 && at_end.ends_with("ccc") && !at_end.contains('a'));
    key(&mut state, &cx, Key::Home);
    let at_home = drawn(&view, &state);
    assert!(at_home.len() < 1000 && at_home.starts_with("aaa") && !at_home.contains('c'));
    assert_eq!(typed(&state).map(|t| t.text().len()), Some(long.len()));
    // The caret drawn is the part's: at Home it is the window's start, and the window starts at
    // the text's.
    let edit = |state: &State| typed(state).map(|t| t.drawn().1);
    let at_home = edit(&state).map(|e| (e.first, e.caret));
    assert_eq!(at_home, Some((0, Some(0))));
    key(&mut state, &cx, Key::End);
    let at_end = edit(&state);
    assert!(at_end.is_some_and(|e| e.first > 10_000 && e.caret.is_none()));
}

/// Invariant: Only a PSBT or a transaction is taken from the field, a transaction only as hex, and the text stays whether it is read or not.
/// Regression: Any text was decoded, or text that is no hex but whose bytes happen to be a transaction was, or the text was dropped when it was refused.
/// Owner: app
#[test]
fn the_field_takes_only_a_psbt_or_a_transaction() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut t = typed_with(&cx, "not a transaction");
    assert!(t.next(test_compute()).is_none());
    assert_eq!(t.refused(), Some(Why::NotATransaction));
    assert_eq!(t.text(), "not a transaction");
    assert!(matches!(
        typed_with(&cx, TX).next(test_compute()),
        Some(Read::Transaction(_))
    ));
    assert!(matches!(
        typed_with(&cx, PSBT.trim()).next(test_compute()),
        Some(Read::Psbt(_))
    ));
    // Hex pasted from a web page with a no-break space at its end is still hex.
    assert!(matches!(
        typed_with(&cx, &format!("{TX}\u{a0}")).next(test_compute()),
        Some(Read::Transaction(_))
    ));
    // A transaction whose bytes are all plain ASCII, typed as the characters themselves: not hex,
    // so not a transaction; as a file's bytes it is one.
    let mut ascii = vec![1, 0, 0, 0, 1];
    ascii.extend([b'A'; 32]);
    ascii.extend([0, 0, 0, 0, 0, 0x7f, 0x7f, 0x7f, 0x7f, 1]);
    ascii.extend([1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert!(ascii.is_ascii() && faraday_psbt::transaction::decode(&ascii).is_some());
    assert!(tx::read(test_compute(), &ascii, true).is_none());
    assert!(tx::read(test_compute(), &ascii, false).is_some());
}

/// Invariant: A transaction typed and read is on show, and a lock leaves neither the text nor the result.
/// Regression: A lock left the typed text, or the transaction read from it, in the app's state.
/// Owner: app
#[test]
fn a_lock_wipes_the_typed_text_and_the_result() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&cx);
    let _ = press(&mut state, &cx, DecodePress::TypeIt);
    type_text(&mut state, &cx, TX);
    assert!(state.holds().typed);
    let _ = run(&mut state, &cx, FlowMsg::Forward);
    assert!(state.flow().shown().is_some() && state.flow().at() == DecodeStep::Result);
    assert!(state.holds().typed);
    state.at_lock();
    assert!(typed(&state).is_none() && state.flow().shown().is_none());
    let h = state.holds();
    assert!(!h.typed && !h.session && !h.kept);
}

/// Invariant: Text that is no transaction gives a note and no result; leaving the pages keeps the field until a lock.
/// Regression: A refused text opened an empty result, or the field was gone on return or outlived a lock.
/// Owner: app
#[test]
fn a_refused_text_gives_a_note_and_leaving_keeps_the_field() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&cx);
    let _ = press(&mut state, &cx, DecodePress::TypeIt);
    let _ = pasted(&mut state, &cx, "xyz");
    let said = seen(run(&mut state, &cx, FlowMsg::Forward));
    assert_eq!(said.notes.len(), 1);
    assert!(state.flow().shown().is_none());
    let _ = Decode::notice(&mut state, &Notice::Left, &cx);
    assert!(typed(&state).is_some());
    faraday_kernel::AtLock::at_lock(&mut state);
    assert!(typed(&state).is_none());
}

/// What the page draws for a transaction taken apart, held outside the frame.
struct Looked {
    source: Text,
    facts: Vec<(&'static str, Text, bool)>,
    inputs: Vec<Row>,
    outputs: Vec<Row>,
    hex: Option<Text>,
}

fn row(r: &Row) -> Row {
    Row {
        head: r.head.duplicate(),
        under: r.under.duplicate(),
        amount: r.amount.as_ref().map(Text::duplicate),
        whose: r.whose.as_ref().map(|(t, tone)| (t.duplicate(), *tone)),
        whole: r.whole,
    }
}

/// The transaction on show and drawn: what the Result card draws, for `flow`.
fn apart(view: &TestView, flow: &DecodeFlow) -> Looked {
    let Some(on) = flow.shown() else {
        panic!("a transaction is on show")
    };
    view.showing(|v, s| {
        let a = crate::present::result(s, v, on);
        Looked {
            source: a.source.duplicate(),
            facts: a
                .facts
                .iter()
                .map(|(l, v, m)| (*l, v.duplicate(), *m))
                .collect(),
            inputs: a.inputs.iter().map(row).collect(),
            outputs: a.outputs.iter().map(row).collect(),
            hex: a.hex.map(Text::duplicate),
        }
    })
}

/// Invariant: A transaction typed and read is drawn with its id, its one input and two outputs, no fee (a finished transaction states no amounts) and each sequence in words.
/// Regression: The page drew the input's sequence as bare hex, or a fee for a transaction that states no amounts.
/// Owner: app
#[test]
fn a_typed_transaction_is_drawn_with_its_id_inputs_outputs_and_sequence() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&cx);
    let _ = press(&mut state, &cx, DecodePress::TypeIt);
    let _ = pasted(&mut state, &cx, TX);
    let _ = run(&mut state, &cx, FlowMsg::Forward);
    let a = apart(&view, state.flow());
    let id: String = a.facts[0].1.as_str().split(' ').collect();
    assert_eq!(
        id,
        "f4184fc596403b9d638783cf57adfe4c75c605f6356fbc91338530e9831e9e16"
    );
    assert_eq!((a.inputs.len(), a.outputs.len()), (1, 2));
    assert!(
        a.inputs[0]
            .under
            .as_str()
            .starts_with("Sequence 0xffffffff · final")
    );
    let fee = a.facts.iter().find(|f| f.0 == "Fee").map(|f| f.1.as_str());
    assert_eq!(fee, Some("Not stated: the amounts going in are not here"));
    assert!(a.hex.is_none());
    let _ = press(&mut state, &cx, DecodePress::Hex);
    assert!(apart(&view, state.flow()).hex.is_some());
}

/// Invariant: A sequence that opts in to replace-by-fee is drawn in words, and the hex under Show the hex is the transaction's own bytes.
/// Regression: A sequence of 0xfffffffd was drawn as the fixed text of another case, or the hex was cut or reordered.
/// Owner: app
#[test]
fn a_sequence_of_replace_by_fee_is_worded_and_the_hex_is_whole() {
    let view = TestView::device().with_selftest_passed();
    let mut tx = paying(&[1000]);
    tx.input[0].sequence = faraday_bip::bitcoin::Sequence(0xffff_fffd);
    let decoded = match no_wallets(&tx, &[]) {
        Ok(d) => d,
        Err(_) => panic!("the transaction decodes"),
    };
    let mut flow = DecodeFlow::new();
    flow.show(Shown::new(decoded));
    flow.toggle_hex();
    let a = apart(&view, &flow);
    assert!(
        a.inputs[0]
            .under
            .as_str()
            .starts_with("Sequence 0xfffffffd · replace-by-fee")
    );
    let hex: String = a
        .hex
        .as_ref()
        .map_or(String::new(), |h| h.as_str().split(' ').collect());
    assert_eq!(
        hex,
        faraday_bip::bitcoin::consensus::encode::serialize_hex(&tx)
    );
}

/// Decodes `tx` as a typed one, with `prevouts` as the amounts going in.
fn on_show(tx: &Transaction, prevouts: &[Option<TxOut>]) -> DecodeFlow {
    let decoded = match no_wallets(tx, prevouts) {
        Ok(d) => d,
        Err(_) => panic!("the transaction decodes"),
    };
    shown_of(decoded)
}

fn shown_of(decoded: tx::Decoded) -> DecodeFlow {
    let mut flow = DecodeFlow::new();
    flow.show(Shown::new(decoded));
    flow
}

fn fact<'a>(a: &'a Looked, label: &str) -> &'a str {
    a.facts
        .iter()
        .find(|f| f.0 == label)
        .map_or("", |f| f.1.as_str())
}

/// Invariant: A locktime is worded as none, a block height or a Unix time, by which side of 500,000,000 it is on.
/// Regression: A locktime was drawn as a bare number, or a height was worded as a time.
/// Owner: app
#[test]
fn a_locktime_is_worded_as_a_height_or_a_time() {
    let view = TestView::device().with_selftest_passed();
    let at = |n: u32| {
        let mut tx = paying(&[1000]);
        tx.lock_time = faraday_bip::bitcoin::absolute::LockTime::from_consensus(n);
        fact(&apart(&view, &on_show(&tx, &[])), "Locktime").to_owned()
    };
    assert_eq!(at(0), "0 · none");
    assert_eq!(at(840_000), "840000 · block height");
    assert_eq!(at(1_700_000_000), "1700000000 · Unix time");
}

/// Invariant: Amounts are drawn in bitcoin with eight places, as every other screen draws them: an input's where the source states it and each output's, and the fee in sat and sat per vbyte.
/// Regression: An amount was drawn in sats under a BTC label, an input's amount was left off, or 60 000 sat read "0.0006 BTC" (a float's shortest form) where the rest of the product reads "0.00060000".
/// Owner: app
#[test]
fn amounts_are_drawn_in_bitcoin() {
    let view = TestView::device().with_selftest_passed();
    let tx = paying(&[100_000_000, 60_000]);
    let spent = TxOut {
        value: Amount::from_sat(100_061_000),
        script_pubkey: tx.output[0].script_pubkey.clone(),
    };
    let a = apart(&view, &on_show(&tx, &[Some(spent)]));
    assert_eq!(
        a.inputs[0].amount.as_ref().map(Text::as_str),
        Some("1.00061000 BTC")
    );
    let outs: Vec<_> = a
        .outputs
        .iter()
        .map(|o| o.amount.as_ref().map(Text::as_str))
        .collect();
    assert_eq!(outs, [Some("1.00000000 BTC"), Some("0.00060000 BTC")]);
    assert!(fact(&a, "Fee").starts_with("1000 sat · "));
}

/// Invariant: An output of a loaded wallet's own is worded and toned as back to it, and one to any other address as a payment away, in a line of its own under the row.
/// Regression: An output's whose-line was dropped or toned the other way, so a payment away read as change.
/// Owner: app
#[test]
fn an_output_is_toned_by_whose_it_is() {
    let view = TestView::device().with_selftest_passed();
    let tx = paying(&[1000, 2000]);
    let mut decoded = match no_wallets(&tx, &[]) {
        Ok(d) => d,
        Err(_) => panic!("the transaction decodes"),
    };
    decoded.outputs[0].ours = Some(tx::Ours {
        wallet: WalletId::minted(0),
        change: true,
        index: 4,
    });
    let a = apart(&view, &shown_of(decoded));
    let tone = |i: usize| a.outputs[i].whose.as_ref().map(|w| w.1);
    assert!(tone(0) == Some(Tone::Ours) && tone(1) == Some(Tone::Away));
    let words = |i: usize| {
        a.outputs[i]
            .whose
            .as_ref()
            .map_or("", |w| w.0.as_str())
            .to_owned()
    };
    assert!(
        words(0).starts_with("Change") && words(0).ends_with("/4"),
        "{}",
        words(0)
    );
    assert!(words(1).starts_with("Pays out"), "{}", words(1));
}

/// Invariant: An address of a loaded wallet is found as that wallet's, with whether it is change and its index, and an address of no loaded wallet is found as nobody's.
/// Regression: An output back to the wallet was marked as a payment away, or change was taken for a receive address.
/// Owner: app
#[test]
fn an_address_of_a_loaded_wallet_is_found_with_its_chain_and_index() {
    use faraday_bip::keys::Network;
    use faraday_kernel::session::{WalletSource, WalletView};
    let c = test_compute();
    let kits = faraday_testkit::kits();
    let policy = |id: &str| {
        let kit = kits.iter().find(|k| k.id == id).expect("a test wallet");
        faraday_bip::policy::WalletPolicy::parse_any(c, &kit.descriptor).expect("a descriptor")
    };
    let view = |n: u32, id: &str| WalletView {
        id: WalletId::minted(n),
        name: Text::of(id),
        policy: policy(id),
        source: WalletSource::Made,
        checked: true,
        network: Network::Testnet,
    };
    let loaded = [view(0, "spending")];
    let change_3 = policy("spending")
        .address_at(c, Network::Testnet, true, 3)
        .expect("an address");
    let found = tx::ours_of(c, &loaded, Network::Testnet, &change_3).expect("ours");
    assert_eq!(
        (found.wallet, found.change, found.index),
        (WalletId::minted(0), true, 3)
    );
    let receive_0 = policy("spending")
        .address_at(c, Network::Testnet, false, 0)
        .expect("an address");
    let found = tx::ours_of(c, &loaded, Network::Testnet, &receive_0).expect("ours");
    assert_eq!((found.change, found.index), (false, 0));
    let other = policy("savings")
        .address_at(c, Network::Testnet, false, 0)
        .expect("an address");
    assert!(tx::ours_of(c, &loaded, Network::Testnet, &other).is_none());
}

/// Invariant: An output whose script has no address (a pay-to-key, an OP_RETURN) is drawn with the hex of its script as its headline, never blank.
/// Regression: Such an output was drawn with an empty headline, so the person could not see what it pays.
/// Owner: app
#[test]
fn an_output_with_no_address_shows_its_script() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&cx);
    let _ = press(&mut state, &cx, DecodePress::TypeIt);
    let _ = pasted(&mut state, &cx, TX);
    let _ = run(&mut state, &cx, FlowMsg::Forward);
    let a = apart(&view, state.flow());
    for o in &a.outputs {
        assert!(o.head.as_str().starts_with("4104") && o.head.as_str().ends_with("ac"));
        assert_eq!(o.head.as_str().len(), 2 * 67);
    }
    // An OP_RETURN's data is its script's hex too.
    let mut tx = paying(&[0]);
    tx.output[0].script_pubkey =
        faraday_bip::bitcoin::ScriptBuf::from_bytes(vec![0x6a, 0x02, 0xab, 0xcd]);
    let flow = on_show(&tx, &[]);
    assert_eq!(apart(&view, &flow).outputs[0].head.as_str(), "6a02abcd");
}

/// Invariant: What each output pays is looked up again when the session's wallets change: an output once marked as back to a wallet is a payment away when that wallet is gone.
/// Regression: The whose line was worked out once at decode and went stale when a wallet was loaded or dropped.
/// Owner: app
#[test]
fn the_whose_lines_follow_the_wallets() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let tx = paying(&[1000]);
    let mut decoded = match no_wallets(&tx, &[]) {
        Ok(d) => d,
        Err(_) => panic!("the transaction decodes"),
    };
    decoded.outputs[0].ours = Some(tx::Ours {
        wallet: WalletId::minted(0),
        change: false,
        index: 0,
    });
    let mut flow = shown_of(decoded);
    let tone = |flow: &DecodeFlow| apart(&view, flow).outputs[0].whose.as_ref().map(|w| w.1);
    assert!(tone(&flow) == Some(Tone::Ours));
    let gone = Changed::Session(session::Changed::WalletGone(WalletId::minted(0)));
    let _ = StepFlow::notice(&mut flow, &Notice::Shared(&gone), &cx);
    assert!(tone(&flow) == Some(Tone::Away));
}

/// Invariant: Another from a transaction taken apart returns to the field with the text kept, to be mended, and the transaction is gone.
/// Regression: The result had no way back to the field, so mending a mistyped transaction meant leaving Decode and typing it all again.
/// Owner: app
#[test]
fn another_returns_to_the_field_with_the_text_kept() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&cx);
    let _ = press(&mut state, &cx, DecodePress::TypeIt);
    let _ = pasted(&mut state, &cx, TX);
    let _ = run(&mut state, &cx, FlowMsg::Forward);
    assert!(state.flow().shown().is_some());
    let fx = seen(press(&mut state, &cx, DecodePress::Another));
    assert!(fx.outs.is_empty() && state.flow().shown().is_none());
    assert_eq!(typed(&state).map(Typed::text), Some(TX));
}

/// Invariant: Back from the result steps to the Transaction card with the transaction kept as its answer and the result still open from Your choices; Back from the Transaction card leaves the flow, and Done from the result ends it with nothing kept.
/// Regression: Back from the result dropped the transaction, or left Decode for another page, or Done left the result behind to come back on the next visit.
/// Owner: app
#[test]
fn back_steps_to_the_transaction_and_done_ends_the_flow() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&cx);
    let _ = Decode::update(&mut state, Msg::scanned(SecretText::of(TX)), &cx);
    assert_eq!(state.flow().at(), DecodeStep::Result);
    let fx = seen(run(&mut state, &cx, FlowMsg::Back));
    assert!(fx.outs.is_empty());
    assert_eq!(state.flow().at(), DecodeStep::Transaction);
    assert!(matches!(
        state.flow().answer(DecodeStep::Transaction),
        Some(Source::Scanned)
    ));
    let _ = run(&mut state, &cx, FlowMsg::Open(DecodeStep::Result));
    assert_eq!(state.flow().at(), DecodeStep::Result);
    let fx = seen(run(&mut state, &cx, FlowMsg::Forward));
    assert!(matches!(fx.outs.as_slice(), [Out::Leave(Ending::Finished)]));
    assert!(state.flow().shown().is_none() && !state.flow().begun());
    // From the Transaction card, Back leaves.
    let fx = seen(run(&mut state, &cx, FlowMsg::Back));
    assert!(matches!(fx.outs.as_slice(), [Out::Leave(Ending::Left)]));
}

/// Invariant: Decode left before its end stays a flow in progress: the transaction on show is kept, on the card it was on, and so is the typed text.
/// Regression: Leaving the page dropped the result or the typed text, so a person who looked away had to choose the transaction again.
/// Owner: app
#[test]
fn a_transaction_on_show_stays_when_decode_is_left() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&cx);
    let _ = press(&mut state, &cx, DecodePress::TypeIt);
    let _ = pasted(&mut state, &cx, TX);
    let _ = run(&mut state, &cx, FlowMsg::Forward);
    assert!(typed(&state).is_some() && state.flow().begun());
    let _ = Decode::notice(&mut state, &Notice::Left, &cx);
    assert!(typed(&state).is_some());
    assert!(state.flow().shown().is_some() && state.flow().begun());
    assert_eq!(state.flow().at(), DecodeStep::Result);
}

/// Invariant: A scan's answer is read as the typed text is, and labelled as scanned: a transaction in it is taken apart, one that is none is refused with a note, and an answer that is too large is refused as too large without reading the old text.
/// Regression: The scan's answer never reached Decode, was labelled "Typed text", or a refused answer read the text that was there before and showed that transaction.
/// Owner: app
#[test]
fn a_scan_answer_is_decoded_as_scanned_text() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&cx);
    let _ = Decode::update(&mut state, Msg::scanned(SecretText::of(TX)), &cx);
    assert!(state.flow().shown().is_some());
    let a = apart(&view, state.flow());
    assert_eq!(a.source.as_str(), "Scanned");
    let mut state = start(&cx);
    let fx = seen(Decode::update(
        &mut state,
        Msg::scanned(SecretText::of("xyz")),
        &cx,
    ));
    assert_eq!(fx.notes.len(), 1);
    assert!(state.flow().shown().is_none() && typed(&state).is_some());
    // Over the cap: the text typed before is not read, and the field says why.
    let mut state = start(&cx);
    let _ = press(&mut state, &cx, DecodePress::TypeIt);
    let _ = pasted(&mut state, &cx, TX);
    let big = SecretText::of(&"a".repeat(TYPED_MAX + 1));
    let fx = seen(Decode::update(&mut state, Msg::scanned(big), &cx));
    assert_eq!(fx.notes.len(), 1);
    assert!(state.flow().shown().is_none());
    assert_eq!(typed(&state).and_then(Typed::refused), Some(Why::TooLarge));
}

/// Invariant: A held file that the session no longer has is said to be gone and is not decoded or labelled as typed text.
/// Regression: A file that could not be found when its bytes arrived was decoded as "Typed text", and a file the session could not give said "Not a PSBT or a transaction".
/// Owner: app
#[test]
fn a_gone_file_says_it_is_gone() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&cx);
    let id = faraday_kernel::FileId::minted(0);
    let bytes = faraday_crypto::Secret::new(TX.as_bytes().to_vec());
    let taken = DecodeOwn::Taken(id, Ok(bytes));
    let fx = seen(run(&mut state, &cx, FlowMsg::Own(taken)));
    assert_eq!(fx.notes.len(), 1);
    assert!(state.flow().shown().is_none());
    // The note is the one for a file that is gone, not for a file that is no transaction.
    assert!(matches!(
        crate::update::taken(&cx, id, TX.as_bytes()),
        Err(crate::Said::NoSuchFile)
    ));
}

/// Invariant: With no transaction held, the Transaction card says so over its ways in: Scan, the filled one, Open Files and Type it; Open Files asks for the Files page and Scan for a scan of a PSBT.
/// Regression: A tool with no file showed a bare line with no way to bring a file in, or Open Files went nowhere.
/// Owner: app
#[test]
fn with_nothing_held_the_card_offers_its_ways_in() {
    use faraday_organisms::Style;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&cx);
    let ways = view.showing(|v, s| {
        let card = state.flow().card(v, s);
        let mut line = None;
        let mut ways = Vec::new();
        for b in &card.0 {
            if let Block::List { empty, .. } = b {
                line = Some(empty.line.as_str().to_owned());
                ways.extend(
                    empty
                        .ways
                        .iter()
                        .map(|b| (b.label.as_str().to_owned(), b.style)),
                );
            }
        }
        (line, ways)
    });
    assert!(ways.0.is_some());
    let labels: Vec<&str> = ways.1.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(labels, ["Scan", "Open Files", "Type it"]);
    assert!(ways.1[0].1 == Style::Filled && ways.1[1].1 == Style::Outlined);
    let fx = seen(press(&mut state, &cx, DecodePress::Files));
    assert!(matches!(fx.outs.as_slice(), [Out::Files]));
    let fx = seen(press(&mut state, &cx, DecodePress::Scan));
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Scan(faraday_kernel::ScanFor::Psbt)]
    ));
}

/// Sample Spending's unsigned spend as sent to Bitcoin Core, and Core's return with its signature.
const SIGNER_SENT: &str = include_str!("../../../../tools/vectors/psbt/signer-core-sent.psbt");
const SIGNER_SIGNED: &str = include_str!("../../../../tools/vectors/psbt/signer-core-signed.psbt");

/// The inspections counted since the last `forget_counts`: Check a signer makes one per side.
fn inspections() -> usize {
    faraday_app_test::counted()
        .iter()
        .filter(|w| **w == faraday_crypto::work::Work::PsbtInspect)
        .count()
}

/// Invariant: In Check a signer only the second card's answer is costly: opening the page and asking for the first card work nothing out, taking the first file and asking for the second card inspect nothing, and the result is made by the second answer alone.
/// Regression: The check was made at each press of the compare (a scan asked, a first file taken), so the Pi ground through two inspections before the second file was even in.
/// Owner: app
#[test]
fn check_a_signers_first_card_works_no_inspection_out() {
    use crate::{SignerOwn, Slot};
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&cx);
    let signer = |state: &mut State, own: SignerOwn| {
        let _ = Decode::update(state, Msg::Signer(faraday_kernel::FlowMsg::Own(own)), &cx);
    };
    faraday_app_test::forget_counts();
    signer(&mut state, SignerOwn::Open);
    signer(&mut state, SignerOwn::Scan(Slot::Sent));
    assert_eq!(
        faraday_app_test::counted(),
        [],
        "opening and asking work nothing out"
    );
    signer(
        &mut state,
        SignerOwn::Scanned(SecretText::of(SIGNER_SENT.trim())),
    );
    signer(&mut state, SignerOwn::Scan(Slot::Returned));
    assert_eq!(inspections(), 0, "the first card makes no result");
    signer(
        &mut state,
        SignerOwn::Scanned(SecretText::of(SIGNER_SIGNED.trim())),
    );
    assert_eq!(inspections(), 4, "the second card's answer makes it");
}

/// Invariant: Check a signer's Result is made once, by the answer that completes the second card (the comparison's and the check's inspection of each side), and drawing it again reads what was made: no costly work (SIGNER-CHECK §8.2).
/// Regression: The page worked the check out again on every frame, or the result was made twice for one answer.
/// Owner: app
#[test]
fn check_a_signers_result_is_made_once_and_drawing_does_no_costly_work() {
    use crate::{SignerOwn, Slot};
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&cx);
    let signer = |state: &mut State, own: SignerOwn| {
        let _ = Decode::update(state, Msg::Signer(faraday_kernel::FlowMsg::Own(own)), &cx);
    };
    signer(&mut state, SignerOwn::Open);
    signer(&mut state, SignerOwn::Scan(Slot::Sent));
    signer(
        &mut state,
        SignerOwn::Scanned(SecretText::of(SIGNER_SENT.trim())),
    );
    signer(&mut state, SignerOwn::Scan(Slot::Returned));
    faraday_app_test::forget_counts();
    signer(
        &mut state,
        SignerOwn::Scanned(SecretText::of(SIGNER_SIGNED.trim())),
    );
    // One result: the comparison's inspection of each side and the signer's check's own of each
    // (counted on this pair: four).
    assert_eq!(inspections(), 4, "the answer makes the result once");
    faraday_app_test::forget_counts();
    for _ in 0..3 {
        view.showing(|v, s| {
            let _ = Decode::present_signer(&state, v, s);
        });
    }
    assert!(
        faraday_app_test::counted().is_empty(),
        "drawing worked something out: {:?}",
        faraday_app_test::counted()
    );
}
