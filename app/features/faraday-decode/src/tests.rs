//! Decode's rules: what is refused, when a fee is stated, where the amounts going in may come
//! from, what the typed field takes and what a lock wipes.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::bitcoin::{Amount, Transaction, TxOut};
use faraday_kernel::shared::{Changed, session};
use faraday_kernel::{AtLock, Ending, Feature, FlowMsg, Notice, StepFlow};
use faraday_strings::{EN, fill};
use faraday_text::Text;
use faraday_text::secret::SecretText;

use faraday_port::event::Key;
use faraday_present::FlowPress;
use faraday_text_field::Msg as FieldMsg;

use crate::model::{Row, Tone};
use crate::state::Shown;
use crate::tx::{self, AmountsFrom, Read, Refused, Source};
use crate::typed::{TYPED_MAX, Typed, Why};
use crate::{Decode, DecodeFlow, DecodeOwn, DecodePress, DecodeStep, Msg, Out, State};

mod hostile;
mod on_the_pick;
mod signer_answer;
mod signer_pairs;

/// A key typed in Type it's field, as its route brings it.
fn field_key(key: Key) -> Msg {
    Msg::Flow(FlowMsg::Own(DecodeOwn::Field(
        faraday_text_field::Msg::Key(key),
    )))
}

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

/// Invariant: Outputs that come to more than the most money there is are refused, also where their sum passes a u64, and ones that come to exactly that are not.
/// Regression: An output total that overflowed a u64 panicked or showed a small fee (main 50cce374a).
/// Owner: app
#[test]
fn outputs_over_the_most_money_are_refused() {
    let max = Amount::MAX_MONEY.to_sat();
    assert!(matches!(
        no_wallets(&paying(&[max, 1]), &[]),
        Err(Refused::OutputsOverMaxMoney)
    ));
    assert!(matches!(
        no_wallets(&paying(&[u64::MAX, u64::MAX]), &[]),
        Err(Refused::OutputsOverMaxMoney)
    ));
    assert!(no_wallets(&paying(&[max]), &[]).is_ok());
}

