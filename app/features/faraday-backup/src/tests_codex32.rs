//! Back up's codex32 item, by what a person typing back a set's strings would notice. The strings
//! are BIP 93's published vector 2 (the share set `NAME`, 2 of n, of the seed
//! `d1808e096b35b209ca12132b264662a5`).
//!
//! Add a share, Replace and Rotate the set are offered with a vault open, which keeps the plan
//! they change (`vault_view`); the tests of what they do below drive the item's update by `own`.
//! Their presses from the card's own controls are in `tests/codex32_set.rs`.

use faraday_app_test::{TestView, changed, seen, test_compute, with_show};
use faraday_bip::codex32::Codex32;
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{Change, Done, NoRandomness, Read, WalletSource, WalletView};
use faraday_kernel::shared::AnyChange;
use faraday_kernel::{AtLock, Ctx, Done as Answer, FlowMsg, Gate, ScanFor, StepFlow, WalletId};
use faraday_keys::Keys;
use faraday_organisms::content::{Block, Organism};
use faraday_plan::{Item, KeyForm, Medium, Piece, What, Writing, Written};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_present::FlowPress;
use faraday_present::ShowFlow;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::codex32::{SetFacts, State};

use crate::codex32::set::{Note, SetStep};
use crate::tests::{Held, Pressing, Run, Seen, checklist, checklist_run, drawn, on, press_drawn};
use crate::{BackUp, Mark, Out, Own, Press, stick_name};

pub(crate) const SEED: [u8; 16] = [
    0xd1, 0x80, 0x8e, 0x09, 0x6b, 0x35, 0xb2, 0x09, 0xca, 0x12, 0x13, 0x2b, 0x26, 0x46, 0x62, 0xa5,
];
pub(crate) const SHARE_A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
pub(crate) const SHARE_C: &str = "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn";
/// The set's share `d`, which vector 2 gives as derived from the other two.
const SHARE_D: &str = "ms12namedll4f8jlh4e5vdvuldlfxu2jhdnlsm97xvenrxeg";
/// Another set's share (BIP 93's vector 4's identifier is `cash`): the header is not this set's.
const OF_ANOTHER_SET: &str = "ms13cashsllhdmn9m42vcsamx24zrxgs3qqjzqud4m0d6nln";

/// The key of vector 2's seed, with its 2 of n set of shares `a` and `c`, and its wallet.
pub(crate) fn held(key_seed: [u8; 16]) -> Held {
    held_with(
        key_seed,
        SetFacts {
            threshold: 2,
            identifier: *b"name",
            length: 48,
            unknown: 0,
            strings: vec![(b'a', State::Made), (b'c', State::Made)],
        },
    )
}

/// The key of `key_seed` with the set `facts`, and its wallet.
pub(crate) fn held_with(key_seed: [u8; 16], facts: SetFacts) -> Held {
    held_keeping(key_seed, facts, &[])
}

/// As [`held_with`], the session keeping `strings` of the set with the key.
fn held_keeping(key_seed: [u8; 16], facts: SetFacts, strings: &[&str]) -> Held {
    let c = test_compute();
    let mut keys = Keys::on(Network::Mainnet, true);
    let fp = keys.add_seed(c, &key_seed, "Vector").expect("a key");
    assert!(keys.set_codex32(0, Some(facts)));
    assert_eq!(keys.keep_codex32(c, 0, strings), strings.len());
    let path = "m/84'/0'/0'";
    let derivation: faraday_bip::bitcoin::bip32::DerivationPath = path.parse().expect("a path");
    let xpub = keys.xpub_at(c, 0, &derivation).expect("an xpub");
    let descriptor = format!("wpkh([{fp}/84h/0h/0h]{xpub}/<0;1>/*)");
    let policy = WalletPolicy::parse_any(c, &descriptor).expect("a wallet");
    Held::of(
        keys,
        vec![WalletView {
            id: WalletId::minted(0),
            name: Text::of("Spending"),
            policy,
            source: WalletSource::Made,
            checked: true,
            network: Network::Mainnet,
            ticks: Vec::new(),
        }],
    )
}

/// The checklist open on the codex32 item, the templates done before it.
pub(crate) fn on_codex(cx: &Ctx<'_>) -> BackUp {
    let mut flow = checklist(cx);
    assert_eq!(flow.rows()[0].item, Item::Templates);
    let _ = flow.own(Own::Open(Item::Templates), cx);
    let _ = flow.own(Own::Next(Item::Templates), cx);
    assert_eq!(flow.open_codex(), Some(0));
    flow
}

/// A device with one vault open, which keeps no plan yet: where the set's actions keep what they
/// make.
pub(crate) fn vault_view() -> TestView {
    TestView::device().with_vaults(Box::new(crate::tests_plan::empty_shelf()))
}

/// The one change `fx` asks, a draw, with how many bytes it asks and the answer to it as the
/// flow's own message.
pub(crate) fn draw_asked(
    mut fx: Seen,
) -> (
    usize,
    impl FnOnce(Result<Bytes, NoRandomness>) -> Own + use<>,
) {
    assert_eq!(fx.changes.len(), 1, "one change asked");
    let (any, reply) = changed(fx.changes.remove(0));
    let AnyChange::Session(Change::Draw(draw)) = any else {
        panic!("a draw asked")
    };
    (draw.n, move |got| {
        match reply(Answer::Session(Done::Draw(got))).0 {
            FlowMsg::Own(m) => m,
            _ => panic!("the flow's own message"),
        }
    })
}

fn type_in(flow: &mut BackUp, cx: &Ctx<'_>, whole: &str) {
    for ch in whole.chars().skip(3) {
        let _ = flow.own(Own::StringKey(Key::Char(ch)), cx);
    }
}

/// Every line of the item's card: the found line and the rows' state.
pub(crate) fn lines(flow: &BackUp, cx: &Ctx<'_>) -> Vec<String> {
    with_show(|show| {
        let mut out = Vec::new();
        for block in flow.card(&cx.view, show).0 {
            match block {
                Block::Good(c) | Block::Caution(c) | Block::Lost(c) => {
                    out.push(c.text.as_str().to_owned());
                }
                Block::Rows(rows) => {
                    out.extend(rows.iter().map(|r| r.supporting.as_str().to_owned()));
                }
                _ => {}
            }
        }
        out
    })
}

