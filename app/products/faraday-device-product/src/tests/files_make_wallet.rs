//! The rows of Files' Found panel: a wallet made of a seed or an account key, from the press on its
//! row to the wallet on the Wallets page (`main`'s Potential sheet), and the Load of a seed several
//! files make.

use faraday_files_area::{FilesPress, Offer};
use faraday_pass_field::{Press as Pass, Which};
use faraday_port::event::{Input, Key};
use faraday_strings::EN;

use super::files_menu_offers::{on_files, to_files};
use super::home_scan::pane_keys;
use super::inbox_loader::{comes, kit_of};
use super::{ORDINARY, Run, files_press, files_press_visit, go_to};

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
    let row = |p: &FilesPress| matches!(p, FilesPress::Found(Offer::MakeWallet(..)));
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

/// Invariant: With one words file and two passphrase files kept for it in Files, Load on a row loads the key that row says, whichever of the two is pressed, and says that key.
/// Regression: The row named its seed by the words file, which is in both seeds, so Load on the second row loaded the first seed's key.
/// Owner: app
#[test]
fn load_on_a_row_loads_the_seed_of_that_row() {
    use faraday_fixture_adapters::Scripted;
    use faraday_stick_visit::Press as V;
    let c = faraday_app_test::test_compute();
    for pass in ["correct horse", "other horse"] {
        let of = faraday_keys::identity::fingerprint_of_words(c, ORDINARY, pass).expect("words");
        let [a, b] = ["correct horse", "other horse"].map(|p| format!("passphrase-{}.txt", key(p)));
        let stick = kit_of(
            &format!("two-rows-{}", key(pass)),
            "stick",
            &[
                ("words.txt", ORDINARY.as_bytes()),
                (&a, b"correct horse"),
                (&b, b"other horse"),
            ],
        );
        let mut run = Run::start_kit(&stick.0, 1280, 1600, 160);
        run.watch_text();
        run.rest();
        to_files(&mut run);
        // A secret comes in only once the person ticks it.
        run.touch_where(files_press_visit(|p| matches!(p, V::InAll(_))));
        for name in ["words.txt", a.as_str(), b.as_str()] {
            run.touch_where(files_press_visit(
                |p| matches!(p, V::In(_, n) if n.as_str() == name),
            ));
        }
        run.touch_where(files_press_visit(|p| matches!(p, V::Copy(_))));
        run.rest();
        run.fixtures.input(&[Scripted::Stick(
            faraday_port::storage::StickId(faraday_text::Text::of("stick")),
            false,
        )]);
        run.settle();
        run.rest();
        touch(
            &mut run,
            |p| matches!(p, FilesPress::Found(Offer::MakeWallet(_, f)) if *f == of),
        );
        touch(&mut run, |p| *p == FilesPress::LoadAlone);
        // The note comes after the one of the stick.
        let named = format!("words · {}", key(pass));
        let note = faraday_text::Text::fill(EN.inbox_together_loaded, &[&named]);
        assert!(comes(&mut run, note.as_str()), "{:?}", run.texts());
        go_to(
            &mut run,
            faraday_device::Page::Home,
            faraday_home::Place::Files,
        );
        run.rest();
        assert_eq!(pane_keys(&mut run), [of.0]);
    }
}
