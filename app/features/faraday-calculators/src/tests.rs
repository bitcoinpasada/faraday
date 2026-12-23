//! The calculators' rules: what each works out against published answers, what the fields take,
//! what a held file, a scan and a Take do, which cards open, and what a lock wipes.

use faraday_app_test::{Seen, TestView, changed, seen};
use faraday_kernel::session::{self, AddRefusal, FileKind};
use faraday_kernel::shared::{AnyChange, Changed, Done};
use faraday_kernel::{
    AtLock, Carried, Ctx, Effects, Ending, Feature, FileId, FlowMsg, KeyId, Line, Notice, StepFlow,
    WalletId, Worded,
};
use faraday_organisms::content::Block;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_present::ShowFlow;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_text_field::Msg as FieldMsg;

use crate::state::{Head, Note, Word};
use crate::{Calculators, Card, Msg, Out, Own, Press, Read, Said, Source, Tool};

const KEY_A: &str = "tpubDFZk17LmJpm9L6gT3oK6r3TWNni6fVLrkZLCsH2psqckyuuZ5239eePW97oLgikCUJ5zQX4MVVKDp9Yj9DC9wtYyGXkPwLuGeGN78U3ykR2";
const KEY_B: &str = "tpubDFcsPThm5auRE692Mr7j53V9NY9Lt3XKuUP6fgJjCbDmECdXthX6jv7Yfy5qZAAxFKndTSS22t6RrxaDTvKTV9beG354SxmaXrvEQVJeBsB";

type Fx = Effects<Msg, Out>;

/// One of the calculators' own messages, as the runner hands it on.
fn own(state: &mut Calculators, cx: &Ctx<'_>, m: Own) -> Fx {
    StepFlow::own(state, m, cx)
}

/// An answer the calculators asked for: always one of their own messages.
fn send(state: &mut Calculators, cx: &Ctx<'_>, m: Msg) -> Fx {
    match m {
        FlowMsg::Own(m) => own(state, cx, m),
        _ => unreachable!("an answer to the calculators is one of their own messages"),
    }
}

fn press(state: &mut Calculators, cx: &Ctx<'_>, p: Press) -> Fx {
    own(state, cx, Own::Press(p))
}

fn open(state: &mut Calculators, cx: &Ctx<'_>, tool: Tool) {
    let _ = own(state, cx, Own::Open(tool));
}

fn type_text(state: &mut Calculators, cx: &Ctx<'_>, text: &str) {
    for ch in text.chars() {
        let _ = own(state, cx, Own::Field(FieldMsg::Key(Key::Char(ch))));
    }
}

fn scan(state: &mut Calculators, cx: &Ctx<'_>, text: &str) -> Fx {
    own(state, cx, Own::Scanned(SecretText::of(text)))
}

fn with(state: &mut Calculators, cx: &Ctx<'_>, tool: Tool, text: &str) {
    open(state, cx, tool);
    let _ = scan(state, cx, text);
}

fn data(state: &Calculators, head: Head) -> Option<String> {
    state
        .outcome()?
        .rows
        .iter()
        .find(|r| r.head == head)
        .map(|r| r.data.as_str().to_owned())
}

fn word(state: &Calculators, head: Head) -> Option<Word> {
    state.outcome()?.rows.iter().find(|r| r.head == head)?.word
}

fn text_of(line: Line) -> String {
    match line {
        Line::Fixed(t) => t.to_owned(),
        Line::Filled(t) => t.as_str().to_owned(),
    }
}

/// The words of `said`, to know a note by.
fn line(said: &Said) -> String {
    faraday_app_test::with_show(|show| text_of(said.words(show)))
}

/// The words of the one note an update posted.
fn noted(fx: &Seen<Msg, Out>) -> Option<String> {
    match fx.notes.as_slice() {
        [note] => Some(faraday_app_test::with_show(|show| {
            text_of(note.words(show))
        })),
        _ => None,
    }
}

/// What the open card shows: its facts' values and its caution.
struct Shown {
    facts: Vec<String>,
    caution: Option<String>,
}

fn shown(state: &Calculators, cx: &Ctx<'_>) -> Shown {
    faraday_app_test::with_show(|show| {
        let mut out = Shown {
            facts: Vec::new(),
            caution: None,
        };
        for b in ShowFlow::card(state, &cx.view, show).0 {
            match b {
                Block::Fact { value, .. } => out.facts.push(value.as_str().to_owned()),
                Block::Caution(c) => out.caution = Some(c.text.as_str().to_owned()),
                _ => {}
            }
        }
        out
    })
}