fn done(flow: &BackUp) -> bool {
    flow.rows()
        .iter()
        .any(|r| r.item == Item::Codex32(0) && r.done)
}

/// Index values of the strings placed: `a` and `c`.
pub(crate) const A: usize = 29;
pub(crate) const C: usize = 24;
const D: usize = 13;

/// Invariant: The vector's strings are valid codex32 strings of one set, the seed's own.
/// Regression: A mistyped constant would make every test below pass for the wrong reason.
/// Owner: app
#[test]
fn the_vector_strings_are_a_set_of_the_seed() {
    let a = Codex32::parse(SHARE_A).expect("share a");
    let c = Codex32::parse(SHARE_C).expect("share c");
    assert_eq!((a.threshold(), a.identifier()), (2, *b"name"));
    assert_eq!(faraday_plan::codex32::index_of(a.share_index()), Some(A));
    assert_eq!(faraday_plan::codex32::index_of(c.share_index()), Some(C));
    assert!(Codex32::parse(OF_ANOTHER_SET).is_ok());
    // Both are the set of the seed under test, not only valid strings.
    let held = held(SEED);
    assert_eq!(
        held.keys().codex32_rebuilds(test_compute(), 0, &[a, c]),
        Some(true)
    );
}

/// Invariant: A string typed back is checked only at its full length: a string one character short is neither accepted nor refused, and the last character brings its verdict.
/// Regression: The check ran on every key, so a half-typed string was refused as a failed checksum before it was finished.
/// Owner: app
#[test]
fn a_string_is_checked_only_at_full_length() {
    let view = TestView::device();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    let _ = flow.own(Own::OpenString(A), &cx);
    type_in(&mut flow, &cx, &SHARE_A[..SHARE_A.len() - 1]);
    assert!(
        lines(&flow, &cx)
            .iter()
            .all(|l| !l.to_lowercase().contains("checksum") && !l.contains("Box"))
    );
    let _ = flow.own(Own::StringKey(Key::Char('m')), &cx);
    assert!(
        lines(&flow, &cx)
            .iter()
            .any(|l| l.starts_with("A") && l.contains("checksum holds"))
    );
}

/// Invariant: A string of another set, or of this set at another index than the one open, is not accepted, and the card names the box that is not this set's.
/// Regression: Only the checksum was read, so a valid string of any set was taken for the one asked.
/// Owner: app
#[test]
fn a_valid_string_that_is_not_this_sets_is_refused_by_box() {
    let view = TestView::device();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    let _ = flow.own(Own::OpenString(A), &cx);
    type_in(&mut flow, &cx, OF_ANOTHER_SET);
    let said = lines(&flow, &cx);
    assert!(said.iter().any(|l| l.starts_with("Box 4")), "{said:?}");
    let _ = flow.own(Own::StringList, &cx);
    let _ = flow.own(Own::OpenString(A), &cx);
    type_in(&mut flow, &cx, SHARE_C);
    let said = lines(&flow, &cx);
    assert!(said.iter().any(|l| l.starts_with("Box 9")), "{said:?}");
    assert!(!done(&flow));
}

/// Invariant: Strings typed back that rebuild the key are checked and the item is done once every string on paper is.
/// Regression: Typing a string back never marked it, so the item could not be finished.
/// Owner: app
#[test]
fn strings_that_rebuild_the_key_finish_the_item() {
    let view = TestView::device();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    let _ = flow.own(Own::OpenString(A), &cx);
    type_in(&mut flow, &cx, SHARE_A);
    let _ = flow.own(Own::StringNext, &cx);
    // One share of a 2 of n set proves nothing alone: it waits for the second.
    assert!(!done(&flow));
    let _ = flow.own(Own::OpenString(C), &cx);
    type_in(&mut flow, &cx, SHARE_C);
    let _ = flow.own(Own::StringNext, &cx);
    assert!(done(&flow));
    assert!(lines(&flow, &cx).iter().any(|l| l == EN.c32_rebuilds));
}

/// Invariant: Strings of the set that do not rebuild this key prove nothing: none is checked, the item stays undone and the card says they rebuild another key.
/// Regression: A string was counted as checked by its header and checksum alone, so the paper of another seed's set passed.
/// Owner: app
#[test]
fn strings_that_rebuild_another_key_check_nothing() {
    let view = TestView::device();
    let mut other = SEED;
    other[0] ^= 1;
    let held = held(other);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    let _ = flow.own(Own::OpenString(A), &cx);
    type_in(&mut flow, &cx, SHARE_A);
    let _ = flow.own(Own::StringNext, &cx);
    let _ = flow.own(Own::OpenString(C), &cx);
    type_in(&mut flow, &cx, SHARE_C);
    let _ = flow.own(Own::StringNext, &cx);
    assert!(!done(&flow));
    assert!(lines(&flow, &cx).iter().any(|l| l == EN.c32_rebuilds_not));
    assert!(lines(&flow, &cx).iter().all(|l| l != EN.c32_checked));
}

/// Invariant: A share is never proved by the secret: with the secret among the strings given, the shares still need `need` of their own to count.
/// Regression: The secret stood in the base of a share's proof, so one share beside it passed.
/// Owner: app
#[test]
fn a_share_is_never_proved_by_the_secret() {
    let secret = "ms12names6xqguzttxkeqnjsjzv4jv3nz5k3kwgsphuh6evw";
    let proof = crate::prove(2, 0, &[secret], &[SHARE_A], |_| Some(true));
    assert!(proof.proved.is_empty() && !proof.failed);
    let proof = crate::prove(2, 0, &[], &[SHARE_A, SHARE_C], |_| Some(true));
    assert_eq!(proof.proved, vec![0, 1]);
}

