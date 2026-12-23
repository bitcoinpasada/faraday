//! What the wallet confirmation sheet says first (F254, F132) and of a loaded key held for its
//! backup. The keys are the public keys of Practice's savings sample, whose seeds are public test
//! seeds; the other internal key is the curve's own generator, whose private key is 1.

use faraday_app_test::TestView;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{Confirm, WalletSource};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_organisms::sheet::HeadTone;
use faraday_strings::EN;
use faraday_testkit::{savings, test_seeds};
use faraday_text::Text;

use crate::confirm::{KeyMark, WalletConfirm, dialog_ticked};

/// Two cosigners' keys of the sample at a Taproot multisig's path.
const A: &str = "[9a6a2580/48h/1h/0h/3h]tpubDFZk17LmJpm9L6gT3oK6r3TWNni6fVLrkZLCsH2psqckyuuZ5239eePW97oLgikCUJ5zQX4MVVKDp9Yj9DC9wtYyGXkPwLuGeGN78U3ykR2/<0;1>/*";
const B: &str = "[5d388376/48h/1h/0h/3h]tpubDFcsPThm5auRE692Mr7j53V9NY9Lt3XKuUP6fgJjCbDmECdXthX6jv7Yfy5qZAAxFKndTSS22t6RrxaDTvKTV9beG354SxmaXrvEQVJeBsB/<0;1>/*";

/// The sheet of `policy` held back, `place` its place in the run of sheets: its head's words and
/// whether they are in the error tone, and what each key's row says of it.
fn shown(view: &TestView, descriptor: &str, place: (usize, usize)) -> (String, bool, Vec<String>) {
    let sheet = sheet(view, descriptor);
    let dialog = dialog_ticked(
        (&sheet, place),
        &EN,
        Offered::Yes(()),
        (),
        None::<(&[bool], fn(usize) -> Offered<()>)>,
    );
    let head = dialog.sheet.head.expect("the sheet has a head");
    let keys = dialog
        .sheet
        .body
        .0
        .iter()
        .filter_map(|b| match b {
            Block::Rows(rows) => Some(rows),
            _ => None,
        })
        .flatten()
        .map(|r| r.supporting.as_str().to_owned())
        .filter(|s| !s.is_empty())
        .collect();
    (
        head.title.as_str().to_owned(),
        head.tone == HeadTone::Error.paint(),
        keys,
    )
}

/// Invariant: The confirmation sheet of a wallet that a key not of its own spends alone has its head in the error tone, and a wallet with no such key has not; where several wallets wait for their sheets the head says which of them this one is.
/// Regression: The head of a wallet another's key can empty looked like every other wallet's, and the second of three sheets read as the first shown again.
/// Owner: app
#[test]
fn the_head_warns_of_another_key_and_counts_the_sheets() {
    let view = TestView::device();
    let other = format!(
        "tr({},sortedmulti_a(2,{A},{B}))",
        "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"
    );
    let (head, danger, _) = shown(&view, &other, (2, 3));
    assert!(danger);
    assert_eq!(
        head,
        Text::fill(EN.wallet_confirm_head_of, &["2", "3"]).as_str()
    );
    let (head, danger, _) = shown(&view, &savings(), (1, 1));
    assert!(!danger);
    assert_eq!(head, EN.wallet_confirm_head);
}

/// The sheet of `descriptor`, held back.
fn sheet(view: &TestView, descriptor: &str) -> WalletConfirm {
    let cx = view.ctx();
    WalletConfirm::of(
        &cx,
        Confirm {
            policy: WalletPolicy::parse_any(cx.compute, descriptor).expect("a wallet"),
            name: None,
            source: WalletSource::Named(Text::of("setup.txt")),
        },
    )
}

/// Invariant: A key that states a loaded key's fingerprint and path and is another key reads as wrong on the confirmation sheet, never as yours nor as a cosigner's not checked, and no press vouches for it.
/// Regression: The sheet marks a key yours by its fingerprint alone, or takes the mismatch for a cosigner's key a person may tick, so a wallet with a stranger's key in your place is added as yours.
/// Owner: app
#[test]
fn a_key_that_only_claims_to_be_yours_reads_wrong() {
    let [seed, ..] = test_seeds();
    let view = TestView::device().with_key(seed);
    // The first two cosigners' keys, each under the other's fingerprint.
    let swapped = savings()
        .split('#')
        .next()
        .unwrap_or_default()
        .replace("9a6a2580", "-")
        .replace("5d388376", "9a6a2580")
        .replace('-', "5d388376");
    let held = sheet(&view, &swapped);
    let marks: Vec<bool> = held
        .keys()
        .iter()
        .map(|k| k.mark == KeyMark::Wrong)
        .collect();
    let wrong = marks.iter().position(|w| *w).expect("a key reads wrong");
    assert_eq!(marks.iter().filter(|w| **w).count(), 1);
    let path = held.keys()[wrong].path.clone().unwrap_or_default();
    let says = Text::fill(EN.mscheck_wrong_key, &["9a6a2580", path.as_str()]);
    let (_, _, rows) = shown(&view, &swapped, (1, 1));
    assert_eq!(rows[wrong], says.as_str());
    assert_eq!(
        rows.iter().filter(|r| **r == EN.keycheck_unchecked).count(),
        2
    );
    let mut ticks = [false; 3];
    for i in 0..3 {
        held.tick(&mut ticks, i);
    }
    assert!(!ticks[wrong], "no press vouches for it");
    assert_eq!(held.unchecked(&ticks), 0, "the cosigners' keys are ticked");
}

/// Invariant: The confirmation sheet of a Taproot wallet that one of its own keys spends alone names that key, and one that no key spends alone says so.
/// Regression: The key path's line was left out or named another key, so a wallet a single cosigner can empty read as its 2-of-2.
/// Owner: app
#[test]
fn the_sheet_names_the_key_that_spends_alone() {
    let view = TestView::device();
    let foot = |internal: &str| {
        let sheet = sheet(&view, &format!("tr({internal},sortedmulti_a(2,{A},{B}))"));
        let dialog = dialog_ticked(
            (&sheet, (1, 1)),
            &EN,
            Offered::Yes(()),
            (),
            None::<(&[bool], fn(usize) -> Offered<()>)>,
        );
        let body = dialog.sheet.body.0;
        body.iter()
            .filter_map(|b| match b {
                Block::Heading(h) => Some(h.as_str().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let alone = Text::fill(EN.wallet_key_path_alone, &["5d388376"]);
    let own = foot(B);
    assert!(own.iter().any(|l| l == alone.as_str()), "{own:?}");
    // BIP 341's point that no one has the key of.
    let none = foot("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0");
    assert!(
        none.iter().any(|l| l == EN.wallet_key_path_none),
        "{none:?}"
    );
}

/// Invariant: The confirmation sheet says of a loaded key of the wallet whose backup is not done that it signs after its backup, of one backed up that it can sign, and of a key no one vouches for that it is not checked.
/// Regression: The sheet said a key still held for its backup can sign, and said nothing at all of a cosigner's key nobody had compared.
/// Owner: app
#[test]
fn a_key_held_for_its_backup_is_said_to_sign_after_it() {
    let [seed, ..] = test_seeds();
    for (view, says) in [
        (TestView::device().with_key(seed), EN.mscheck_yours),
        (
            TestView::device().with_key(seed).with_held_key(),
            EN.mscheck_yours_waiting,
        ),
    ] {
        let (_, _, keys) = shown(&view, &savings(), (1, 1));
        assert_eq!(keys, [says, EN.keycheck_unchecked, EN.keycheck_unchecked]);
    }
}