/// Invariant: Choosing how the Hashes field is read works what is typed out again: "61" is one byte as hex and two characters as text, and what is no hex is refused as hex.
/// Regression: The reading chosen is kept and the digests are not worked out again, so they are of the other reading.
/// Owner: app
#[test]
fn the_reading_chosen_works_the_hashes_out_again() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = Calculators::new();
    open(&mut s, &cx, Tool::Hashes);
    type_text(&mut s, &cx, "61");
    assert_eq!(data(&s, Head::Bytes).as_deref(), Some("1"));
    let _ = press(&mut s, &cx, Press::Read(Read::Text));
    assert_eq!(data(&s, Head::Bytes).as_deref(), Some("2"));
    type_text(&mut s, &cx, "x");
    let _ = press(&mut s, &cx, Press::Read(Read::Hex));
    assert_eq!(s.outcome().and_then(|o| o.note), Some(Note::NotHex));
}

/// Invariant: An extended private key typed into Convert an xpub is refused, and nothing is worked out from it.
/// Regression: The converter reads an xprv as a key, so a secret typed by mistake is spelled out on the Result.
/// Owner: app
#[test]
fn convert_key_refuses_a_private_key() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = Calculators::new();
    let xprv = "xprv9s21ZrQH143K3GJpoapnV8SFfukcVBSfeCficPSGfubmSFDxo1kuHnLisriDvSnRRuL2Qrg5ggqHKNVpxR86QEC8w35uxmGoggxtQTPvfUu";
    // A scan would refuse it as a secret: typed, it is read and refused here.
    open(&mut s, &cx, Tool::ConvertKey);
    type_text(&mut s, &cx, xprv);
    assert_eq!(
        s.outcome().and_then(|o| o.note),
        Some(Note::ExtendedPrivate)
    );
    assert!(s.outcome().is_some_and(|o| o.rows.is_empty()));
}

/// Invariant: Units takes digits and, where the unit has places, one point and no more places than one satoshi; a unit change drops the places the unit lacks.
/// Regression: Units took letters, a second point or places past a satoshi, or kept places after a change to sat.
/// Owner: app
#[test]
fn units_take_an_amount_down_to_one_satoshi() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = Calculators::new();
    open(&mut s, &cx, Tool::Units);
    type_text(&mut s, &cx, "12a3.4");
    assert_eq!(s.text(), "1234", "sat has no point");
    open(&mut s, &cx, Tool::Units);
    let _ = press(&mut s, &cx, Press::Unit(1));
    type_text(&mut s, &cx, "0.5.00000019");
    assert_eq!(s.text(), "0.50000001");
    let _ = press(&mut s, &cx, Press::Unit(2));
    assert_eq!(s.text(), "0.50000");
    let _ = press(&mut s, &cx, Press::Unit(0));
    assert_eq!(s.text(), "0");
}

/// Invariant: An amount typed on Units is shown in every unit, each to the last satoshi.
/// Regression: A unit's fraction loses its leading zeros, so 150 satoshi read as 0.150 mBTC.
/// Owner: app
#[test]
fn an_amount_typed_on_units_is_shown_in_every_unit() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = Calculators::new();
    open(&mut s, &cx, Tool::Units);
    type_text(&mut s, &cx, "150");
    let lines = shown(&s, &cx).facts;
    assert_eq!(lines, ["150", "0.00000150", "0.00150", "1.50"]);
}

/// Invariant: Removing an amount on Units keeps the one shown, and where the one shown goes, shows the one that took its place.
/// Regression: The place shown is not moved with the amounts, so the next digit typed goes into another amount.
/// Owner: app
#[test]
fn removing_an_amount_keeps_the_one_shown() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = Calculators::new();
    open(&mut s, &cx, Tool::Units);
    type_text(&mut s, &cx, "1");
    for amount in ["2", "3", "4"] {
        let _ = press(&mut s, &cx, Press::AddAmount);
        type_text(&mut s, &cx, amount);
    }
    let _ = press(&mut s, &cx, Press::Amount(2));
    for (removed, shown) in [(0, "3"), (2, "3"), (1, "2")] {
        let _ = press(&mut s, &cx, Press::RemoveAmount(removed));
        assert_eq!(s.text(), shown, "amount {removed} removed");
    }
}