/// Invariant: A scanned copy counts as checked only when it equals a string made here; a valid string of the set that was not made here is not checked by a scan.
/// Regression: Any scan that held was marked checked, so a Codex32QR of a string never made passed.
/// Owner: app
#[test]
fn a_scan_counts_only_for_a_string_made_here() {
    let view = TestView::device();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    let _ = flow.own(Own::OpenString(A), &cx);
    let _ = flow.own(Own::StringScanned(SecretText::of(SHARE_A)), &cx);
    let _ = flow.own(Own::StringList, &cx);
    assert!(lines(&flow, &cx).iter().all(|l| l != EN.c32_checked));
    let made = vec![(A, SecretText::of(SHARE_A)), (C, SecretText::of(SHARE_C))];
    let _ = flow.own(
        Own::StringsMade {
            seed: 0,
            strings: made,
        },
        &cx,
    );
    let _ = flow.own(Own::OpenString(A), &cx);
    // The scan reads in either case.
    let _ = flow.own(
        Own::StringScanned(SecretText::of(&SHARE_A.to_uppercase())),
        &cx,
    );
    let _ = flow.own(Own::StringList, &cx);
    let said = lines(&flow, &cx);
    assert_eq!(
        said.iter().filter(|l| *l == EN.c32_checked).count(),
        1,
        "{said:?}"
    );
}

/// Invariant: Skip asks first and skips only on the second press; a skipped string reads Skipped and lets the item finish.
/// Regression: One press of Skip went on, so a string was left unchecked by a stray tap.
/// Owner: app
#[test]
fn skip_asks_first_and_the_second_press_skips() {
    let view = TestView::device();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    let _ = flow.own(Own::OpenString(A), &cx);
    let _ = flow.own(Own::StringSkip, &cx);
    assert!(!done(&flow));
    assert!(flow.codex().item(0).is_some_and(|s| s.skip_asked()));
    // The second press skips string A and opens the next, which asks again before it skips.
    let _ = flow.own(Own::StringSkip, &cx);
    assert!(!done(&flow));
    let _ = flow.own(Own::StringSkip, &cx);
    assert!(!done(&flow));
    let _ = flow.own(Own::StringSkip, &cx);
    assert!(done(&flow));
    let _ = flow.own(Own::StringList, &cx);
    assert!(lines(&flow, &cx).iter().any(|l| l == EN.c32_skipped));
}

/// Invariant: Each string reads Not checked until it is dealt with, Skipped once skipped and Checked once proved, a skipped one typed back later too, and the strings proved before another item was opened still prove the one typed after.
/// Regression: A string typed back, skipped or made here read with another's status, and strings proved before another item was opened no longer counted, so the last string of a set proved nothing alone (main dd51f1b9c).
/// Owner: app
#[test]
fn each_string_reads_as_it_is_and_its_proof_outlives_another_item() {
    let view = TestView::device();
    let held = held_with(
        SEED,
        SetFacts {
            threshold: 2,
            identifier: *b"name",
            length: 48,
            unknown: 0,
            strings: vec![
                (b'a', State::Made),
                (b'c', State::Made),
                (b'd', State::Made),
            ],
        },
    );
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    let set = flow.rows()[1].item;
    // How many strings read Not checked, Skipped and Checked on the list.
    let read = |flow: &mut BackUp| {
        let _ = flow.own(Own::StringList, &cx);
        let said = lines(flow, &cx);
        [EN.c32_not_checked, EN.c32_skipped, EN.c32_checked]
            .map(|state| said.iter().filter(|l| *l == state).count())
    };
    let back = |flow: &mut BackUp| {
        let _ = flow.own(Own::Open(Item::Templates), &cx);
        let _ = flow.own(Own::Open(set), &cx);
        assert_eq!(flow.open_codex(), Some(0));
    };
    let type_back = |flow: &mut BackUp, j: usize, string: &str| {
        let _ = flow.own(Own::OpenString(j), &cx);
        type_in(flow, &cx, string);
        let _ = flow.own(Own::StringNext, &cx);
    };
    assert_eq!(read(&mut flow), [3, 0, 0]);
    let _ = flow.own(Own::OpenString(D), &cx);
    let _ = flow.own(Own::StringSkip, &cx);
    let _ = flow.own(Own::StringSkip, &cx);
    assert_eq!(read(&mut flow), [2, 1, 0]);
    back(&mut flow);
    type_back(&mut flow, A, SHARE_A);
    type_back(&mut flow, C, SHARE_C);
    assert_eq!(read(&mut flow), [0, 1, 2]);
    back(&mut flow);
    type_back(&mut flow, D, SHARE_D);
    assert_eq!(read(&mut flow), [0, 0, 3]);
}

/// Invariant: A lock wipes every string the item holds, made or typed back, and the backup with them.
/// Regression: The item's strings lived outside the lock's reach and stayed in memory after it.
/// Owner: app
#[test]
fn a_lock_wipes_the_strings_the_item_holds() {
    let view = TestView::device();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    let made = vec![(A, SecretText::of(SHARE_A))];
    let _ = flow.own(
        Own::StringsMade {
            seed: 0,
            strings: made,
        },
        &cx,
    );
    let _ = flow.own(Own::OpenString(C), &cx);
    type_in(&mut flow, &cx, &SHARE_C[..20]);
    assert!(flow.holds().typed);
    let _ = seen(flow.own(Own::StringList, &cx));
    flow.at_lock();
    assert!(!flow.holds().any());
    assert!(flow.codex().item(0).is_none());
}

/// Invariant: A page left keeps every string the item holds, made or typed back, until a lock, which wipes them; the flow ended by the person wipes them too.
/// Regression: The item's strings were gone when the person came back to the backup, or stayed in memory after a lock or a cancel.
/// Owner: app
#[test]
fn a_page_left_keeps_the_strings_the_item_holds_until_a_lock() {
    let view = TestView::device();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    let made = vec![(A, SecretText::of(SHARE_A))];
    let _ = flow.own(
        Own::StringsMade {
            seed: 0,
            strings: made,
        },
        &cx,
    );
    let _ = flow.own(Own::OpenString(C), &cx);
    type_in(&mut flow, &cx, &SHARE_C[..20]);
    assert!(flow.holds().typed);
    let _ = seen(flow.own(Own::StringList, &cx));
    let _ = faraday_app_test::left(&mut flow, &cx);
    assert!(flow.holds().typed, "kept while the page is left");
    assert!(flow.codex().item(0).is_some());
    let mut ended = flow;
    let _ = faraday_app_test::discarded(&mut ended);
    assert!(!ended.holds().typed);
    assert!(ended.codex().item(0).is_none());
}

pub(crate) fn set_of(flow: &BackUp) -> &SetStep {
    flow.codex().item(0).expect("the item").set()
}

