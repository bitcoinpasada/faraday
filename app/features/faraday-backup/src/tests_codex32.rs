//! Back up's codex32 item, by what a person typing back a set's strings would notice. The strings
//! are BIP 93's published vector 2 (the share set `NAME`, 2 of n, of the seed
//! `d1808e096b35b209ca12132b264662a5`).
//!
//! What the set's actions (Add a share, Replace, Rotate the set) make and refuse is in
//! `tests/codex32_set.rs`.

use faraday_app_test::{TestView, test_compute, with_show};
use faraday_bip::codex32::Codex32;
use faraday_bip::keys::Network;
use faraday_kernel::{AtLock, Ctx, Gate, Notice, StepFlow};
use faraday_keys::Keys;
use faraday_organisms::Offered;
use faraday_organisms::content::{Block, Organism};
use faraday_plan::codex32::{SECRET, index_of};
use faraday_plan::{Item, KeyForm, Medium, Piece, What, Writing, Written};
use faraday_port::event::Key;
use faraday_present::{FlowPress, ShowFlow};
use faraday_strings::EN;
use faraday_text::secret::SecretText;
use faraday_vault::codex32::{SetFacts, State};

use crate::tests::{Held, Run, begun_run, go_on, is_done, on, tell, wallet_of};
use crate::{BackUp, Out, Own, Press, Step, stick_name};

pub(crate) const SEED: [u8; 16] = [
    0xd1, 0x80, 0x8e, 0x09, 0x6b, 0x35, 0xb2, 0x09, 0xca, 0x12, 0x13, 0x2b, 0x26, 0x46, 0x62, 0xa5,
];
pub(crate) const SHARE_A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
pub(crate) const SHARE_C: &str = "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn";
/// The set's share `d`, which vector 2 gives as derived from the other two.
pub(crate) const SHARE_D: &str = "ms12namedll4f8jlh4e5vdvuldlfxu2jhdnlsm97xvenrxeg";
/// The set's secret, which vector 2 gives.
const THE_SECRET: &str = "ms12names6xqguzttxkeqnjsjzv4jv3nz5k3kwgsphuh6evw";
/// Another set's share (BIP 93's vector 4's identifier is `cash`): the header is not this set's.
const OF_ANOTHER_SET: &str = "ms13cashsllhdmn9m42vcsamx24zrxgs3qqjzqud4m0d6nln";

/// Index values of the strings placed: `a` and `c`; and of `d`, the next.
pub(crate) const A: usize = 29;
pub(crate) const C: usize = 24;
pub(crate) const D: usize = 13;

const ITEM: Item = Item::Codex32(0);

/// The facts of vector 2's set with these strings.
pub(crate) fn facts_of(strings: &[(u8, State)]) -> SetFacts {
    SetFacts {
        threshold: 2,
        identifier: *b"name",
        length: 48,
        unknown: 0,
        strings: strings.to_vec(),
    }
}

/// The key of vector 2's seed, with its 2 of n set of shares `a` and `c`, and its wallet.
pub(crate) fn held() -> Held {
    held_with(SEED, facts_of(&[(b'a', State::Made), (b'c', State::Made)]))
}

/// The key of `key_seed` with the set `facts`, and its wallet.
pub(crate) fn held_with(key_seed: [u8; 16], facts: SetFacts) -> Held {
    held_keeping(key_seed, facts, &[])
}

/// As [`held_with`], the session keeping `strings` of the set with the key.
pub(crate) fn held_keeping(key_seed: [u8; 16], facts: SetFacts, strings: &[&str]) -> Held {
    let c = test_compute();
    let mut keys = Keys::on(Network::Mainnet, true);
    let fp = keys.add_seed(c, &key_seed, "Vector").expect("a key");
    assert!(keys.set_codex32(0, Some(facts)));
    assert_eq!(keys.keep_codex32(c, 0, strings), strings.len());
    let path = "m/84'/0'/0'".parse().expect("a path");
    let xpub = keys.xpub_at(c, 0, &path).expect("an xpub");
    let descriptor = format!("wpkh([{fp}/84h/0h/0h]{xpub}/<0;1>/*)");
    Held::of(
        keys,
        vec![wallet_of("Spending", &descriptor, Network::Mainnet)],
    )
}