/// Invariant: The Result card opens only with something typed, and never on Units, which is one card.
/// Regression: The Result card opened over an empty field, or on Units, where it is no step and Back leads nowhere.
/// Owner: app
#[test]
fn the_result_card_waits_for_something_typed() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = Calculators::new();
    assert!(!StepFlow::open(&mut s, Card::Result));
    assert_eq!(s.card(), Card::Input);
    type_text(&mut s, &cx, "5");
    assert!(StepFlow::open(&mut s, Card::Result));
    assert_eq!(s.card(), Card::Result);
    open(&mut s, &cx, Tool::Units);
    type_text(&mut s, &cx, "5");
    assert!(!StepFlow::open(&mut s, Card::Result));
}

/// Invariant: A held file is read into the field only for its own ask: an answer to an earlier ask is dropped, and a file that holds a secret is not asked for.
/// Regression: A late answer for a file asked for before another filled the field.
/// Owner: app
#[test]
fn a_late_file_answer_is_dropped() {
    let view = TestView::device()
        .with_inbox_file("first.txt", FileKind::Text)
        .with_inbox_file("second.txt", FileKind::Text)
        .with_inbox_file("seed.txt", FileKind::SecretWallet);
    let cx = view.ctx();
    let ids: Vec<FileId> = cx.view.session.inbox().iter().map(|f| f.id).collect();
    let mut s = Calculators::new();
    open(&mut s, &cx, Tool::Descriptor);
    assert!(
        seen(press(&mut s, &cx, Press::File(ids[2])))
            .changes
            .is_empty()
    );
    let first = seen(press(&mut s, &cx, Press::File(ids[0])));
    let second = seen(press(&mut s, &cx, Press::File(ids[1])));
    let answer = |mut fx: Seen<Msg, Out>, text: &str| {
        let (any, reply) = changed(fx.changes.remove(0));
        assert!(matches!(
            any,
            AnyChange::Session(session::Change::TakeFile(_))
        ));
        reply(Done::Session(session::Done::TakeFile(Ok(Bytes::new(
            text.as_bytes().to_vec(),
        )))))
        .0
    };
    let late = answer(first, "late");
    let live = answer(second, "live");
    let _ = send(&mut s, &cx, late);
    assert_eq!(s.text(), "", "the answer to the first ask is dropped");
    let _ = send(&mut s, &cx, live);
    assert_eq!(s.text(), "live");
}

/// Invariant: A key file of several keys gives a row for each, and a press on one puts its xpub, without the origin, in the field.
/// Regression: A key file of several keys filled the field with all of it, or with the origin the converter does not read.
/// Owner: app
#[test]
fn a_key_file_of_several_keys_gives_a_row_each() {
    let view = TestView::device().with_inbox_file("keys.txt", FileKind::Key);
    let cx = view.ctx();
    let id = cx.view.session.inbox()[0].id;
    let mut s = Calculators::new();
    open(&mut s, &cx, Tool::ConvertKey);
    let (any, reply) = changed(seen(press(&mut s, &cx, Press::File(id))).changes.remove(0));
    assert!(matches!(
        any,
        AnyChange::Session(session::Change::TakeFile(_))
    ));
    let file = format!("[9a6a2580/48h/1h/0h/3h]{KEY_A}\n[5d388376/48h/1h/0h/3h]{KEY_B}\n");
    let m = reply(Done::Session(session::Done::TakeFile(Ok(Bytes::new(
        file.into_bytes(),
    )))))
    .0;
    let _ = send(&mut s, &cx, m);
    assert_eq!(s.file_keys().len(), 2);
    assert_eq!(s.text(), "");
    let _ = press(&mut s, &cx, Press::FileKey(1));
    assert_eq!(s.text(), KEY_B);
}

/// Invariant: A scanned code that is a secret, or over what a field takes, is refused with a note that says which, and leaves the field as it was; a plain one goes in.
/// Regression: A scanned seed went into a calculator's field, or a huge code filled it.
/// Owner: app
#[test]
fn a_scanned_secret_is_not_taken() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = Calculators::new();
    with(&mut s, &cx, Tool::Descriptor, "wpkh(abc)");
    assert_eq!(s.text(), "wpkh(abc)");
    let words = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let big = "a".repeat(crate::FILL_MAX + 1);
    for (code, want) in [(words, Said::NotUsedHere(0)), (&big, Said::TooLong)] {
        let fx = seen(scan(&mut s, &cx, code));
        assert_eq!(noted(&fx), Some(line(&want)));
        assert_eq!(s.text(), "wpkh(abc)");
    }
}