fn fields(flow: &BackUp, cx: &Ctx<'_>) -> Vec<String> {
    with_show(|show| {
        flow.card(&cx.view, show)
            .0
            .into_iter()
            .flat_map(|b| match b {
                Block::Field(f) => vec![f.text.as_str().to_owned()],
                Block::Reveal(r) => r.rows().map(|(_, v)| v.to_owned()).collect(),
                _ => Vec::new(),
            })
            .collect()
    })
}

/// The device check's answer to `gate`, as the wallets area routes it to the backup.
fn answered(flow: &mut BackUp, cx: &Ctx<'_>, gate: Gate) {
    let _ = flow.own(
        Own::Revealed(faraday_kernel::reveal::Answer::cleared(gate)),
        cx,
    );
}

/// Show on string `j` pressed, and the device check's answer to its ask.
fn show_answered(flow: &mut BackUp, cx: &Ctx<'_>, j: usize) {
    let out = seen(flow.own(Own::ShowString(j), cx)).outs;
    let [Out::Reveal(gate)] = out.as_slice() else {
        panic!("Show asks the device check");
    };
    let gate = *gate;
    answered(flow, cx, gate);
}

/// Invariant: Rotating a set counts the strings out of reach, the lost and the exposed: while fewer than the threshold may be in other hands the held strings are to be destroyed, and from the threshold on the card says rotating is not enough.
/// Regression: The count was `>` the threshold, so a set whose threshold of strings was already lost was offered a rotation that left its coins as open as before.
/// Owner: app
#[test]
fn rotating_is_not_enough_once_the_threshold_of_strings_may_be_out() {
    let view = vault_view();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    assert!(!drawn_refused(&flow, &cx, EN.c32_rotate));
    let _ = flow.own(Own::SetRotate, &cx);
    let _ = flow.own(
        Own::SetMark {
            j: A,
            mark: Mark::Lost,
        },
        &cx,
    );
    let _ = flow.own(Own::SetCounted, &cx);
    assert_eq!(
        *set_of(&flow),
        SetStep::Destroying {
            held: vec![(C, false)],
            out: vec![A]
        }
    );
    // The last held string destroyed, the new set's threshold and strings are chosen.
    let _ = flow.own(Own::SetDestroyed(C), &cx);
    assert_eq!(*set_of(&flow), SetStep::Scheme(2, 2));
    let _ = flow.own(Own::SetLeave, &cx);
    let _ = flow.own(Own::SetRotate, &cx);
    for j in [A, C] {
        let _ = flow.own(
            Own::SetMark {
                j,
                mark: Mark::Exposed,
            },
            &cx,
        );
    }
    let _ = flow.own(Own::SetCounted, &cx);
    assert!(matches!(set_of(&flow), SetStep::Marking(_)));
    assert_eq!(
        flow.codex().item(0).and_then(|s| s.note().cloned()),
        Some(Note::NotEnough(2))
    );
}

