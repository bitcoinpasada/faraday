//! The calculators' rules: what each works out against published answers, what the fields take,
//! what a held file, a scan and a Take do, and what a lock wipes.

use faraday_app_test::{Seen, TestView, changed, seen};
use faraday_kernel::session::{self, FileKind};
use faraday_kernel::shared::{AnyChange, Done};
use faraday_kernel::{AtLock, Ctx, Effects, Feature, FileId, Notice};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_text_field::Msg as FieldMsg;

use crate::state::{Head, Note, Word};
use crate::{Calculators, Card, Msg, Out, Press, Read, Said, State, TYPED_MAX, Tool};

const KEY_A: &str = "tpubDFZk17LmJpm9L6gT3oK6r3TWNni6fVLrkZLCsH2psqckyuuZ5239eePW97oLgikCUJ5zQX4MVVKDp9Yj9DC9wtYyGXkPwLuGeGN78U3ykR2";
const KEY_B: &str = "tpubDFcsPThm5auRE692Mr7j53V9NY9Lt3XKuUP6fgJjCbDmECdXthX6jv7Yfy5qZAAxFKndTSS22t6RrxaDTvKTV9beG354SxmaXrvEQVJeBsB";
const ABANDON_XPUB: &str = "xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V";
const ABANDON_ZPUB: &str = "zpub6rFR7y4Q2AijBEqTUquhVz398htDFrtymD9xYYfG1m4wAcvPhXNfE3EfH1r1ADqtfSdVCToUG868RvUUkgDKf31mGDtKsAYz2oz2AGutZYs";

fn press(state: &mut State, cx: &Ctx<'_>, p: Press) -> Effects<Msg, Out> {
    Calculators::update(state, p.into(), cx)
}

fn type_text(state: &mut State, cx: &Ctx<'_>, text: &str) {
    for ch in text.chars() {
        let _ = Calculators::update(state, Msg::Field(FieldMsg::Key(Key::Char(ch))), cx);
    }
}

fn with(state: &mut State, cx: &Ctx<'_>, tool: Tool, text: &str) {
    let _ = press(state, cx, Press::Tool(tool));
    let _ = Calculators::update(state, Msg::Scanned(SecretText::of(text)), cx);
}

fn data(state: &State, head: Head) -> Option<String> {
    state
        .outcome()?
        .rows
        .iter()
        .find(|r| r.head == head)
        .map(|r| r.data.as_str().to_owned())
}

fn word(state: &State, head: Head) -> Option<Word> {
    state.outcome()?.rows.iter().find(|r| r.head == head)?.word
}

/// Invariant: Hashes states SHA-256 of "abc" as the published vector says, and hex typed is read as its bytes.
/// Regression: The Hashes calculator hashed the typed characters when the field was read as hex, or showed another digest.
/// Owner: app
#[test]
fn hashes_state_the_published_digest() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::new();
    let _ = press(&mut s, &cx, Press::Tool(Tool::Hashes));
    type_text(&mut s, &cx, "abc");
    let want = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert_eq!(data(&s, Head::Sha256).as_deref(), Some(want));
    // Read as hex, "abc" is no hex; as text it is the same bytes as automatic.
    let _ = press(&mut s, &cx, Press::Read(Read::Hex));
    assert_eq!(s.outcome().and_then(|o| o.note), Some(Note::NotHex));
    let _ = press(&mut s, &cx, Press::Read(Read::Text));
    assert_eq!(data(&s, Head::Sha256).as_deref(), Some(want));
}