/// Invariant: Take to Wallets asks the session only for a descriptor that is a wallet this device loads.
/// Regression: Take sent a descriptor that is no wallet to the session.
/// Owner: app
#[test]
fn take_asks_only_for_a_wallet() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = Calculators::new();
    with(&mut s, &cx, Tool::Descriptor, "wpkh(abc)");
    assert!(
        seen(press(
            &mut s,
            &cx,
            Press::Take(Text::of("Wallet"), Text::of("Typed"))
        ))
        .changes
        .is_empty()
    );
    with(
        &mut s,
        &cx,
        Tool::Descriptor,
        &format!("wpkh([9a6a2580/84h/1h/0h]{KEY_A}/<0;1>/*)"),
    );
    assert!(s.outcome().is_some_and(|o| o.take));
    assert_eq!(
        seen(press(
            &mut s,
            &cx,
            Press::Take(Text::of("Wallet"), Text::of("Typed"))
        ))
        .changes
        .len(),
        1
    );
}

/// Invariant: Take to Wallets shows Wallets once the wallet is in, says why where it is not, and an answer to a Take since left behind does nothing.
/// Regression: A wallet that waits for its confirmation is told as added, or a late answer turns the page a person has moved on from.
/// Owner: app
#[test]
fn a_wallet_taken_is_shown_or_its_refusal_told_once() {
    let view = TestView::device();
    let cx = view.ctx();
    let take = |s: &mut Calculators| {
        let text = format!("wpkh([9a6a2580/84h/1h/0h]{KEY_A}/<0;1>/*)");
        with(s, &cx, Tool::Descriptor, &text);
        let press_take = Press::Take(Text::of("Wallet"), Text::of("Typed"));
        let (any, reply) = changed(seen(press(s, &cx, press_take)).changes.remove(0));
        let AnyChange::Session(session::Change::AddWallet(add)) = any else {
            panic!("Take asks the session for the wallet");
        };
        (add, reply)
    };
    let answer = |done| Done::Session(session::Done::AddWallet(done));
    let mut s = Calculators::new();

    let (_, reply) = take(&mut s);
    let added = reply(answer(Ok(WalletId::minted(0)))).0;
    let fx = seen(send(&mut s, &cx, added));
    assert!(matches!(fx.outs.as_slice(), [Out::ShowWallets]));

    let (add, reply) = take(&mut s);
    let confirm = session::Confirm {
        policy: add.policy,
        name: add.name,
        source: add.source,
    };
    let waits = reply(answer(Err(AddRefusal::Unconfirmed(confirm)))).0;
    let fx = seen(send(&mut s, &cx, waits));
    assert!(fx.outs.is_empty());
    assert_eq!(noted(&fx), Some(line(&Said::ConfirmInWallets)));

    let (_, reply) = take(&mut s);
    let refusal = AddRefusal::Refused(faraday_keys::Refusal::Unfinished);
    let refused = reply(answer(Err(refusal))).0;
    let fx = seen(send(&mut s, &cx, refused));
    assert!(fx.outs.is_empty());
    assert_eq!(noted(&fx), Some(line(&Said::NotAdded)));

    let (_, reply) = take(&mut s);
    open(&mut s, &cx, Tool::Hashes);
    let late = reply(answer(Ok(WalletId::minted(1)))).0;
    let fx = seen(send(&mut s, &cx, late));
    assert!(fx.outs.is_empty() && fx.notes.is_empty());
}

/// Invariant: Escape clears the field and leaves, from the Input and from the Result.
/// Regression: Escape left a typed line behind in the calculator, or did nothing on the Result.
/// Owner: app
#[test]
fn escape_clears_and_leaves() {
    let view = TestView::device();
    let cx = view.ctx();
    for result in [false, true] {
        let mut s = Calculators::new();
        type_text(&mut s, &cx, "abc");
        if result {
            assert!(StepFlow::open(&mut s, Card::Result));
        }
        let fx = seen(own(&mut s, &cx, Own::Field(FieldMsg::Key(Key::Escape))));
        assert!(matches!(fx.outs.as_slice(), [Out::Leave(Ending::Left)]));
        assert_eq!(s.text(), "");
        assert!(s.outcome().is_none());
    }
}