/// Invariant: Add a share makes the next index the set has not used, in BIP 93's order, and a Replace keeps the index it replaces.
/// Regression: The next index was the first of the order whether used or not, so a share added to a set was made at an index the set already had.
/// Owner: app
#[test]
fn a_share_added_takes_the_next_index_the_set_has_not_used() {
    let view = vault_view();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    assert!(!drawn_refused(&flow, &cx, EN.c32_add_a_share));
    let _ = flow.own(Own::SetAdd, &cx);
    let d = faraday_plan::codex32::index_of(b'd').expect("an index");
    assert_eq!(*set_of(&flow), SetStep::Typing(d));
    let _ = flow.own(Own::SetLeave, &cx);
    assert_eq!(*set_of(&flow), SetStep::None);
    let _ = flow.own(Own::OpenString(C), &cx);
    assert!(!drawn_refused(
        &flow,
        &cx,
        EN.c32_replace.split('{').next().unwrap_or("")
    ));
    let _ = flow.own(Own::SetReplace(C), &cx);
    assert_eq!(*set_of(&flow), SetStep::Typing(C));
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

/// Invariant: A string made here shows only once the device check has cleared the press: the press asks, the card holds the string back, and an answer for another gate shows nothing.
/// Regression: The press drew the string at once, so a string made was on the screen before the device check had cleared it.
/// Owner: app
#[test]
fn a_string_made_shows_only_once_the_device_check_cleared_it() {
    let view = TestView::device();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    let made = vec![(A, SecretText::of(SHARE_A))];
    let _ = flow.own(
        Own::StringsMade {
            seed: 0,
            strings: made,
        },
        &cx,
    );
    // A string not made here has nothing to show and asks for nothing.
    let _ = flow.own(Own::OpenString(C), &cx);
    assert!(seen(flow.own(Own::ShowString(C), &cx)).outs.is_empty());
    let _ = flow.own(Own::OpenString(A), &cx);
    let out = seen(flow.own(Own::ShowString(A), &cx)).outs;
    let [Out::Reveal(gate)] = out.as_slice() else {
        panic!("one reveal asked");
    };
    let gate = *gate;
    assert!(!fields(&flow, &cx).iter().any(|f| f == SHARE_A));
    // Another gate's answer, or the copy items' part's, shows nothing.
    answered(&mut flow, &cx, Gate::app(gate.get().wrapping_add(8)));
    answered(&mut flow, &cx, Gate::app(gate.get() & !7));
    assert!(!fields(&flow, &cx).iter().any(|f| f == SHARE_A));
    answered(&mut flow, &cx, gate);
    assert!(fields(&flow, &cx).iter().any(|f| f == SHARE_A));
    // Hide, the same press, puts it away; Show again asks again, and the earlier answer opens
    // nothing.
    assert!(seen(flow.own(Own::ShowString(A), &cx)).outs.is_empty());
    assert!(!fields(&flow, &cx).iter().any(|f| f == SHARE_A));
    let _ = flow.own(Own::ShowString(A), &cx);
    answered(&mut flow, &cx, gate);
    assert!(!fields(&flow, &cx).iter().any(|f| f == SHARE_A));
}

/// Invariant: Scanning the drawn copy is asked for only on a string made here: the press on a string that was not made asks the camera for nothing.
/// Regression: The press asked for a scan on every string, and a scan of a string not made here was read as checked.
/// Owner: app
#[test]
fn a_scan_is_asked_for_only_on_a_string_made_here() {
    let view = TestView::device();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    let made = vec![(A, SecretText::of(SHARE_A))];
    let _ = flow.own(
        Own::StringsMade {
            seed: 0,
            strings: made,
        },
        &cx,
    );
    let _ = flow.own(Own::OpenString(C), &cx);
    assert!(seen(flow.own(Own::ScanCopy, &cx)).outs.is_empty());
    let _ = flow.own(Own::OpenString(A), &cx);
    let out = seen(flow.own(Own::ScanCopy, &cx)).outs;
    assert!(matches!(out.as_slice(), [Out::Scan(ScanFor::Text)]));
    // The drawn copy is the Codex32QR, which a 48-character string alone has: a longer string made
    // here draws no Scan and asks for none.
    let long = format!("ms12namea{}", "q".repeat(65));
    let _ = flow.own(
        Own::StringsMade {
            seed: 0,
            strings: vec![(A, SecretText::of(&long))],
        },
        &cx,
    );
    let _ = flow.own(Own::OpenString(A), &cx);
    assert!(seen(flow.own(Own::ScanCopy, &cx)).outs.is_empty());
    assert!(
        !buttons(&flow, &cx)
            .iter()
            .any(|(l, _)| l == EN.c32_scan_my_copy)
    );
}

/// The strings typed into a set action, as a person types them.
fn type_set(flow: &mut BackUp, cx: &Ctx<'_>, strings: &[&str]) {
    for s in strings {
        type_in(flow, cx, s);
    }
}

pub(crate) fn made_at(flow: &BackUp, j: usize) -> Option<String> {
    flow.codex()
        .item(0)
        .and_then(|s| s.made(j))
        .map(str::to_owned)
}

/// Invariant: Make share makes a string of this set at the index asked, from the strings typed in, and it rebuilds the key with a string of the set.
/// Regression: The share was made from a share index of the strings typed in rather than the one asked, so Add a share made a copy of a string the set already had.
/// Owner: app
#[test]
fn a_share_is_made_at_the_index_asked_from_the_strings_typed_in() {
    let view = vault_view();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    let d = faraday_plan::codex32::index_of(b'd').expect("an index");
    assert!(!drawn_refused(&flow, &cx, EN.c32_add_a_share));
    let _ = flow.own(Own::SetAdd, &cx);
    type_set(&mut flow, &cx, &[SHARE_A, SHARE_C]);
    let _ = flow.own(Own::SetMake, &cx);
    let made = made_at(&flow, d).expect("the share made");
    let share = Codex32::parse(&made).expect("a codex32 string");
    assert_eq!(
        (share.threshold(), share.identifier(), share.share_index()),
        (2, *b"name", b'd')
    );
    let a = Codex32::parse(SHARE_A).expect("share a");
    assert_eq!(
        held.keys().codex32_rebuilds(test_compute(), 0, &[a, share]),
        Some(true)
    );
    assert_eq!(*set_of(&flow), SetStep::None);
    assert_eq!(flow.open_codex(), Some(0));
    assert!(flow.c32_form(0).is_some_and(|f| f.indices.contains(&d)));
}

/// Invariant: Strings of an older set of the same name, which rebuild the key between them, make no share beside the strings the key has: the card says so and the step stays.
/// Regression: The new share was of the older set, so it goes with none of the strings in use.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "a mint: an older set of the test's own seed"
)]
fn strings_of_an_older_set_make_no_share() {
    use faraday_bip::codex32::symbols_for;
    let secret = Codex32::from_seed(2, *b"name", &SEED).expect("a secret");
    let older = secret.split(2, 5, &vec![9; symbols_for(16)]);
    let older: Vec<String> = older
        .expect("a split")
        .iter()
        .map(|s| s.encode().as_str().to_lowercase())
        .collect();
    let two: Vec<&str> = older
        .iter()
        .filter(|s| matches!(s.as_bytes()[8], b'd' | b'e'))
        .map(String::as_str)
        .collect();
    let view = vault_view();
    let facts = SetFacts {
        threshold: 2,
        identifier: *b"name",
        length: 48,
        unknown: 0,
        strings: b"acde".map(|x| (x, State::Made)).into(),
    };
    let held = held_keeping(SEED, facts, &[SHARE_A, SHARE_C]);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    let _ = flow.own(Own::SetAdd, &cx);
    type_set(&mut flow, &cx, &two);
    let _ = flow.own(Own::SetMake, &cx);
    assert!(matches!(set_of(&flow), SetStep::Typing(_)));
    let note = flow.codex().item(0).and_then(|s| s.note().cloned());
    assert_eq!(note, Some(Note::NotThisSeed));
}

/// Invariant: Strings that do not rebuild this key make no share: the card says so and the step stays.
/// Regression: The share was derived from strings of another key's set, a string that mixed with the old ones rebuilds nothing.
/// Owner: app
#[test]
fn strings_of_another_key_make_no_share() {
    let view = vault_view();
    let mut other = SEED;
    other[0] ^= 1;
    let held = held(other);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    assert!(!drawn_refused(&flow, &cx, EN.c32_add_a_share));
    let _ = flow.own(Own::SetAdd, &cx);
    type_set(&mut flow, &cx, &[SHARE_A, SHARE_C]);
    let _ = flow.own(Own::SetMake, &cx);
    assert!(matches!(set_of(&flow), SetStep::Typing(_)));
    assert_eq!(
        flow.codex().item(0).and_then(|s| s.note().cloned()),
        Some(Note::NotThisSeed)
    );
    assert!(
        lines(&flow, &cx)
            .iter()
            .any(|l| l == EN.c32_set_not_this_seed)
    );
}

/// Invariant: With the backup's past-lock flag on (nothing turns it on yet), Add a share, Replace and Rotate do not start and Make makes nothing, and the card says the backup is past its lock.
/// Regression: A share made past the lock changed the plan the flow keeps until its writes are done.
/// Owner: app
#[test]
fn past_a_flows_lock_no_string_is_made() {
    let view = vault_view();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    assert!(!drawn_refused(&flow, &cx, EN.c32_add_a_share));
    let _ = flow.own(Own::SetAdd, &cx);
    type_set(&mut flow, &cx, &[SHARE_A, SHARE_C]);
    let _ = flow.own(Own::PastLock(true), &cx);
    let _ = flow.own(Own::SetMake, &cx);
    let d = faraday_plan::codex32::index_of(b'd').expect("an index");
    assert_eq!(made_at(&flow, d), None);
    assert!(
        lines(&flow, &cx)
            .iter()
            .any(|l| l == EN.backup_flow_past_lock)
    );
    let _ = flow.own(Own::SetLeave, &cx);
    for start in [Own::SetAdd, Own::SetRotate] {
        let _ = flow.own(start, &cx);
        assert_eq!(*set_of(&flow), SetStep::None);
    }
    let _ = flow.own(Own::OpenString(C), &cx);
    let _ = flow.own(Own::SetReplace(C), &cx);
    assert_eq!(*set_of(&flow), SetStep::None);
}