/// Invariant: Input amounts that come to more than the most money there is are refused, as the inputs'.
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
    let mut two = tx.clone();
    two.input.push(two.input[0].clone());
    assert!(matches!(
        no_wallets(&two, &[big(max), big(1)]),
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

/// Invariant: A version 0 PSBT with a BIP-375 silent payment field among its unknown fields is not decoded, in bytes or base64, and the same PSBT without the field is.
/// Regression: Decode took such a PSBT apart where every other reader of what the device takes in refuses it as "Not a PSBT or a transaction".
/// Owner: app
#[test]
fn a_psbt_with_a_silent_payment_field_is_not_decoded() {
    let c = test_compute();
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
    let _ = Decode::update(state, field_key(key), cx);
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

/// Invariant: Enter in the field reads the text as Next does.
/// Regression: Enter did nothing, so a typed transaction was read only by a press.
/// Owner: app
#[test]
fn enter_reads_the_text_as_next_does() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&cx);
    let _ = press(&mut state, &cx, DecodePress::TypeIt);
    let _ = pasted(&mut state, &cx, TX);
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
    assert!(field_key(Key::Char('x')).public().is_none());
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

/// Invariant: A transaction typed and read is drawn with its id, its one input and two outputs, and no fee (a finished transaction states no amounts).
/// Regression: The id was drawn with its bytes in the other order, or a fee for a transaction that states no amounts.
/// Owner: app
#[test]
fn a_typed_transaction_is_drawn_with_its_id_inputs_and_outputs() {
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
    assert_eq!(fact(&a, EN.decode_fee), EN.decode_fee_not_stated);
}

/// Invariant: Each input's sequence says what BIP 125 and BIP 68 give it: final, a locktime alone, replace-by-fee, or a relative lock by blocks or by time that opts in to replacement too.
/// Regression: A sequence was drawn as the text of another case: a relative lock whose disable bit is set read as a lock, or 0xfffffffe as replaceable.
/// Owner: app
#[test]
fn a_sequence_says_what_it_allows() {
    let view = TestView::device().with_selftest_passed();
    for (n, what) in [
        (0xffff_ffff, EN.decode_final),
        (0xffff_fffe, EN.decode_locktime_no_rbf),
        (0xffff_fffd, EN.decode_replace_by_fee),
        (0x8040_0001, EN.decode_replace_by_fee),
        (0x0000_0090, EN.decode_relative_block),
        (0x0040_0090, EN.decode_relative_time),
    ] {
        let mut tx = paying(&[1000]);
        tx.input[0].sequence = faraday_bip::bitcoin::Sequence(n);
        let a = apart(&view, &on_show(&tx, &[]));
        let said = fill(EN.decode_sequence_text, &[&format!("{n:08x}"), what]);
        let line = a.inputs[0].under.as_str();
        assert!(line.contains(&said), "{line}: {said}");
    }
}

/// Invariant: The hex under Show the hex is the transaction's own bytes, whole and in order.
/// Regression: The groups the hex is drawn in cut or drop its last characters.
/// Owner: app
#[test]
fn the_hex_shown_is_the_whole_transaction() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&cx);
    let _ = Decode::update(&mut state, Msg::scanned(SecretText::of(TX)), &cx);
    let _ = press(&mut state, &cx, DecodePress::Hex);
    let hex = apart(&view, state.flow()).hex.expect("the hex is shown");
    assert_eq!(hex.as_str().replace(' ', ""), TX);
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
        fact(&apart(&view, &on_show(&tx, &[])), EN.decode_locktime).to_owned()
    };
    assert_eq!(at(0), EN.decode_0_none);
    assert_eq!(
        at(499_999_999),
        fill(EN.decode_block_height, &["499999999"])
    );
    assert_eq!(at(500_000_000), fill(EN.decode_unix_time, &["500000000"]));
}

/// Invariant: Amounts are drawn in bitcoin with eight places, as every other screen draws them: an input's where the source states it and each output's.
/// Regression: An amount was drawn in sats under a BTC label, an input's amount was left off, or 60 000 sat read "0.0006 BTC" (a float's shortest form) where the rest of the product reads "0.00060000".
/// Owner: app
#[test]
fn amounts_are_drawn_in_bitcoin() {
    let view = TestView::device().with_selftest_passed();
    let btc = |n: &str| fill(EN.decode_btc, &[n]);
    let tx = paying(&[100_000_000, 60_000]);
    let spent = TxOut {
        value: Amount::from_sat(100_061_000),
        script_pubkey: tx.output[0].script_pubkey.clone(),
    };
    let a = apart(&view, &on_show(&tx, &[Some(spent)]));
    assert_eq!(
        a.inputs[0].amount.as_ref().map(Text::as_str),
        Some(btc("1.00061000").as_str())
    );
    let outs: Vec<_> = a
        .outputs
        .iter()
        .map(|o| o.amount.as_ref().map(Text::as_str))
        .collect();
    let want = ["1.00000000", "0.00060000"].map(btc);
    assert_eq!(outs, want.each_ref().map(|w| Some(w.as_str())));
}

/// Invariant: An output whose script has no address (an OP_RETURN) is drawn with the hex of its script as its headline, never blank.
/// Regression: Such an output was drawn with an empty headline, so the person could not see what it pays.
/// Owner: app
#[test]
fn an_output_with_no_address_shows_its_script() {
    let view = TestView::device().with_selftest_passed();
    let mut tx = paying(&[0]);
    tx.output[0].script_pubkey =
        faraday_bip::bitcoin::ScriptBuf::from_bytes(vec![0x6a, 0x02, 0xab, 0xcd]);
    let flow = on_show(&tx, &[]);
    assert_eq!(apart(&view, &flow).outputs[0].head.as_str(), "6a02abcd");
}