/// Invariant: Convert an xpub gives BIP-84's zpub for the abandon key, and an extended private key is refused, not converted.
/// Regression: The converter read an xprv as a key, or spelled the abandon key wrongly.
/// Owner: app
#[test]
fn convert_key_spells_the_published_zpub_and_refuses_a_private_key() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::new();
    with(&mut s, &cx, Tool::ConvertKey, ABANDON_XPUB);
    assert_eq!(data(&s, Head::NativeSegwit).as_deref(), Some(ABANDON_ZPUB));
    let xprv = "xprv9s21ZrQH143K3GJpoapnV8SFfukcVBSfeCficPSGfubmSFDxo1kuHnLisriDvSnRRuL2Qrg5ggqHKNVpxR86QEC8w35uxmGoggxtQTPvfUu";
    // A scan would refuse it as a secret: typed, it is read and refused here.
    let _ = press(&mut s, &cx, Press::Tool(Tool::ConvertKey));
    type_text(&mut s, &cx, xprv);
    assert_eq!(
        s.outcome().and_then(|o| o.note),
        Some(Note::ExtendedPrivate)
    );
    assert!(s.outcome().is_some_and(|o| o.rows.is_empty()));
}

/// Invariant: Encodings names BIP-173's example as bech32 with the prefix and a holding checksum.
/// Regression: A bech32 address was named bech32m, or its checksum was not stated.
/// Owner: app
#[test]
fn encodings_name_the_published_bech32_example() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::new();
    let _ = press(&mut s, &cx, Press::Tool(Tool::Encodings));
    type_text(&mut s, &cx, "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4");
    assert_eq!(word(&s, Head::Encoding), Some(Word::Bech32));
    assert_eq!(data(&s, Head::Prefix).as_deref(), Some("bc"));
    assert_eq!(word(&s, Head::Checksum), Some(Word::Holds));
}

/// Invariant: Descriptor checksum says which key a descriptor uses twice, and a wallet of several keys is not offered to Take where it repeats a key.
/// Regression: A descriptor with a repeated key was shown with no warning.
/// Owner: app
#[test]
fn the_descriptor_tool_names_the_key_used_twice() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::new();
    with(
        &mut s,
        &cx,
        Tool::Descriptor,
        &format!(
            "wsh(sortedmulti(1,[9a6a2580/48h/1h/0h/3h]{KEY_A}/<0;1>/*,[5d388376/48h/1h/0h/3h]{KEY_B}/<0;1>/*,[00000000/84h/1h/0h]{KEY_A}/<0;1>/*))"
        ),
    );
    assert_eq!(s.outcome().map(|o| o.repeats.clone()), Some(vec![(0, 2)]));
    assert!(s.outcome().is_some_and(|o| !o.take));
    let fx = seen(press(
        &mut s,
        &cx,
        Press::Take(Text::of("Wallet"), Text::of("Typed")),
    ));
    assert!(fx.changes.is_empty());
}

/// Invariant: Typing stops at a thousand characters, as a fill may bring up to 8192.
/// Regression: The field grew without a bound by typing.
/// Owner: app
#[test]
fn typing_stops_at_a_thousand_characters() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::new();
    let _ = press(&mut s, &cx, Press::Tool(Tool::Hashes));
    type_text(&mut s, &cx, &"a".repeat(TYPED_MAX + 5));
    assert_eq!(s.text().chars().count(), TYPED_MAX);
}

/// Invariant: Units takes digits and, where the unit has places, one point and no more places than one satoshi; a unit change drops the places the unit lacks.
/// Regression: Units took letters, a second point or places past a satoshi, or kept places after a change to sat.
/// Owner: app
#[test]
fn units_take_an_amount_down_to_one_satoshi() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::new();
    let _ = press(&mut s, &cx, Press::Tool(Tool::Units));
    type_text(&mut s, &cx, "12a3.4");
    assert_eq!(s.text(), "1234", "sat has no point");
    let _ = press(&mut s, &cx, Press::Tool(Tool::Units));
    let _ = press(&mut s, &cx, Press::Unit(1));
    type_text(&mut s, &cx, "0.5.00000019");
    assert_eq!(s.text(), "0.50000001");
    let _ = press(&mut s, &cx, Press::Unit(2));
    assert_eq!(s.text(), "0.50000");
    let _ = press(&mut s, &cx, Press::Unit(0));
    assert_eq!(s.text(), "0");
}