/// Invariant: A rotation is made under a new identifier and from a draw as long as asked: the old identifier is refused, a draw too short makes nothing, and the new set replaces the old one, its strings rebuilding the key.
/// Regression: A rotation was made under the old identifier, so the new strings were taken for the old set's.
/// Owner: app
#[test]
fn a_rotated_set_is_made_under_a_new_identifier_from_a_full_draw() {
    let view = vault_view();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    assert!(!drawn_refused(&flow, &cx, EN.c32_rotate));
    let _ = flow.own(Own::SetRotate, &cx);
    let _ = flow.own(Own::SetCounted, &cx);
    for j in [A, C] {
        let _ = flow.own(Own::SetDestroyed(j), &cx);
    }
    assert_eq!(*set_of(&flow), SetStep::Scheme(2, 2));
    // The old identifier is refused, and nothing is asked for.
    for ch in "name".chars() {
        let _ = flow.own(Own::StringKey(Key::Char(ch)), &cx);
    }
    let _ = flow.own(Own::SetMake, &cx);
    assert_eq!(
        flow.codex().item(0).and_then(|s| s.note().cloned()),
        Some(Note::IdentifierOld)
    );
    assert_eq!(flow.codex().item(0).and_then(|s| s.asked()), None);
    for _ in 0..4 {
        let _ = flow.own(Own::StringKey(Key::Backspace), &cx);
    }
    for ch in "cash".chars() {
        let _ = flow.own(Own::StringKey(Key::Char(ch)), &cx);
    }
    let (n, answer) = draw_asked(seen(flow.own(Own::SetMake, &cx)));
    let asked = faraday_keys::codex32_random_len(2);
    assert_eq!(n, asked);
    assert_eq!(flow.codex().item(0).and_then(|s| s.asked()), Some(asked));
    // A draw too short makes nothing.
    let _ = flow.own(answer(Ok(Bytes::new(vec![7u8; asked - 1]))), &cx);
    assert!(matches!(set_of(&flow), SetStep::Scheme(2, 2)));
    assert_eq!(
        flow.codex().item(0).and_then(|s| s.note().cloned()),
        Some(Note::NoRandomness)
    );
    let (_, answer) = draw_asked(seen(flow.own(Own::SetMake, &cx)));
    let full = Bytes::new((0..asked).map(|b| b as u8 ^ 0x5a).collect::<Vec<u8>>());
    let _ = flow.own(answer(Ok(full)), &cx);
    assert_eq!(*set_of(&flow), SetStep::None);
    let form = flow.c32_form(0).expect("the new set");
    assert_eq!(
        (form.k, form.identifier, form.indices.len()),
        (2, *b"cash", 2)
    );
    let strings: Vec<Codex32> = form
        .indices
        .iter()
        .filter_map(|&j| made_at(&flow, j))
        .map(|s| Codex32::parse(&s).expect("a string"))
        .collect();
    assert_eq!(strings.len(), 2);
    assert!(strings.iter().all(|s| s.identifier() == *b"cash"));
    assert_eq!(
        held.keys().codex32_rebuilds(test_compute(), 0, &strings),
        Some(true)
    );
    // The old strings are not the item's any more.
    assert!(made_at(&flow, A).is_some_and(|s| s != SHARE_A));
}

/// Invariant: A string made here shows as a Codex32QR to copy by hand only once the device check cleared it, 29 squares a side with a block marked from the grid's own presses, and goes back to text and away with Hide.
/// Regression: The code was drawn from the string as soon as the chip was pressed, before the device check cleared the string.
/// Owner: app
#[test]
fn a_codex32qr_to_copy_is_drawn_only_after_the_device_check() {
    let view = TestView::device();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    let _ = flow.own(
        Own::StringsMade {
            seed: 0,
            strings: vec![(A, SecretText::of(SHARE_A))],
        },
        &cx,
    );
    let _ = flow.own(Own::OpenString(A), &cx);
    let drawn = |flow: &BackUp| {
        with_show(|show| {
            flow.card(&cx.view, show)
                .0
                .into_iter()
                .find_map(|b| match b {
                    Block::Part(Organism::QrGrid(m)) => Some((m.code.size(), m.pin, m.rows)),
                    _ => None,
                })
        })
    };
    // Before the check cleared the string there is no chip and a press draws nothing.
    let _ = flow.own(Own::Qr, &cx);
    assert_eq!(drawn(&flow), None);
    show_answered(&mut flow, &cx, A);
    // The chip the card draws is the press.
    let chip = with_show(|show| {
        flow.card(&cx.view, show)
            .0
            .into_iter()
            .find_map(|b| match b {
                Block::Buttons(buttons) => buttons
                    .into_iter()
                    .find(|b| b.label.as_str() == EN.codex32_codex32qr)
                    .and_then(|b| match b.offered {
                        faraday_organisms::Offered::Yes(FlowPress::Own(p)) => Some(p),
                        _ => None,
                    }),
                _ => None,
            })
    });
    let _ = flow.own(Own::from(chip.expect("the Codex32QR chip")), &cx);
    assert_eq!(drawn(&flow), Some((29, 0, false)));
    let pick = with_show(|show| {
        flow.card(&cx.view, show)
            .0
            .into_iter()
            .find_map(|b| match b {
                Block::Part(Organism::QrGrid(m)) => Some(((m.pick)(7), (m.mode)(true))),
                _ => None,
            })
    });
    let (block, rows) = pick.expect("the grid");
    for press in [block, rows] {
        let FlowPress::Own(p) = press else {
            panic!("an own press")
        };
        let _ = flow.own(Own::from(p), &cx);
    }
    assert_eq!(drawn(&flow), Some((29, 0, true)));
    let _ = flow.own(Own::ShowString(A), &cx);
    assert_eq!(drawn(&flow), None);
}

