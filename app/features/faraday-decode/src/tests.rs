//! Decode's rules: what is refused, when a fee is stated, where the amounts going in may come
//! from, what the typed field takes and what a lock wipes.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::bitcoin::{Amount, Transaction, TxOut};
use faraday_kernel::{AtLock, Feature, Notice};
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::state::Shown;
use crate::tx::{self, AmountsFrom, Read, Refused, Source};
use crate::typed::{TYPED_MAX, Typed, Why};
use crate::{Decode, Msg, Page, Press, State};

/// The first transaction ever sent, as the hex of its bytes.
const TX: &str = "0100000001c997a5e56e104102fa209c6a852dd90660a20b2d9c352423edce25857fcd3704000000004847304402204e45e16932b8af514961a1d3a1a25fdf3f4f7732e9d624c6c61548ab5fb8cd410220181522ec8eca07de4860a4acdd12909d831cc56cbbac4622082221a8768d1d0901ffffffff0200ca9a3b00000000434104ae1a62fe09c5f51b13905f07f06b99a2f7159b2225f374cd378d71302fa28414e7aab37397f554a7df5f142c21c1b7303b8a0626f1baded5c72a704f7e6cd84cac00286bee0000000043410411db93e1dcdb8a016b49840f8c53bc1eb68a382e97b1482ecad7b148a6909a5cb2e0eaddfb84ccf9744464f82e160bfa9b8b64f9d4c03f999b8643f656b412a3ac00000000";

/// A PSBT of Bitcoin Core's bump tests: one input, its amount stated.
const PSBT: &str = include_str!("../../../../tools/vectors/psbt/bump-core-original.psbt");
const PSBT_ADDED: &str = include_str!("../../../../tools/vectors/psbt/bump-core-added.psbt");

fn psbt(text: &str) -> faraday_psbt::Psbt {
    match tx::read(test_compute(), text.as_bytes()) {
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
/// Regression: An output total that overflowed a u64 panicked or showed a small fee (fix 50cce374a).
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
/// Regression: Stated input amounts were summed unchecked and the total wrapped (fix 50cce374a).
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
/// Regression: Another transaction's PSBT, or the first of two disagreeing ones, supplied the amounts (fix a7742cd3b).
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

fn typed_with(text: &str) -> Typed {
    let mut t = Typed::new();
    t.paste(text);
    t
}

/// Invariant: The field takes no more than a megabyte; a paste over it or an empty one changes nothing and says why, and typing past it is ignored.
/// Regression: A paste over the cap replaced the text, or the field grew without a bound.
/// Owner: app
#[test]
fn the_field_holds_no_more_than_its_cap() {
    let mut t = typed_with("abc");
    t.paste("");
    assert_eq!((t.text(), t.refused()), ("abc", Some(Why::PastedNothing)));
    t.paste(&"a".repeat(TYPED_MAX + 1));
    assert_eq!((t.text(), t.refused()), ("abc", Some(Why::TooLarge)));
    t.paste(&"a".repeat(TYPED_MAX));
    assert_eq!(t.text().len(), TYPED_MAX);
    assert!(!t.key('b'));
    assert_eq!(t.text().len(), TYPED_MAX);
    t.backspace();
    assert!(t.key('b') && !t.key('\n'));
}

/// Invariant: Only a PSBT or a transaction is taken from the field, and the text stays whether it is read or not.
/// Regression: Any text was decoded, or the text was dropped when it was refused.
/// Owner: app
#[test]
fn the_field_takes_only_a_psbt_or_a_transaction() {
    let mut t = typed_with("not a transaction");
    assert!(t.next(test_compute()).is_none());
    assert_eq!(t.refused(), Some(Why::NotATransaction));
    assert_eq!(t.text(), "not a transaction");
    assert!(matches!(
        typed_with(TX).next(test_compute()),
        Some(Read::Transaction(_))
    ));
    assert!(matches!(
        typed_with(PSBT.trim()).next(test_compute()),
        Some(Read::Psbt(_))
    ));
}

/// Invariant: A transaction typed and read is on show, and a lock leaves neither the text nor the result.
/// Regression: A lock left the typed text, or the transaction read from it, in the app's state.
/// Owner: app
#[test]
fn a_lock_wipes_the_typed_text_and_the_result() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = State::new();
    let _ = Decode::update(&mut state, Press::TypeIt.into(), &cx);
    for ch in TX.chars() {
        let _ = Decode::update(&mut state, Msg::Key(ch), &cx);
    }
    assert!(state.holds().typed);
    let _ = Decode::update(&mut state, Press::Next.into(), &cx);
    assert!(
        state
            .shown()
            .is_some_and(|s: &Shown| s.back == Page::Decode)
    );
    assert!(state.holds().typed);
    state.at_lock();
    assert!(state.typed().is_none() && state.shown().is_none());
    let h = state.holds();
    assert!(!h.typed && !h.session && !h.kept);
}

/// Invariant: Text that is no transaction gives a note and no result; leaving the pages drops the field and the result.
/// Regression: A refused text opened an empty result, or the field outlived the page.
/// Owner: app
#[test]
fn a_refused_text_gives_a_note_and_leaving_drops_the_field() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = State::new();
    let _ = Decode::update(&mut state, Press::TypeIt.into(), &cx);
    let _ = Decode::update(&mut state, Msg::Pasted(SecretText::of("xyz")), &cx);
    let said = seen(Decode::update(&mut state, Press::Next.into(), &cx));
    assert_eq!(said.notes.len(), 1);
    assert!(state.shown().is_none());
    let _ = Decode::notice(&mut state, &Notice::Left, &cx);
    assert!(state.typed().is_none());
}

/// Typed text decoded and drawn: the model the page draws, for `state`.
fn apart(view: &TestView, state: &State) -> Box<crate::Apart> {
    view.showing(
        |v, s| match <Decode as faraday_present::Present>::present(state, v, s) {
            crate::Model::Apart(a) => a,
            crate::Model::Landing(_) => panic!("a transaction is on show"),
        },
    )
}

/// Invariant: A transaction typed and read is drawn with its id, its one input and two outputs, no fee (a finished transaction states no amounts) and each sequence in words.
/// Regression: The page drew the input's sequence as bare hex, or a fee for a transaction that states no amounts.
/// Owner: app
#[test]
fn a_typed_transaction_is_drawn_with_its_id_inputs_outputs_and_sequence() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = State::new();
    let _ = Decode::update(&mut state, Press::TypeIt.into(), &cx);
    let _ = Decode::update(&mut state, Msg::Pasted(SecretText::of(TX)), &cx);
    let _ = Decode::update(&mut state, Press::Next.into(), &cx);
    let a = apart(&view, &state);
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
    let _ = Decode::update(&mut state, Press::Hex.into(), &cx);
    assert!(apart(&view, &state).hex.is_some());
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
    let mut state = State::new();
    state.show(Shown {
        decoded,
        back: Page::Decode,
        show_hex: true,
    });
    let a = apart(&view, &state);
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
