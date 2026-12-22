//! A wallet made of a seed or an account key found in Files, from the press on its row of the
//! Found panel to the wallet on the Wallets page (`main`'s Potential sheet).

use faraday_files_area::{FilesPress, Offer};
use faraday_pass_field::{Press as Pass, Which};
use faraday_port::event::{Input, Key};

use super::files_menu_offers::on_files;
use super::{ORDINARY, Run, files_press, go_to};

/// The account key at m/84h/0h/0h of BIP 84's test vector.
const ACCOUNT: &str = "[73c5da0a/84h/0h/0h]xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V";

fn touch(run: &mut Run, is: impl Fn(&FilesPress) -> bool) {
    run.touch_where(files_press(is));
    run.settle();
    run.rest();
}

fn typed(run: &mut Run, text: &str) {
    for c in text.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.settle();
}

/// The key `ORDINARY` makes with this passphrase, as a page writes it.
fn key(pass: &str) -> String {
    let c = faraday_app_test::test_compute();
    let fp = faraday_keys::identity::fingerprint_of_words(c, ORDINARY, pass).expect("words");
    faraday_keys::fp_text(fp).to_string()
}

/// Whether the Wallets page lists a wallet of the key `fp`.
fn wallets_have(run: &mut Run, fp: &str) -> bool {
    go_to(
        run,
        faraday_device::Page::Wallets(faraday_wallets_area::Page::Wallets),
        faraday_home::Place::Wallets,
    );
    run.rest();
    let name = format!("{fp} · ");
    run.page_lines().iter().any(|l| l.contains(&name))
}

/// Invariant: A press on the row of a seed no wallet names opens the sheet, and Make there gives the seed's own wallet, or with a passphrase typed twice the wallet of the key they make.
/// Regression: The row had no press, so a person with only a seed file could not get to its wallet from Files; or the passphrase typed was not in the key the wallet was made of.
/// Owner: app
#[test]
fn a_seed_found_in_files_is_made_a_wallet_with_or_without_a_passphrase() {
    let row = |p: &FilesPress| matches!(p, FilesPress::Found(Offer::MakeWallet(_)));
    let make = |p: &FilesPress| *p == FilesPress::Make;
    let seed = ("seed.txt", ORDINARY.as_bytes());

    let mut run = on_files("make-plain", &[seed], &[], &[]);
    touch(&mut run, row);
    touch(&mut run, make);
    assert!(wallets_have(&mut run, &key("")), "{:?}", run.page_lines());

    let mut run = on_files("make-pass", &[seed], &[], &[]);
    touch(&mut run, row);
    for which in [Which::First, Which::Again] {
        touch(&mut run, |p| *p == FilesPress::Pass(Pass::Box(which)));
        typed(&mut run, "hunter");
    }
    // A passphrase from a hardware keyboard is looked at once before it makes a key.
    touch(&mut run, make);
    assert!(run.draws_where(files_press(make)), "the sheet waits for it");
    touch(&mut run, |p| *p == FilesPress::Pass(Pass::Eye));
    touch(&mut run, make);
    assert!(
        wallets_have(&mut run, &key("hunter")),
        "{:?}",
        run.page_lines()
    );
}

/// Invariant: A press on the row of an account key no wallet uses opens the sheet, and Make there gives the watch-only wallet of the key.
/// Regression: The row had no press, so an account key brought on a stick could be watched only by typing its wallet again.
/// Owner: app
#[test]
fn an_account_key_found_in_files_is_made_a_watch_only_wallet() {
    let mut run = on_files("watch", &[], &[("account.txt", ACCOUNT.as_bytes())], &[]);
    touch(&mut run, |p| {
        matches!(p, FilesPress::Found(Offer::MakeWatchOnly(_)))
    });
    touch(&mut run, |p| *p == FilesPress::Make);
    assert!(wallets_have(&mut run, "73c5da0a"), "{:?}", run.page_lines());
}