/// Every button the item's card draws, by label, with whether it is refused.
fn buttons(flow: &BackUp, cx: &Ctx<'_>) -> Vec<(String, bool)> {
    with_show(|show| {
        let mut out = Vec::new();
        for block in flow.card(&cx.view, show).0 {
            if let Block::Buttons(list) = block {
                out.extend(list.into_iter().map(|b| {
                    (
                        b.label.as_str().to_owned(),
                        matches!(b.offered, faraday_organisms::Offered::Refused(..)),
                    )
                }));
            }
        }
        out
    })
}

/// Whether the card draws a button whose label starts with `label` refused.
fn drawn_refused(flow: &BackUp, cx: &Ctx<'_>, label: &str) -> bool {
    buttons(flow, cx)
        .iter()
        .any(|(l, refused)| l.starts_with(label) && *refused)
}

/// Invariant: A Make press makes a secret, so Practice refuses it; any other mode does not.
/// Regression: Make the new set was not refused in Practice, so a sample key's set was split there.
/// Owner: app
#[test]
fn practice_refuses_the_press_that_makes_a_string() {
    let view = vault_view();
    let held = held(SEED);
    let mut cx = on(&view, &held);
    let flow = on_codex(&cx);
    assert!(flow.refuses(&Own::SetMake, &cx.view).is_none());
    cx.view.mode.practice = true;
    assert!(matches!(
        flow.refuses(&Own::SetMake, &cx.view),
        Some(crate::Refusal::Practice)
    ));
}

/// Invariant: A set that is not split (a threshold under 2) draws no Add a share, Rotate or Replace.
/// Regression: The three were drawn for every codex32 item, so a lone secret was offered a rotation that would destroy its only string.
/// Owner: app
#[test]
fn a_set_that_is_not_split_draws_no_set_actions() {
    let view = TestView::device();
    let held = held_with(
        SEED,
        SetFacts {
            threshold: 0,
            identifier: *b"name",
            length: 48,
            unknown: 0,
            strings: vec![(b's', State::Made)],
        },
    );
    let cx = on(&view, &held);
    let flow = on_codex(&cx);
    assert!(
        !buttons(&flow, &cx)
            .iter()
            .any(|(l, _)| l == EN.c32_add_a_share || l == EN.c32_rotate)
    );
}

/// The checklist's codex32 item open, reached by the drawn presses.
fn codex_run(cx: &Ctx<'_>) -> Run {
    let mut state = checklist_run(cx);
    let _ = press_drawn(
        &mut state,
        cx,
        false,
        FlowPress::Own(Press::Open(Item::Templates)),
    );
    let _ = press_drawn(&mut state, cx, false, Pressing::continue_hit());
    assert_eq!(state.inner().open_codex(), Some(0));
    state
}

/// The plan's split job answers with `strings` for seed 0.
fn made_run(state: &mut Run, cx: &Ctx<'_>, strings: &[(usize, &str)]) {
    let strings = strings
        .iter()
        .map(|(j, s)| (*j, SecretText::of(s)))
        .collect();
    let _ = faraday_kernel::route::<BackUp>(
        state,
        FlowMsg::Own(Own::StringsMade { seed: 0, strings }),
        cx,
    );
}

/// A press of a control the card draws.
fn tap(state: &mut Run, cx: &Ctx<'_>, p: Press) -> Vec<Out> {
    press_drawn(state, cx, false, FlowPress::Own(p)).outs
}

/// Show (or Hide) on string `j`, pressed as drawn: the gate it asks, if it asks.
fn tap_show(state: &mut Run, cx: &Ctx<'_>, j: usize) -> Option<Gate> {
    match tap(state, cx, Press::ShowString(j)).as_slice() {
        [Out::Reveal(gate)] => Some(*gate),
        [] => None,
        _ => panic!("Show asks once at most"),
    }
}

/// The device check's answer to `gate`, as the wallets area routes it.
fn answer_run(state: &mut Run, cx: &Ctx<'_>, gate: Gate) {
    let answer = faraday_kernel::reveal::Answer::cleared(gate);
    let _ = faraday_kernel::route::<BackUp>(state, FlowMsg::Own(Own::Revealed(answer)), cx);
}

/// Whether the page draws a string made here, rather than its mask.
fn on_show(state: &Run, cx: &Ctx<'_>) -> bool {
    drawn(state, cx, false)
        .0
        .iter()
        .any(|t| t.contains(SHARE_A) || t.contains(SHARE_C))
}

/// Invariant: A string made here is drawn only on the device check's answer to its own Show, and only while it is the string at hand: an answer that comes after another string or the list was opened shows nothing, and a string shown is masked again by its Hide, by opening the list, by the strings being made again, by a hide over the page or by a lock.
/// Regression: The answer opened the string asked whatever string was then at hand, any answer of the device check opened it, or a string once shown came back with no device check after the list, a new set, a hide or a lock.
/// Owner: app
#[test]
fn a_string_shows_only_while_it_is_the_one_at_hand() {
    let view = TestView::device();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut state = codex_run(&cx);
    made_run(&mut state, &cx, &[(A, SHARE_A), (C, SHARE_C)]);
    // Masked until the answer to its own ask; another gate's answer shows nothing.
    let _ = tap(&mut state, &cx, Press::OpenString(A));
    let gate = tap_show(&mut state, &cx, A).expect("Show asks the device check");
    assert!(!on_show(&state, &cx));
    answer_run(&mut state, &cx, Gate::app(gate.get().wrapping_add(8)));
    assert!(!on_show(&state, &cx));
    answer_run(&mut state, &cx, gate);
    assert!(on_show(&state, &cx), "the answer shows the string");
    // Hide, the same control, masks it and asks nothing; the old answer opens nothing.
    assert!(tap_show(&mut state, &cx, A).is_none());
    assert!(!on_show(&state, &cx));
    answer_run(&mut state, &cx, gate);
    assert!(!on_show(&state, &cx));
    // Asked on A, then the list and C opened before the answer: nothing shows, there or on A.
    let gate = tap_show(&mut state, &cx, A).expect("Show asks again");
    let _ = tap(&mut state, &cx, Press::StringList);
    let _ = tap(&mut state, &cx, Press::OpenString(C));
    answer_run(&mut state, &cx, gate);
    assert!(!on_show(&state, &cx));
    let _ = tap(&mut state, &cx, Press::StringList);
    let _ = tap(&mut state, &cx, Press::OpenString(A));
    assert!(!on_show(&state, &cx));
    // Shown, then the list and A again: masked.
    let gate = tap_show(&mut state, &cx, A).expect("Show asks");
    answer_run(&mut state, &cx, gate);
    assert!(on_show(&state, &cx));
    let _ = tap(&mut state, &cx, Press::StringList);
    let _ = tap(&mut state, &cx, Press::OpenString(A));
    assert!(!on_show(&state, &cx));
    // Shown, then the strings made again: masked.
    let gate = tap_show(&mut state, &cx, A).expect("Show asks");
    answer_run(&mut state, &cx, gate);
    assert!(on_show(&state, &cx));
    made_run(&mut state, &cx, &[(A, SHARE_A), (C, SHARE_C)]);
    assert!(!on_show(&state, &cx));
    // Shown, then a hide over the page (a sheet, the idle warning): masked.
    let gate = tap_show(&mut state, &cx, A).expect("Show asks");
    answer_run(&mut state, &cx, gate);
    assert!(on_show(&state, &cx));
    AtLock::hide(&mut state);
    assert!(!on_show(&state, &cx));
    // Shown, then a lock: masked.
    let mut state = codex_run(&cx);
    made_run(&mut state, &cx, &[(A, SHARE_A)]);
    let _ = tap(&mut state, &cx, Press::OpenString(A));
    let gate = tap_show(&mut state, &cx, A).expect("Show asks");
    answer_run(&mut state, &cx, gate);
    assert!(on_show(&state, &cx));
    AtLock::at_lock(&mut state);
    assert!(!on_show(&state, &cx));
}

