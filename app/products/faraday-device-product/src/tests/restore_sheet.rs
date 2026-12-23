//! Restore's wallet confirmation sheet, run whole by drawn presses: a wallet of several keys comes in
//! only through the sheet that shows them (`docs/WALLETS.md` §3.5; F254, F286).
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press; one that opens a vault works out its key too.

use faraday_files_area::{FilesPress, Offer};
use faraday_restore::Press as R;
use faraday_strings::{EN, fill};

use super::files_in_faraday_rows::unlocked;
use super::files_menu_offers::{offer, share_sheet, to_files};
use super::restore_load_wallet::{DESCRIPTION, answer_the_vault_question, on_files_with, restore};
use super::restore_slot::{add_words, onward, words_way};
use super::{ORDINARY, ORDINARY_TOO, Run, files_press, has};

/// The first receive address Bitcoin Core gives for `DESCRIPTION` (`faraday-restore`'s tests).
const FIRST: &str = "bc1qrlgcpdvvkk0x9arrm7vf2tf807wmpvxtvmg56cse8ddxc54qvzgq5kt84t";

/// What the screen says, with the spaces of the grouped keys and addresses out.
fn joined(run: &Run) -> String {
    run.texts().concat().split_whitespace().collect()
}

/// Whether the screen says `line`, on however many rows it wraps.
fn says(run: &Run, line: &str) -> bool {
    let line: String = line.split_whitespace().collect();
    joined(run).contains(&line)
}

/// The sheet is up over Keys, listing every key of `DESCRIPTION` whole, two of them not checked, with
/// no Continue beside it, and the wallet is not made: Check's addresses are not drawn.
#[track_caller]
fn asks_with_two_unchecked(run: &Run) {
    let texts = run.texts();
    assert!(says(run, EN.wallet_confirm_head), "the sheet: {texts:?}");
    let drawn = joined(run);
    let keys: Vec<&str> = DESCRIPTION
        .split(']')
        .skip(1)
        .filter_map(|k| k.split('/').next())
        .collect();
    assert_eq!(keys.len(), 3);
    for key in keys {
        assert!(drawn.contains(key), "{key} is listed whole: {texts:?}");
    }
    assert!(
        says(run, &fill(EN.keycheck_line_many, &["2"])),
        "the two keys the description put in are not checked: {texts:?}"
    );
    assert!(!drawn.contains(FIRST), "nothing is added: {texts:?}");
}

/// Invariant: A 2-of-3 restored from a description with one of its seeds typed is not added by Make the wallet: the confirmation sheet shows each of the three keys whole, the two the description put in as not checked. Cancel adds nothing; a slot changed after it asks anew with nothing ticked; the hold adds the wallet, and the key ticked on the sheet is one its addresses no longer warn of.
/// Regression: Restore confirmed such a wallet by itself at a second Continue, with no key shown, so a key put in by whoever wrote the description became a cosigner unseen; or the ticks were dropped with the sheet.
/// Owner: app
#[test]
fn a_shared_wallet_is_added_only_by_the_hold_on_the_sheet_of_its_keys() {
    let mut run = on_files_with((1920, 1080, 160), "savings.txt", DESCRIPTION);
    run.watch_text();
    run.touch_where(files_press(|f| {
        matches!(f, FilesPress::Found(Offer::LoadWallet(_)))
    }));
    for _ in 0..5 {
        run.rest();
    }
    answer_the_vault_question(&mut run);
    run.touch(&words_way());
    run.rest();
    add_words(&mut run, ORDINARY);
    for _ in 0..2 {
        run.scroll_to(&restore(R::NotHere));
        run.touch(&restore(R::NotHere));
        run.rest();
    }
    onward(&mut run);
    asks_with_two_unchecked(&run);
    // A key ticked, then Cancel: nothing is added and Make the wallet is offered again.
    run.touch(&restore(R::Tick(1)));
    run.rest();
    assert!(says(&run, EN.keycheck_line_one), "{:?}", run.texts());
    run.touch(&restore(R::Decline));
    run.rest();
    assert!(!says(&run, EN.wallet_confirm_head), "Cancel closes it");
    assert!(!joined(&run).contains(FIRST), "Cancel adds nothing");
    // A slot opened again and passed again: the sheet asks anew.
    run.touch(&restore(R::Reopen(2)));
    run.rest();
    run.scroll_to(&restore(R::NotHere));
    run.touch(&restore(R::NotHere));
    run.rest();
    onward(&mut run);
    asks_with_two_unchecked(&run);
    run.touch(&restore(R::Tick(2)));
    run.rest();
    run.hold(&restore(R::Confirm));
    assert!(!has(&run, &restore(R::Confirm)), "the sheet is gone");
    assert!(
        says(
            &run,
            &fill(EN.keycheck_added_one, &[EN.wallet_default_name])
        ),
        "the note names the wallet: {:?}",
        run.texts()
    );
    assert!(joined(&run).contains(FIRST), "Check: {:?}", run.texts());
    assert!(
        says(&run, EN.keycheck_receive_one),
        "one key is left not checked: {:?}",
        run.texts()
    );
}

/// Invariant: A wallet put together from a share file in Files and the share sheet an open vault keeps comes in as any shared wallet does: Make the wallet shows the sheet of all three keys, the key from the vault's sheet as not checked, and only its hold adds the wallet.
/// Regression: Restore read the file alone and stood short of a key; or the wallet the vault's sheet completed was added with no key shown.
/// Owner: app
#[test]
fn a_wallet_an_open_vaults_share_sheet_completes_is_shown_on_the_sheet_too() {
    use faraday_fixture_adapters::Fixtures;
    use faraday_port::bytes::Bytes;
    let kept = share_sheet(&[2]);
    let vault = faraday_testkit::share_vault(ORDINARY_TOO, &[("Kept", &kept, DESCRIPTION)]);
    let mut fixtures = Fixtures::device(std::path::Path::new(""));
    fixtures.display_of(1920, 1080, 160);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: vec![
            (
                faraday_text::Text::of("kept.kdbx"),
                Bytes::new(vault.expect("the vault")),
            ),
            (
                faraday_text::Text::of("a.txt"),
                Bytes::new(share_sheet(&[0, 1]).into_bytes()),
            ),
        ],
        outbox: Vec::new(),
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, 1920, 1080);
    run.watch_text();
    unlocked(&mut run);
    to_files(&mut run);
    offer(&mut run, |o| matches!(o, Offer::RestoreShares));
    answer_the_vault_question(&mut run);
    run.touch(&words_way());
    run.rest();
    add_words(&mut run, ORDINARY);
    for _ in 0..2 {
        run.scroll_to(&restore(R::NotHere));
        run.touch(&restore(R::NotHere));
        run.rest();
    }
    onward(&mut run);
    asks_with_two_unchecked(&run);
    run.hold(&restore(R::Confirm));
    assert!(joined(&run).contains(FIRST), "Check: {:?}", run.texts());
}