/// Invariant: A digit typed on Units shows in the amount's tab and field and moves every unit's conversion.
/// Regression: A digit typed on Units drew nothing different, so the amount and its conversions never showed.
/// Owner: app
#[test]
fn a_digit_typed_on_units_shows_and_converts() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::new();
    let _ = press(&mut s, &cx, Press::Tool(Tool::Units));
    let shown = |s: &State| {
        faraday_app_test::with_show(|show| {
            let m = <Calculators as faraday_present::Present>::present(s, &cx.view, show);
            (
                m.amounts
                    .iter()
                    .map(|a| a.label.as_str().to_owned())
                    .collect::<Vec<_>>(),
                m.field.text.to_owned(),
                m.lines
                    .iter()
                    .map(|l| l.value.as_str().to_owned())
                    .collect::<Vec<_>>(),
            )
        })
    };
    let (tabs, field, lines) = shown(&s);
    assert_eq!(
        (tabs[0].as_str(), field.as_str(), lines[1].as_str()),
        ("0 sat", "", "0.00000000")
    );
    type_text(&mut s, &cx, "150");
    let (tabs, field, lines) = shown(&s);
    assert_eq!(tabs[0], "150 sat");
    assert_eq!(field, "150");
    assert_eq!(lines, ["150", "0.00000150", "0.00150", "1.50"]);
}

/// Invariant: Typing into Units stops at a thousand characters too, and an amount of that many digits reads as every satoshi there will be.
/// Regression: Units was exempt from the typing limit, so it took up to the field's cap, and its amount of twenty digits read as nothing.
/// Owner: app
#[test]
fn units_typing_stops_at_a_thousand_characters() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::new();
    let _ = press(&mut s, &cx, Press::Tool(Tool::Units));
    type_text(&mut s, &cx, &"9".repeat(TYPED_MAX + 5));
    assert_eq!(s.text().chars().count(), TYPED_MAX);
    assert_eq!(
        crate::units::sats(s.text(), 0),
        crate::MAX_SATS,
        "an amount that does not fit a u64 is not read as 0"
    );
}

/// Invariant: Units holds at most six amounts, the last cannot be removed, and the Result card is never Units'.
/// Regression: A seventh amount was added, the last removed, or Units opened a Result card.
/// Owner: app
#[test]
fn units_hold_six_amounts_and_never_the_last_removed() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::new();
    let _ = press(&mut s, &cx, Press::Tool(Tool::Units));
    for _ in 0..8 {
        let _ = press(&mut s, &cx, Press::AddAmount);
    }
    assert_eq!(s.entries().len(), crate::MAX_AMOUNTS);
    for _ in 0..8 {
        let _ = press(&mut s, &cx, Press::RemoveAmount(0));
    }
    assert_eq!(s.entries().len(), 1);
    type_text(&mut s, &cx, "5");
    let _ = press(&mut s, &cx, Press::Card(Card::Result));
    assert_eq!(s.card(), Card::Input);
}

/// Invariant: The Result card opens only with something typed.
/// Regression: The Result card opened over an empty field.
/// Owner: app
#[test]
fn the_result_card_waits_for_something_typed() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::new();
    let _ = press(&mut s, &cx, Press::Card(Card::Result));
    assert_eq!(s.card(), Card::Input);
    type_text(&mut s, &cx, "abc");
    let _ = press(&mut s, &cx, Press::Card(Card::Result));
    assert_eq!(s.card(), Card::Result);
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
    let mut s = State::new();
    let _ = press(&mut s, &cx, Press::Tool(Tool::Descriptor));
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
    let _ = Calculators::update(&mut s, late, &cx);
    assert_eq!(s.text(), "", "the answer to the first ask is dropped");
    let _ = Calculators::update(&mut s, live, &cx);
    assert_eq!(s.text(), "live");
    // Answered once: a repeated answer changes nothing.
    let again = answer(seen(press(&mut s, &cx, Press::File(ids[0]))), "once");
    let _ = Calculators::update(&mut s, again, &cx);
    assert_eq!(s.text(), "once");
}