/// Invariant: A string shown does not come back by opening another item and the codex32 item again: it shows only after the device check clears the press anew.
/// Regression: The shown string and its code were kept while another item was open, so the string was drawn again with no device check.
/// Owner: app
#[test]
fn a_shown_string_is_gone_once_another_item_is_opened() {
    let view = TestView::device();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    let _ = flow.own(
        Own::StringsMade {
            seed: 0,
            strings: vec![(A, SecretText::of(SHARE_A))],
        },
        &cx,
    );
    let _ = flow.own(Own::OpenString(A), &cx);
    show_answered(&mut flow, &cx, A);
    assert!(fields(&flow, &cx).iter().any(|f| f == SHARE_A));
    let _ = flow.own(Own::Open(Item::Templates), &cx);
    let _ = flow.own(Own::Open(Item::Codex32(0)), &cx);
    assert!(!fields(&flow, &cx).iter().any(|f| f == SHARE_A));
}

/// Invariant: A rebuild that drops the codex32 row while a string is shown closes the item with nothing shown: the string does not wait, held, for the item to open again.
/// Regression: The rebuild closed the open item without putting away its shown string and code, so they stayed held for an item that was not open.
/// Owner: app
#[test]
fn a_rebuild_that_drops_the_item_leaves_no_string_shown() {
    let view = TestView::device();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    let _ = flow.own(
        Own::StringsMade {
            seed: 0,
            strings: vec![(A, SecretText::of(SHARE_A))],
        },
        &cx,
    );
    let _ = flow.own(Own::OpenString(A), &cx);
    show_answered(&mut flow, &cx, A);
    assert!(flow.codex().shown(0).is_some());
    let mut answers = flow.answers().clone();
    answers.set_c32(flow.shape(), 0, None);
    flow.set_answers(answers, &cx);
    assert_eq!(flow.open_codex(), None);
    assert!(flow.codex().shown(0).is_none());
}

/// Invariant: Make share, drawn once the strings are typed in, is drawn refused with the one reason where a vault keeps the wallet's plan for the other key order, and the press the screen draws on it is refused; with no such plan it is offered.
/// Regression: Make share was refused only through the checklist's gate, so the key order's refusal was never drawn on the card and the press went through over the other order's plan (main 5e729c7e7).
/// Owner: app
#[test]
fn make_share_is_drawn_refused_over_a_plan_of_the_other_key_order() {
    let view = vault_view();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    let _ = flow.own(Own::SetAdd, &cx);
    type_set(&mut flow, &cx, &[SHARE_A, SHARE_C]);
    let label = EN.c32_make_share.split('{').next().unwrap_or("");
    assert!(!drawn_refused(&flow, &cx, label));
    assert!(
        buttons(&flow, &cx)
            .iter()
            .any(|(l, _)| l.starts_with(label))
    );
    // A vault's plan for the other key order is found by a save that was refused.
    let _ = flow.own(
        Own::PlanSaved(Err(faraday_kernel::vaults::PlanRefusal::OtherOrder)),
        &cx,
    );
    assert!(drawn_refused(&flow, &cx, label));
    let press = with_show(|show| {
        flow.card(&cx.view, show)
            .0
            .into_iter()
            .find_map(|b| match b {
                Block::Buttons(list) => list.into_iter().find_map(|b| match b.offered {
                    faraday_organisms::Offered::Refused(p, _) => Some(p),
                    _ => None,
                }),
                _ => None,
            })
    });
    let Some(FlowPress::Own(press)) = press else {
        panic!("a refused Make share is drawn")
    };
    let own = Own::from(press);
    assert!(matches!(
        flow.refuses(&own, &cx.view),
        Some(crate::Refusal::OtherKeyOrder)
    ));
}

/// Invariant: Only a rotation at the new set's threshold and strings, whose Make the new set draws, says its press draws the system's randomness.
/// Regression: The small panel's menu offered no Add randomness before a new set was drawn.
/// Owner: app
#[test]
fn only_a_rotation_making_its_new_set_draws_at_its_press() {
    let view = vault_view();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    let _ = flow.own(Own::SetRotate, &cx);
    let _ = flow.own(
        Own::SetMark {
            j: A,
            mark: Mark::Lost,
        },
        &cx,
    );
    let _ = flow.own(Own::SetCounted, &cx);
    assert!(!flow.draws_at_press(), "{:?}", set_of(&flow));
    let _ = flow.own(Own::SetDestroyed(C), &cx);
    assert_eq!(*set_of(&flow), SetStep::Scheme(2, 2));
    assert!(flow.draws_at_press());
}