/// Invariant: An output that pays a loaded wallet, on its change chain or its receive one, is told as back to it, and any other as a payment away; what each pays is looked up again as a wallet comes or goes.
/// Regression: A payment away read as change, or the lines were worked out once and went stale when a wallet was loaded or dropped.
/// Owner: app
/// Slow (over 0.1 s): each wallet made derives its keys.
#[test]
fn an_output_is_told_by_the_wallets_loaded_now() {
    use faraday_bip::keys::Network;
    let c = test_compute();
    let kits = faraday_testkit::kits();
    let kit = |id: &str| kits.iter().find(|k| k.id == id).expect("a test wallet");
    let pays = |id: &str, change, index| {
        let policy = faraday_bip::policy::WalletPolicy::parse_any(c, &kit(id).descriptor);
        let policy = policy.expect("a descriptor");
        let script = policy.script_at(c, change, index);
        script.expect("the wallet's script")
    };
    let mut tx = paying(&[1000, 2000, 3000]);
    tx.output[0].script_pubkey = pays("spending", true, 3);
    tx.output[1].script_pubkey = pays("spending", false, 5);
    tx.output[2].script_pubkey = pays("savings", false, 0);

    let with = TestView::device_on(Network::Testnet).with_loaded_wallet(kit("spending").clone());
    let without = TestView::device_on(Network::Testnet);
    let told = |view: &TestView, flow: &DecodeFlow| {
        let rows = apart(view, flow).outputs;
        rows.into_iter()
            .map(|o| o.whose.map(|w| w.1 == Tone::Ours))
            .collect::<Vec<_>>()
    };
    let mut flow = on_show(&tx, &[]);
    assert_eq!(told(&without, &flow), [Some(false); 3]);
    let id = with.ctx().view.session.wallets()[0].id;
    let came = Changed::Session(session::Changed::WalletCame(id));
    let _ = StepFlow::notice(&mut flow, &Notice::Shared(&came), &with.ctx());
    assert_eq!(told(&with, &flow), [Some(true), Some(true), Some(false)]);
    let on = flow.shown().expect("on show");
    let ours = |n: usize| on.decoded.outputs[n].ours.map(|o| (o.change, o.index));
    assert_eq!((ours(0), ours(1)), (Some((true, 3)), Some((false, 5))));
    let gone = Changed::Session(session::Changed::WalletGone(id));
    let _ = StepFlow::notice(&mut flow, &Notice::Shared(&gone), &without.ctx());
    assert_eq!(told(&without, &flow), [Some(false); 3]);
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
    assert_eq!(a.source.as_str(), EN.decode_scanned_source);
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
    assert_eq!(typed(&state).map(Typed::text), Some(TX), "the text stays");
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

/// Invariant: Drawing Check a signer's Result reads what the answer made: no costly work (SIGNER-CHECK §8.2).
/// Regression: The page worked the check out again on every frame.
/// Owner: app
#[test]
fn drawing_check_a_signers_result_does_no_costly_work() {
    use crate::{SignerOwn, Slot};
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&cx);
    let signer = |state: &mut State, own: SignerOwn| {
        let _ = Decode::update(state, Msg::Signer(faraday_kernel::FlowMsg::Own(own)), &cx);
    };
    signer(&mut state, SignerOwn::Open);
    for (slot, text) in [(Slot::Sent, SIGNER_SENT), (Slot::Returned, SIGNER_SIGNED)] {
        signer(&mut state, SignerOwn::Scan(slot));
        signer(&mut state, SignerOwn::Scanned(SecretText::of(text.trim())));
    }
    assert!(state.signer.inner().made().is_some());
    faraday_app_test::forget_counts();
    view.showing(|v, s| {
        let _ = Decode::present_signer(&state, v, s);
    });
    assert_eq!(faraday_app_test::counted(), []);
}
