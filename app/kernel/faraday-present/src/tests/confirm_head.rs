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

use crate::confirm::{WalletConfirm, dialog_ticked};

/// Two cosigners' keys of the sample at a Taproot multisig's path.
const A: &str = "[9a6a2580/48h/1h/0h/3h]tpubDFZk17LmJpm9L6gT3oK6r3TWNni6fVLrkZLCsH2psqckyuuZ5239eePW97oLgikCUJ5zQX4MVVKDp9Yj9DC9wtYyGXkPwLuGeGN78U3ykR2/<0;1>/*";
const B: &str = "[5d388376/48h/1h/0h/3h]tpubDFcsPThm5auRE692Mr7j53V9NY9Lt3XKuUP6fgJjCbDmECdXthX6jv7Yfy5qZAAxFKndTSS22t6RrxaDTvKTV9beG354SxmaXrvEQVJeBsB/<0;1>/*";

/// The sheet of `policy` held back, `place` its place in the run of sheets: its head's words and
/// whether they are in the error tone, and what each key's row says of it.
fn shown(view: &TestView, descriptor: &str, place: (usize, usize)) -> (String, bool, Vec<String>) {
    let cx = view.ctx();
    let policy = WalletPolicy::parse_any(cx.compute, descriptor).expect("a wallet");
    let sheet = WalletConfirm::of(
        &cx,
        Confirm {
            policy,
            name: None,
            source: WalletSource::Named(Text::of("setup.txt")),
        },
    );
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