/// Invariant: A key file of several keys gives a row for each, and a press on one puts its xpub, without the origin, in the field.
/// Regression: A key file of several keys filled the field with all of it, or with the origin the converter does not read.
/// Owner: app
#[test]
fn a_key_file_of_several_keys_gives_a_row_each() {
    let view = TestView::device().with_inbox_file("keys.txt", FileKind::Key);
    let cx = view.ctx();
    let id = cx.view.session.inbox()[0].id;
    let mut s = State::new();
    let _ = press(&mut s, &cx, Press::Tool(Tool::ConvertKey));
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
    let _ = Calculators::update(&mut s, m, &cx);
    assert_eq!(s.file_keys().len(), 2);
    assert_eq!(s.text(), "");
    let _ = press(&mut s, &cx, Press::FileKey(1));
    assert_eq!(s.text(), KEY_B);
}

/// Invariant: A scanned code that is a secret is named and nothing goes in; a plain one goes in; one over what a field takes is refused with a note.
/// Regression: A scanned seed went into a calculator's field, or a huge code filled it.
/// Owner: app
#[test]
fn a_scanned_secret_is_not_taken() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::new();
    let _ = press(&mut s, &cx, Press::Tool(Tool::Descriptor));
    let words = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let fx = seen(Calculators::update(
        &mut s,
        Msg::Scanned(SecretText::of(words)),
        &cx,
    ));
    assert_eq!(fx.notes.len(), 1);
    assert_eq!(s.text(), "");
    let fx = seen(Calculators::update(
        &mut s,
        Msg::Scanned(SecretText::of("wpkh(abc)")),
        &cx,
    ));
    assert!(fx.notes.is_empty());
    assert_eq!(s.text(), "wpkh(abc)");
    let big = "a".repeat(crate::FILL_MAX + 1);
    let fx = seen(Calculators::update(
        &mut s,
        Msg::Scanned(SecretText::of(&big)),
        &cx,
    ));
    assert_eq!(fx.notes.len(), 1);
    assert_eq!(s.text(), "wpkh(abc)");
    let _ = Said::TooLong;
}

/// Invariant: Take to Wallets asks the session only for a descriptor that is a wallet this device loads.
/// Regression: Take sent a descriptor that is no wallet to the session.
/// Owner: app
#[test]
fn take_asks_only_for_a_wallet() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::new();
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

/// Invariant: Escape clears the field and leaves.
/// Regression: Escape left a typed line behind in the calculator.
/// Owner: app
#[test]
fn escape_clears_and_leaves() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::new();
    type_text(&mut s, &cx, "abc");
    let fx = seen(Calculators::update(
        &mut s,
        Msg::Field(FieldMsg::Key(Key::Escape)),
        &cx,
    ));
    assert!(matches!(fx.outs.as_slice(), [Out::Leave]));
    assert_eq!(s.text(), "");
}

/// Invariant: A lock leaves nothing typed or worked out, and leaving the pages drops both.
/// Regression: A lock left a typed line or the digests of a mistyped secret in the app's state.
/// Owner: app
#[test]
fn a_lock_wipes_what_is_typed_and_what_it_worked_out() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::new();
    let _ = press(&mut s, &cx, Press::Tool(Tool::Encodings));
    type_text(&mut s, &cx, "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4");
    assert!(s.holds().typed);
    assert!(s.outcome().is_some());
    s.at_lock();
    let h = s.holds();
    assert!(!h.typed && !h.session && !h.kept);
    assert!(s.outcome().is_none() && s.text().is_empty());
    let mut s = State::new();
    type_text(&mut s, &cx, "abc");
    let _ = Calculators::notice(&mut s, &Notice::Left, &cx);
    assert!(s.text().is_empty() && s.outcome().is_none());
}

/// Invariant: An amount that would be more than every satoshi there will be reads as that many satoshi, in any unit.
/// Regression: A very long amount overflowed or read as more than 21 million bitcoin.
/// Owner: app
#[test]
fn an_amount_reads_at_most_every_satoshi_there_will_be() {
    assert_eq!(crate::units::sats("9999999999999999", 0), crate::MAX_SATS);
    // Twenty digits and more do not fit a u64: they are more than every satoshi, never none.
    assert_eq!(
        crate::units::sats("99999999999999999999", 0),
        crate::MAX_SATS
    );
    assert_eq!(crate::units::sats(&"9".repeat(40), 1), crate::MAX_SATS);
    assert_eq!(crate::units::sats("21000000.00000001", 1), crate::MAX_SATS);
    assert_eq!(crate::units::sats("21000000", 1), crate::MAX_SATS);
    assert_eq!(crate::units::sats("0.00000001", 1), 1);
}