/// The shares of a 2 of 5 set of vector 2's seed under `identifier`, split with other randomness
/// than the vector's, by index.
#[expect(
    clippy::disallowed_methods,
    reason = "a mint: another set of the test's own seed"
)]
pub(crate) fn split_again(identifier: [u8; 4]) -> impl Fn(u8) -> String {
    use faraday_bip::codex32::symbols_for;
    let secret = Codex32::from_seed(2, identifier, &SEED).expect("a secret");
    let shares = secret.split(2, 5, &vec![9; symbols_for(16)]);
    let shares: Vec<String> = shares
        .expect("a split")
        .iter()
        .map(|s| s.encode().as_str().to_lowercase())
        .collect();
    move |index| {
        let of = shares.iter().find(|s| s.as_bytes()[8] == index);
        of.expect("a share at the index").clone()
    }
}

/// The checklist open on the codex32 item, the templates done before it.
pub(crate) fn codex_run(cx: &Ctx<'_>) -> Run {
    let mut state = begun_run(cx);
    let _ = go_on(&mut state, cx);
    let _ = tell(&mut state, cx, Own::Open(Item::Templates));
    let _ = go_on(&mut state, cx);
    assert_eq!(state.inner().at(), Step::Item(ITEM));
    state
}

/// The strings made here, as the plan's split answers with them.
fn made(state: &mut Run, cx: &Ctx<'_>, strings: &[(usize, &str)]) {
    let strings = strings.iter().map(|(j, s)| (*j, SecretText::of(s)));
    let strings = strings.collect();
    let _ = tell(state, cx, Own::StringsMade { seed: 0, strings });
}

/// `text` typed into the item's field, key by key.
pub(crate) fn type_text(state: &mut Run, cx: &Ctx<'_>, text: &str) {
    for ch in text.chars() {
        let _ = tell(state, cx, Own::StringKey(Key::Char(ch)));
    }
}

/// `whole` typed back for string `j`, as a person copies it from the paper past `ms1`.
fn type_back(state: &mut Run, cx: &Ctx<'_>, j: usize, whole: &str) {
    let _ = tell(state, cx, Own::OpenString(j));
    type_text(state, cx, &whole[3..]);
}

