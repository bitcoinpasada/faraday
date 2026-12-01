//! Back up's codex32 item, by what a person typing back a set's strings would notice. The strings
//! are BIP 93's published vector 2 (the share set `NAME`, 2 of n, of the seed
//! `d1808e096b35b209ca12132b264662a5`).

use faraday_app_test::{TestView, seen, test_compute, with_show};
use faraday_bip::codex32::Codex32;
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{WalletSource, WalletView};
use faraday_kernel::{AtLock, Ctx, StepFlow, WalletId};
use faraday_keys::Keys;
use faraday_organisms::content::Block;
use faraday_plan::Item;
use faraday_port::event::Key;
use faraday_present::ShowFlow;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::codex32::{SetFacts, State};

use crate::tests::{Held, checklist, on};
use crate::{BackUp, Own};

const SEED: [u8; 16] = [
    0xd1, 0x80, 0x8e, 0x09, 0x6b, 0x35, 0xb2, 0x09, 0xca, 0x12, 0x13, 0x2b, 0x26, 0x46, 0x62, 0xa5,
];
const SHARE_A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
const SHARE_C: &str = "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn";
/// Another set's share (BIP 93's vector 4's identifier is `cash`): the header is not this set's.
const OF_ANOTHER_SET: &str = "ms13cashsllhdmn9m42vcsamx24zrxgs3qqjzqud4m0d6nln";

/// The key of vector 2's seed, with its 2 of n set of shares `a` and `c`, and its wallet.
fn held(key_seed: [u8; 16]) -> Held {
    let c = test_compute();
    let mut keys = Keys::on(Network::Mainnet);
    let fp = keys.add_seed(c, &key_seed, "Vector").expect("a key");
    assert!(keys.set_codex32(
        0,
        Some(SetFacts {
            threshold: 2,
            identifier: *b"name",
            length: 48,
            unknown: 0,
            strings: vec![(b'a', State::Made), (b'c', State::Made)],
        })
    ));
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
        }],
    )
}

/// The checklist open on the codex32 item, the templates done before it.
fn on_codex(cx: &Ctx<'_>) -> BackUp {
    let mut flow = checklist(cx);
    assert_eq!(flow.rows()[0].item, Item::Templates);
    let _ = flow.own(Own::Open(Item::Templates), cx);
    let _ = flow.own(Own::Next(Item::Templates), cx);
    assert_eq!(flow.open_codex(), Some(0));
    flow
}

fn type_in(flow: &mut BackUp, cx: &Ctx<'_>, whole: &str) {
    for ch in whole.chars().skip(3) {
        let _ = flow.own(Own::StringKey(Key::Char(ch)), cx);
    }
}

/// Every line of the item's card: the found line and the rows' state.
fn lines(flow: &BackUp, cx: &Ctx<'_>) -> Vec<String> {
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
const A: usize = 29;
const C: usize = 24;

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
    let proof = crate::prove(2, &[secret], &[SHARE_A], |_| Some(true));
    assert!(proof.proved.is_empty() && !proof.failed);
    let proof = crate::prove(2, &[], &[SHARE_A, SHARE_C], |_| Some(true));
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