/// Invariant: A lock leaves nothing typed or worked out, and leaving the pages keeps both until the lock.
/// Regression: A lock left a typed line or the digests of a mistyped secret in the app's state.
/// Owner: app
#[test]
fn a_lock_wipes_what_is_typed_and_what_it_worked_out() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = Calculators::new();
    open(&mut s, &cx, Tool::Encodings);
    type_text(&mut s, &cx, "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4");
    assert!(s.holds().typed);
    assert!(s.outcome().is_some());
    s.at_lock();
    let h = s.holds();
    assert!(!h.typed && !h.session && !h.kept);
    assert!(s.outcome().is_none() && s.text().is_empty());
    // Left through the runner, as the page that holds it leaves.
    let (mut f, _) = <Calculators as Feature>::start(&mut Carried::empty(), &cx);
    for ch in "abc".chars() {
        let m = FlowMsg::Own(Own::Field(FieldMsg::Key(Key::Char(ch))));
        let _ = <Calculators as Feature>::update(&mut f, m, &cx);
    }
    assert!(f.inner().outcome().is_some());
    let _ = <Calculators as Feature>::notice(&mut f, &Notice::Left, &cx);
    assert!(
        !f.inner().text().is_empty() && f.inner().outcome().is_some(),
        "a page left keeps what was typed until a lock"
    );
    faraday_kernel::AtLock::at_lock(&mut f);
    assert!(f.inner().text().is_empty() && f.inner().outcome().is_none());
}

/// Invariant: An amount that would be more than every satoshi there will be reads as that many satoshi, in any unit.
/// Regression: A very long amount overflowed or read as more than 21 million bitcoin.
/// Owner: app
#[test]
fn an_amount_reads_at_most_every_satoshi_there_will_be() {
    // Twenty digits and more do not fit a u64: they are more than every satoshi, never none.
    assert_eq!(
        crate::units::sats("99999999999999999999", 0),
        crate::MAX_SATS
    );
    // A whole part that fits, and does not once it is in satoshi.
    assert_eq!(crate::units::sats("999999999999", 1), crate::MAX_SATS);
    assert_eq!(crate::units::sats("21000000.00000001", 1), crate::MAX_SATS);
    assert_eq!(crate::units::sats("21000000", 1), crate::MAX_SATS);
    assert_eq!(crate::units::sats("0.00000001", 1), 1);
}

/// Invariant: A policy that is not one is refused as such, and the Result shows what the compiler said of it.
/// Regression: The compiler's message is dropped, so a person is told a policy is wrong and not where.
/// Owner: app
#[test]
fn the_miniscript_compiler_says_why_a_policy_is_refused() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = Calculators::new();
    with(&mut s, &cx, Tool::Miniscript, "pk(");
    let o = s.outcome().expect("a refusal");
    assert_eq!(o.note, Some(Note::NotPolicy));
    let why = o.detail.as_str().to_owned();
    assert!(!why.is_empty());
    assert!(StepFlow::open(&mut s, Card::Result));
    let said = shown(&s, &cx).caution;
    assert!(said.is_some_and(|t| t.contains(&why)));
}

/// Invariant: A policy names a loaded key by its fingerprint, and the descriptor carries that key's account key with both chains and says it is one this device holds.
/// Regression: A fingerprint of a loaded key was refused as not a key, or the descriptor named another key.
/// Owner: app
#[test]
fn a_loaded_key_is_named_by_its_fingerprint_in_a_policy() {
    let view = TestView::device().with_key(faraday_testkit::test_seeds()[0]);
    let cx = view.ctx();
    let fp = cx
        .view
        .session
        .keys()
        .info(0)
        .map(|i| i.fingerprint.to_string())
        .unwrap_or_default();
    let mut s = Calculators::new();
    with(&mut s, &cx, Tool::Miniscript, &format!("pk({fp})"));
    assert_eq!(s.outcome().and_then(|o| o.note), None);
    let descriptor = data(&s, Head::Descriptor).unwrap_or_default();
    assert!(descriptor.starts_with("wsh("), "{descriptor}");
    assert!(descriptor.contains(&fp) && descriptor.contains("/<0;1>/*"));
    assert_eq!(word(&s, Head::Wallet), Some(Word::OneThisDevice));
}