/// Invariant: A policy that is not one is refused with the line that says so and what the compiler said.
/// Regression: A bad policy gave no line, or the line of a script that does not compile.
/// Owner: app
#[test]
fn the_miniscript_compiler_says_why_a_policy_is_refused() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::new();
    with(&mut s, &cx, Tool::Miniscript, "pk(");
    assert_eq!(s.outcome().and_then(|o| o.note), Some(Note::NotPolicy));
    let said = faraday_app_test::with_show(|show| {
        let model = <Calculators as faraday_present::Present>::present(&s, &cx.view, show);
        model.note.map(|t| t.as_str().to_owned())
    });
    assert!(said.is_some_and(|t| t.starts_with("Not a policy: ")));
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
    let mut s = State::new();
    with(&mut s, &cx, Tool::Miniscript, &format!("pk({fp})"));
    assert_eq!(s.outcome().and_then(|o| o.note), None);
    let descriptor = data(&s, Head::Descriptor).unwrap_or_default();
    assert!(descriptor.starts_with("wsh("), "{descriptor}");
    assert!(descriptor.contains(&fp) && descriptor.contains("/<0;1>/*"));
    assert_eq!(word(&s, Head::Wallet), Some(Word::OneThisDevice));
}

/// Invariant: A name in a policy that is no loaded key's fingerprint compiles as written, and the result says its keys still need their origins.
/// Regression: A name of a key that is not loaded was refused, or the result said it was a wallet this device holds.
/// Owner: app
#[test]
fn a_name_that_is_no_loaded_key_needs_its_origin() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::new();
    with(&mut s, &cx, Tool::Miniscript, "pk(deadbeef)");
    assert_eq!(s.outcome().and_then(|o| o.note), None);
    assert_eq!(word(&s, Head::Wallet), Some(Word::KeysNeedOrigins));
}

/// Invariant: A seed, a WIF and a TOTP link scanned into a calculator that takes codes are named as not used here and nothing goes in the field.
/// Regression: A scanned seed, key or one-time-password link went into the field of one of the three tools that take codes.
/// Owner: app
#[test]
fn a_seed_or_another_code_does_not_fill_the_field() {
    let view = TestView::device();
    let cx = view.ctx();
    for text in [
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
        "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn",
        "otpauth://totp/Scanned:me?secret=JBSWY3DPEHPK3PXP",
    ] {
        for tool in [Tool::ConvertKey, Tool::Descriptor, Tool::Miniscript] {
            let mut s = State::new();
            let _ = press(&mut s, &cx, Press::Tool(tool));
            let fx = seen(Calculators::update(
                &mut s,
                Msg::Scanned(SecretText::of(text)),
                &cx,
            ));
            assert_eq!(fx.notes.len(), 1, "{text}");
            assert_eq!(s.text(), "", "{text}");
        }
    }
}

/// Invariant: A change of the field's lines, caret or shift, which changes no text, does not work the calculator out again.
/// Regression: Every message to the field ran the calculator again, so a caret blink recompiled a policy.
/// Owner: app
#[test]
fn only_a_change_of_text_works_the_calculator_out_again() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::new();
    let _ = press(&mut s, &cx, Press::Tool(Tool::Hashes));
    type_text(&mut s, &cx, "abc");
    assert!(s.outcome().is_some());
    s.set_outcome(None);
    for m in [
        FieldMsg::Shift(true),
        FieldMsg::CaretDrawn(Some(true)),
        FieldMsg::Drawn(Vec::new()),
    ] {
        let _ = Calculators::update(&mut s, Msg::Field(m), &cx);
        assert!(s.outcome().is_none());
    }
    type_text(&mut s, &cx, "d");
    assert!(s.outcome().is_some());
}