/// The blocks of the open item's card, each read by `read`.
fn card<T>(
    state: &Run,
    cx: &Ctx<'_>,
    read: impl Fn(Block<'_, FlowPress<Step, Press>>) -> Vec<T>,
) -> Vec<T> {
    with_show(|show| {
        let blocks = state.inner().card(&cx.view, show).0;
        blocks.into_iter().flat_map(&read).collect()
    })
}

/// Every line of the item's card: what it says and the rows' state.
pub(crate) fn lines(state: &Run, cx: &Ctx<'_>) -> Vec<String> {
    card(state, cx, |b| match b {
        Block::Good(c) | Block::Caution(c) | Block::Lost(c) => vec![c.text.as_str().to_owned()],
        Block::Rows(rows) => rows
            .iter()
            .map(|r| r.supporting.as_str().to_owned())
            .collect(),
        _ => Vec::new(),
    })
}

/// Whether the card says `line`.
pub(crate) fn says(state: &Run, cx: &Ctx<'_>, line: &str) -> bool {
    lines(state, cx).iter().any(|l| l == line)
}

/// Every press the item's card draws, with whether it is offered (or drawn refused).
pub(crate) fn presses(state: &Run, cx: &Ctx<'_>) -> Vec<(Press, bool)> {
    let read = |o: Offered<FlowPress<Step, Press>>| match o {
        Offered::Yes(FlowPress::Own(p)) => Some((p, true)),
        Offered::Refused(FlowPress::Own(p), _) => Some((p, false)),
        _ => None,
    };
    card(state, cx, |b| match b {
        Block::Buttons(list) => list.into_iter().filter_map(|b| read(b.offered)).collect(),
        Block::Rows(rows) => rows.into_iter().filter_map(|r| read(r.offered)).collect(),
        _ => Vec::new(),
    })
}

/// Whether the card offers `press`.
pub(crate) fn offers(state: &Run, cx: &Ctx<'_>, press: Press) -> bool {
    presses(state, cx).contains(&(press, true))
}

/// Whether the card draws `press`, offered or refused.
pub(crate) fn draws(state: &Run, cx: &Ctx<'_>, press: Press) -> bool {
    presses(state, cx).iter().any(|(p, _)| *p == press)
}

/// The values the card's reveal shows, a mask while it is shut.
fn revealed(state: &Run, cx: &Ctx<'_>) -> Vec<String> {
    card(state, cx, |b| match b {
        Block::Reveal(r) => r.rows().map(|(_, v)| v.to_owned()).collect(),
        _ => Vec::new(),
    })
}

/// Show (or Hide) pressed on string `j`: the gate it asks, if it asks.
fn show(state: &mut Run, cx: &Ctx<'_>, j: usize) -> Option<Gate> {
    match tell(state, cx, Own::ShowString(j)).outs.as_slice() {
        [Out::Reveal(gate)] => Some(*gate),
        [] => None,
        _ => panic!("Show asks once at most"),
    }
}

/// The device check's answer to `gate`, as the wallets area routes it.
fn cleared(state: &mut Run, cx: &Ctx<'_>, gate: Gate) {
    let answer = faraday_kernel::reveal::Answer::cleared(gate);
    let _ = tell(state, cx, Own::Revealed(answer));
}

/// String `j` made here, read off the page once its Show is cleared; none where nothing is made
/// there.
pub(crate) fn read_made(state: &mut Run, cx: &Ctx<'_>, j: usize) -> Option<String> {
    let _ = tell(state, cx, Own::OpenString(j));
    let gate = show(state, cx, j)?;
    cleared(state, cx, gate);
    revealed(state, cx).pop()
}

/// How many strings the list reads as not checked, skipped and checked.
fn read(state: &mut Run, cx: &Ctx<'_>) -> [usize; 3] {
    let _ = tell(state, cx, Own::StringList);
    let said = lines(state, cx);
    [EN.c32_not_checked, EN.c32_skipped, EN.c32_checked]
        .map(|state| said.iter().filter(|l| *l == state).count())
}

/// Invariant: A string typed back is accepted only when it is the one asked for: one with a character mistyped, of a set of another threshold or name, or of this set at another index is not, nor, where the string was made here, any other valid string at its index.
/// Regression: Only the checksum was read, so a valid string of any set was taken for the one asked.
/// Owner: app
#[test]
fn a_valid_string_that_is_not_the_one_asked_is_not_accepted() {
    let view = TestView::device();
    let held = held();
    let cx = on(&view, &held);
    let mut state = codex_run(&cx);
    let accepted = |state: &mut Run, string: &str| {
        let _ = tell(state, &cx, Own::StringList);
        type_back(state, &cx, A, string);
        card(state, &cx, |b| match b {
            Block::Good(_) => vec![true],
            Block::Caution(_) => vec![false],
            _ => Vec::new(),
        })
    };
    let mistyped = SHARE_A.replace("320z", "32qz");
    let renamed = split_again(*b"cash")(b'a');
    let older = split_again(*b"name")(b'a');
    for other in [&mistyped, OF_ANOTHER_SET, &renamed, SHARE_C] {
        assert_eq!(accepted(&mut state, other), [false], "{other}");
    }
    assert_eq!(accepted(&mut state, &older), [true]);
    assert_eq!(accepted(&mut state, SHARE_A), [true]);
    made(&mut state, &cx, &[(A, SHARE_A)]);
    assert_eq!(accepted(&mut state, &older), [false]);
    assert_eq!(accepted(&mut state, SHARE_A), [true]);
}

/// Invariant: Strings typed back that rebuild the key are checked and the item is done once every string on paper is; one share of a set of two proves nothing alone.
/// Regression: Typing a string back never marked it, so the item could not be finished.
/// Owner: app
#[test]
fn strings_that_rebuild_the_key_finish_the_item() {
    let view = TestView::device();
    let held = held();
    let cx = on(&view, &held);
    let mut state = codex_run(&cx);
    type_back(&mut state, &cx, A, SHARE_A);
    let _ = go_on(&mut state, &cx);
    assert_eq!(read(&mut state, &cx), [2, 0, 0]);
    type_back(&mut state, &cx, C, SHARE_C);
    let _ = go_on(&mut state, &cx);
    assert_eq!(read(&mut state, &cx), [0, 0, 2]);
    assert!(is_done(&state, ITEM));
    assert!(says(&state, &cx, EN.c32_rebuilds));
}

/// Invariant: Strings of the set that do not rebuild this key prove nothing: none is checked, the item stays undone and the card says they rebuild another key.
/// Regression: A string was counted as checked by its header and checksum alone, so the paper of another seed's set passed.
/// Owner: app
#[test]
fn strings_that_rebuild_another_key_check_nothing() {
    let view = TestView::device();
    let mut other = SEED;
    other[0] ^= 1;
    let held = held_with(other, facts_of(&[(b'a', State::Made), (b'c', State::Made)]));
    let cx = on(&view, &held);
    let mut state = codex_run(&cx);
    for (j, string) in [(A, SHARE_A), (C, SHARE_C)] {
        type_back(&mut state, &cx, j, string);
        let _ = go_on(&mut state, &cx);
    }
    assert_eq!(read(&mut state, &cx), [2, 0, 0]);
    assert!(!is_done(&state, ITEM));
    assert!(says(&state, &cx, EN.c32_rebuilds_not));
}

/// Invariant: A share is never proved by the secret: with the secret typed back and checked, one share beside it waits for another share.
/// Regression: The secret stood in the base of a share's proof, so any one share beside it passed.
/// Owner: app
#[test]
fn a_share_is_never_proved_by_the_secret() {
    let view = TestView::device();
    let held = held_with(
        SEED,
        facts_of(&[
            (b's', State::Made),
            (b'a', State::Made),
            (b'c', State::Made),
        ]),
    );
    let cx = on(&view, &held);
    let mut state = codex_run(&cx);
    for (j, string, checked) in [(SECRET, THE_SECRET, 1), (A, SHARE_A, 1), (C, SHARE_C, 3)] {
        type_back(&mut state, &cx, j, string);
        let _ = go_on(&mut state, &cx);
        assert_eq!(read(&mut state, &cx)[2], checked);
    }
}

/// Invariant: A scanned copy counts as checked only when it equals a string made here; a valid string of the set that was not made here is not checked by a scan.
/// Regression: Any scan that held was marked checked, so a Codex32QR of a string never made passed.
/// Owner: app
#[test]
fn a_scan_counts_only_for_a_string_made_here() {
    let view = TestView::device();
    let held = held();
    let cx = on(&view, &held);
    let mut state = codex_run(&cx);
    let scan = |state: &mut Run| {
        let _ = tell(state, &cx, Own::OpenString(A));
        // A Codex32QR holds the string in capitals.
        let text = SecretText::of(&SHARE_A.to_uppercase());
        let _ = tell(state, &cx, Own::StringScanned(text));
        read(state, &cx)[2]
    };
    assert_eq!(scan(&mut state), 0);
    made(&mut state, &cx, &[(A, SHARE_A), (C, SHARE_C)]);
    assert_eq!(scan(&mut state), 1);
}

/// Invariant: Skip asks first and skips only on the second press, of each string anew; a skipped string reads Skipped and lets the item finish.
/// Regression: One press of Skip went on, so a string was left unchecked by a stray tap.
/// Owner: app
#[test]
fn skip_asks_first_and_the_second_press_skips() {
    let view = TestView::device();
    let held = held();
    let cx = on(&view, &held);
    let mut state = codex_run(&cx);
    let _ = tell(&mut state, &cx, Own::OpenString(A));
    // The second press skips string A and opens the next, which asks again before it skips.
    for skipped in [0, 1] {
        let _ = tell(&mut state, &cx, Own::StringSkip);
        assert!(says(&state, &cx, EN.codex32_skip_caution));
        assert!(!is_done(&state, ITEM));
        let _ = tell(&mut state, &cx, Own::StringSkip);
        assert_eq!(is_done(&state, ITEM), skipped == 1);
    }
    assert_eq!(read(&mut state, &cx), [0, 2, 0]);
}

/// Invariant: Each string reads Not checked until it is dealt with, Skipped once skipped and Checked once proved, a skipped one typed back later too, and the strings proved before another item was opened still prove the one typed after.
/// Regression: A string typed back, skipped or made here read with another's status, and strings proved before another item was opened no longer counted, so the last string of a set proved nothing alone (main dd51f1b9c).
/// Owner: app
#[test]
fn each_string_reads_as_it_is_and_its_proof_outlives_another_item() {
    let view = TestView::device();
    let held = held_with(
        SEED,
        facts_of(&[
            (b'a', State::Made),
            (b'c', State::Made),
            (b'd', State::Made),
        ]),
    );
    let cx = on(&view, &held);
    let mut state = codex_run(&cx);
    let back = |state: &mut Run| {
        let _ = tell(state, &cx, Own::Open(Item::Templates));
        let _ = tell(state, &cx, Own::Open(ITEM));
        assert_eq!(state.inner().at(), Step::Item(ITEM));
    };
    assert_eq!(read(&mut state, &cx), [3, 0, 0]);
    let _ = tell(&mut state, &cx, Own::OpenString(D));
    let _ = tell(&mut state, &cx, Own::StringSkip);
    let _ = tell(&mut state, &cx, Own::StringSkip);
    assert_eq!(read(&mut state, &cx), [2, 1, 0]);
    back(&mut state);
    for (j, string) in [(A, SHARE_A), (C, SHARE_C)] {
        type_back(&mut state, &cx, j, string);
        let _ = go_on(&mut state, &cx);
    }
    assert_eq!(read(&mut state, &cx), [0, 1, 2]);
    back(&mut state);
    type_back(&mut state, &cx, D, SHARE_D);
    let _ = go_on(&mut state, &cx);
    assert_eq!(read(&mut state, &cx), [0, 0, 3]);
}

/// Invariant: A lock wipes every string the item holds, made or typed back, and the backup with them.
/// Regression: The item's strings lived outside the lock's reach and stayed in memory after it.
/// Owner: app
#[test]
fn a_lock_wipes_the_strings_the_item_holds() {
    let view = TestView::device();
    let held = held();
    let cx = on(&view, &held);
    let strings: [fn(&mut Run, &Ctx<'_>); 3] = [
        |state, cx| made(state, cx, &[(A, SHARE_A)]),
        |state, cx| type_back(state, cx, C, &SHARE_C[..20]),
        |state, cx| {
            type_back(state, cx, C, SHARE_C);
            let _ = go_on(state, cx);
        },
    ];
    for give in strings {
        let mut state = codex_run(&cx);
        assert!(!state.holds().typed);
        give(&mut state, &cx);
        assert!(state.holds().typed);
        state.at_lock();
        assert!(!state.holds().any());
    }
}

/// Invariant: A page left keeps the strings typed back for the return: with them the string typed after proves the set.
/// Regression: The item's strings were gone when the person came back to the backup, so every string was to be typed again.
/// Owner: app
#[test]
fn a_page_left_keeps_the_strings_the_item_holds() {
    use faraday_kernel::Feature;
    let view = TestView::device();
    let held = held();
    let cx = on(&view, &held);
    let mut state = codex_run(&cx);
    type_back(&mut state, &cx, A, SHARE_A);
    let _ = go_on(&mut state, &cx);
    let _ = <BackUp as Feature>::notice(&mut state, &Notice::Left, &cx);
    state.hide();
    type_back(&mut state, &cx, C, SHARE_C);
    let _ = go_on(&mut state, &cx);
    assert!(is_done(&state, ITEM));
}

/// Invariant: A codex32 string is written to a stick as `codex32-{fingerprint}-{index}.txt` and its Codex32QR as `codex32qr-{fingerprint}-{index}.png`, in lower case, and a copy on paper has no file name.
/// Regression: The fingerprint was written as given, in capitals, so the file a stick was read for was never found by the name made for it.
/// Owner: app
#[test]
fn a_string_is_written_to_a_stick_under_its_lower_case_name() {
    let of = |writing, medium| {
        What::Written(Written {
            form: KeyForm::Codex32,
            seed: 0,
            piece: Piece::Part(A),
            writing,
            medium,
        })
    };
    let name = |w| stick_name(w, "A1B2C3D4", A).map(|t| t.as_str().to_owned());
    assert_eq!(
        name(of(Writing::Codex32String, Medium::File)).as_deref(),
        Some("codex32-a1b2c3d4-a.txt")
    );
    assert_eq!(
        name(of(Writing::Codex32Qr, Medium::File)).as_deref(),
        Some("codex32qr-a1b2c3d4-a.png")
    );
    assert_eq!(name(of(Writing::Codex32String, Medium::Paper)), None);
}

/// Invariant: A string made here shows as a Codex32QR to copy by hand only once the device check cleared it, 29 squares a side with a block marked from the grid's own presses, and goes back to text and away with Hide.
/// Regression: The code was drawn from the string as soon as the chip was pressed, before the device check cleared the string.
/// Owner: app
#[test]
fn a_codex32qr_to_copy_is_drawn_only_after_the_device_check() {
    let view = TestView::device();
    let held = held();
    let cx = on(&view, &held);
    let mut state = codex_run(&cx);
    made(&mut state, &cx, &[(A, SHARE_A)]);
    let _ = tell(&mut state, &cx, Own::OpenString(A));
    // The grid drawn: its side, the block marked and whether it goes by rows, with its presses.
    let grid = |state: &Run| {
        card(state, &cx, |b| match b {
            Block::Part(Organism::QrGrid(m)) => {
                let presses = [(m.pick)(7), (m.mode)(true)];
                vec![((m.code.size(), m.pin, m.rows), presses)]
            }
            _ => Vec::new(),
        })
        .pop()
    };
    // Before the check cleared the string there is no chip and a press draws nothing.
    assert!(!draws(&state, &cx, Press::Qr));
    let _ = tell(&mut state, &cx, Own::Qr);
    assert!(grid(&state).is_none());
    let gate = show(&mut state, &cx, A).expect("Show asks the device check");
    cleared(&mut state, &cx, gate);
    assert!(offers(&state, &cx, Press::Qr));
    let _ = tell(&mut state, &cx, Own::Qr);
    let (drawn, [block, rows]) = grid(&state).expect("the grid");
    assert_eq!(drawn, (29, 0, false));
    for (press, marked) in [(block, (29, 7, false)), (rows, (29, 0, true))] {
        let FlowPress::Own(p) = press else {
            panic!("an own press")
        };
        let _ = tell(&mut state, &cx, Own::from(p));
        assert_eq!(grid(&state).map(|g| g.0), Some(marked));
    }
    assert!(show(&mut state, &cx, A).is_none());
    assert!(grid(&state).is_none());
}

/// Invariant: A string made here is drawn only on the device check's answer to its own Show, and only while it is the string at hand: an answer that comes after another string or the list was opened shows nothing, and a string shown is masked again by its Hide, by opening the list or another item, by the strings being made again, by a hide over the page or by a lock.
/// Regression: The answer opened the string asked whatever string was then at hand, any answer of the device check opened it, or a string once shown came back with no device check after the list, another item, a new set, a hide or a lock.
/// Owner: app
#[test]
fn a_string_shows_only_while_it_is_the_one_at_hand() {
    let view = TestView::device();
    let held = held();
    let cx = on(&view, &held);
    let both = [(A, SHARE_A), (C, SHARE_C)];
    let mut state = codex_run(&cx);
    made(&mut state, &cx, &both);
    let open = |state: &mut Run, j: usize| {
        let _ = tell(state, &cx, Own::OpenString(j));
    };
    let shown = |state: &Run| {
        let values = revealed(state, &cx);
        values.iter().any(|v| v == SHARE_A || v == SHARE_C)
    };
    // Masked until the answer to its own ask: another ask's answer, or the copy items' part's,
    // shows nothing.
    open(&mut state, A);
    let gate = show(&mut state, &cx, A).expect("Show asks the device check");
    for other in [gate.get().wrapping_add(8), gate.get() & !7] {
        cleared(&mut state, &cx, Gate::app(other));
        assert!(!shown(&state));
    }
    cleared(&mut state, &cx, gate);
    assert!(shown(&state), "the answer shows the string");
    // Hide, the same control, masks it and asks nothing; the old answer opens nothing.
    assert!(show(&mut state, &cx, A).is_none());
    assert!(!shown(&state));
    cleared(&mut state, &cx, gate);
    assert!(!shown(&state));
    // Asked on A, then C opened before the answer: nothing shows, there or on A.
    let gate = show(&mut state, &cx, A).expect("Show asks again");
    open(&mut state, C);
    cleared(&mut state, &cx, gate);
    assert!(!shown(&state));
    open(&mut state, A);
    assert!(!shown(&state));
    // Shown, then each way it is put away, and A at hand again: masked.
    type PutAway = fn(&mut Run, &Ctx<'_>);
    let ways: [(&str, PutAway); 5] = [
        ("the list", |state, cx| {
            let _ = tell(state, cx, Own::StringList);
        }),
        ("another item", |state, cx| {
            let _ = tell(state, cx, Own::Open(Item::Templates));
            let _ = tell(state, cx, Own::Open(ITEM));
        }),
        ("the strings made again", |state, cx| {
            made(state, cx, &[(A, SHARE_A), (C, SHARE_C)]);
        }),
        ("a hide over the page", |state, _| state.hide()),
        ("a lock", |state, _| state.at_lock()),
    ];
    for (way, put_away) in ways {
        let gate = show(&mut state, &cx, A).expect("Show asks");
        cleared(&mut state, &cx, gate);
        assert!(shown(&state));
        put_away(&mut state, &cx);
        assert!(!shown(&state), "{way}");
        open(&mut state, A);
        assert!(!shown(&state), "{way}");
    }
}

/// Invariant: A set that is not split (the secret alone) draws no Add a share, Rotate or Replace.
/// Regression: The three were drawn for every codex32 item, so a lone secret was offered a rotation that would destroy its only string.
/// Owner: app
#[test]
fn a_set_that_is_not_split_draws_no_set_actions() {
    let view = TestView::device();
    let alone = SetFacts {
        threshold: 0,
        ..facts_of(&[(b's', State::Made)])
    };
    let drawn = |facts: SetFacts, j: usize| {
        let held = held_with(SEED, facts);
        let cx = on(&view, &held);
        let mut state = codex_run(&cx);
        let list = [Press::SetAdd, Press::SetRotate].map(|p| draws(&state, &cx, p));
        let _ = tell(&mut state, &cx, Own::OpenString(j));
        assert!(draws(&state, &cx, Press::StringSkip), "the string is open");
        (list, draws(&state, &cx, Press::SetReplace(j)))
    };
    assert_eq!(drawn(alone, SECRET), ([false; 2], false));
    let split = facts_of(&[(b'a', State::Made), (b'c', State::Made)]);
    assert_eq!(drawn(split, A), ([true; 2], true));
}

/// The index value of `c`.
pub(crate) fn index(c: u8) -> usize {
    index_of(c).expect("an index")
}