/// Invariant: Once a loaded key is dropped, a policy that names it no longer says it is a wallet this device holds.
/// Regression: The policy is worked out only when it is typed, so its Result goes on naming a key that is gone.
/// Owner: app
#[test]
fn a_policy_is_worked_out_again_when_its_key_goes() {
    let held = TestView::device().with_key(faraday_testkit::test_seeds()[0]);
    let cx = held.ctx();
    let key = cx.view.session.keys().info(0).expect("a key");
    let mut s = Calculators::new();
    let policy = format!("pk({})", key.fingerprint);
    with(&mut s, &cx, Tool::Miniscript, &policy);
    assert_eq!(word(&s, Head::Wallet), Some(Word::OneThisDevice));
    let none = TestView::device();
    let gone = Changed::Session(session::Changed::KeyGone(KeyId::minted(0)));
    let _ = StepFlow::notice(&mut s, &Notice::Shared(&gone), &none.ctx());
    assert_eq!(word(&s, Head::Wallet), Some(Word::KeysNeedOrigins));
}

/// Invariant: A name in a policy that is no loaded key's fingerprint compiles as written, and the result says its keys still need their origins.
/// Regression: A name of a key that is not loaded was refused, or the result said it was a wallet this device holds.
/// Owner: app
#[test]
fn a_name_that_is_no_loaded_key_needs_its_origin() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = Calculators::new();
    with(&mut s, &cx, Tool::Miniscript, "pk(deadbeef)");
    assert_eq!(s.outcome().and_then(|o| o.note), None);
    assert_eq!(word(&s, Head::Wallet), Some(Word::KeysNeedOrigins));
}

/// Invariant: A change of the field's caret or selection, which changes no text, does not work the calculator out again.
/// Regression: Every message to the field ran the calculator again, so a caret blink recompiled a policy.
/// Owner: app
#[test]
fn only_a_change_of_text_works_the_calculator_out_again() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = Calculators::new();
    open(&mut s, &cx, Tool::Hashes);
    type_text(&mut s, &cx, "abc");
    assert!(s.outcome().is_some());
    s.set_outcome(None);
    for m in [
        FieldMsg::Press(faraday_text_field::Press::At(1)),
        FieldMsg::Key(faraday_port::event::Key::SelectAll),
    ] {
        let _ = own(&mut s, &cx, Own::Field(m));
        assert!(s.outcome().is_none());
    }
    type_text(&mut s, &cx, "d");
    assert!(s.outcome().is_some());
}

/// Invariant: The Input's line in Your choices names where its text came from (typed, scanned or the file's name), never the text, and only once there is a result.
/// Regression: The Input's answer carried the typed text, which may be a mistyped secret, onto the choices list.
/// Owner: app
#[test]
fn the_inputs_answer_names_its_source_and_never_the_text() {
    let view = TestView::device().with_inbox_file("policy.txt", FileKind::Text);
    let cx = view.ctx();
    let id = cx.view.session.inbox()[0].id;
    let mut s = Calculators::new();
    open(&mut s, &cx, Tool::Descriptor);
    assert!(StepFlow::answer(&s, Card::Input).is_none());
    type_text(&mut s, &cx, "wpkh(abc)");
    assert!(matches!(
        StepFlow::answer(&s, Card::Input),
        Some(Source::Typed)
    ));
    let _ = scan(&mut s, &cx, "wpkh(def)");
    assert!(matches!(
        StepFlow::answer(&s, Card::Input),
        Some(Source::Scanned)
    ));
    let (_, reply) = changed(seen(press(&mut s, &cx, Press::File(id))).changes.remove(0));
    let m = reply(Done::Session(session::Done::TakeFile(Ok(Bytes::new(
        b"wpkh(ghi)".to_vec(),
    )))))
    .0;
    let _ = send(&mut s, &cx, m);
    assert!(
        matches!(StepFlow::answer(&s, Card::Input), Some(Source::File(name)) if name.as_str() == "policy.txt")
    );
    assert!(StepFlow::answer(&s, Card::Result).is_none());
    let _ = press(&mut s, &cx, Press::Clear);
    assert!(StepFlow::answer(&s, Card::Input).is_none());
}
