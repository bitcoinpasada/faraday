//! Restore with the share sheets the open vaults keep, by drawn presses (`docs/WALLETS.md`): what the
//! vaults say stands beside the sheets the person gave and never goes among them.

use std::path::Path;

use faraday_files_area::Offer;
use faraday_fixture_adapters::Fixtures;
use faraday_port::bytes::Bytes;
use faraday_present::FlowPress;
use faraday_present::vault_first::VaultPress as V;
use faraday_restore::{Press as R, Step};
use faraday_strings::EN;
use faraday_text::Text;

use super::files_in_faraday_rows::unlocked;
use super::files_menu_offers::{offer, to_files};
use super::restore_load_wallet::{answer_the_vault_question, restore};
use super::restore_vault_first::restore_flow;
use super::{ORDINARY, ORDINARY_TOO, Press, Run, has, open_the_vault};

/// BIP 341's key nobody can spend with, the internal key of a Taproot multisig.
const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

/// A cosigner by one letter: its fingerprint and its account key.
fn cosigner(who: char) -> (String, String) {
    use faraday_keys::identity::{self, Material};
    let c = faraday_app_test::test_compute();
    let words = faraday_keys::words::parse_in_any_list(c, ORDINARY).expect("words");
    let network = faraday_bip::keys::Network::Mainnet;
    let (pass, path) = (who.to_string(), "48h/0h/0h/2h".parse().expect("a path"));
    let fp = identity::fingerprint(c, Material::Words(&words), &pass, network);
    let key = identity::xpub_at(c, Material::Words(&words), &pass, network, &path);
    let fp = faraday_keys::fp_text(fp.expect("a key")).to_string();
    (fp, key.expect("a key").to_string())
}

/// The fingerprints of these cosigners, as the page lists them.
fn known(who: &str) -> String {
    who.chars()
        .map(|w| cosigner(w).0)
        .collect::<Vec<_>>()
        .join(" ")
}

/// A wallet of the cosigners `all`, `m` of them signing.
struct Wallet {
    name: &'static str,
    m: usize,
    all: &'static str,
    taproot: bool,
}

fn savings(m: usize, all: &'static str, taproot: bool) -> Wallet {
    let name = "Savings";
    Wallet {
        name,
        m,
        all,
        taproot,
    }
}

impl Wallet {
    /// One of its share sheets, with the keys of `which` in that order.
    fn sheet(&self, which: &str) -> String {
        let format = if self.taproot { "P2TR" } else { "P2WSH" };
        let (name, m, n) = (self.name, self.m, self.all.len());
        let mut s = format!("# Partial\nName: {name}\nPolicy: {m} of {n}\nFormat: {format}\n");
        for who in which.chars() {
            let (fp, key) = cosigner(who);
            s.push_str(&format!("\nDerivation: m/48'/0'/0'/2'\n{fp}: {key}\n"));
        }
        s
    }

    fn descriptor(&self) -> String {
        let key = |who| {
            let (fp, key) = cosigner(who);
            format!("[{fp}/48h/0h/0h/2h]{key}/<0;1>/*")
        };
        let keys = self.all.chars().map(key).collect::<Vec<_>>().join(",");
        if self.taproot {
            format!("tr({NUMS},sortedmulti_a({},{keys}))", self.m)
        } else {
            format!("wsh(sortedmulti({},{keys}))", self.m)
        }
    }
}

/// Files with a locked vault that keeps `kept`, each a sheet of its wallet, and the share file
/// `file`; a camera on.
fn on_files(kept: &[(&Wallet, &str)], file: &str) -> Run {
    let kept: Vec<(&str, String, String)> = kept
        .iter()
        .map(|(w, which)| (w.name, w.sheet(which), w.descriptor()))
        .collect();
    let shares: Vec<(&str, &str, &str)> = kept
        .iter()
        .map(|(name, sheet, of)| (*name, sheet.as_str(), of.as_str()))
        .collect();
    let vault = faraday_testkit::share_vault(ORDINARY_TOO, &shares).expect("the vault");
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(1920, 1080, 160);
    fixtures.camera(&["Camera"]);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: vec![
            (Text::of("kept.kdbx"), Bytes::new(vault)),
            (Text::of("a.txt"), Bytes::new(file.as_bytes().to_vec())),
        ],
        outbox: Vec::new(),
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, 1920, 1080);
    run.watch_text();
    run
}

/// [`on_files`], the vault unlocked, and Files' Restore pressed on the share file.
fn restoring(kept: &[(&Wallet, &str)], file: &str) -> Run {
    let mut run = on_files(kept, file);
    unlocked(&mut run);
    to_files(&mut run);
    offer(&mut run, |o| matches!(o, Offer::RestoreShares));
    run
}

fn scanned(run: &mut Run, sheet: &str) {
    run.touch(&restore(R::Scan));
    run.rest();
    run.fixtures.camera_sees_qr(sheet.as_bytes());
    run.rest();
}

fn says(run: &Run, line: &str) -> bool {
    let plain = |s: &str| s.split_whitespace().collect::<String>();
    plain(&run.texts().concat()).contains(&plain(line))
}

/// Description says these cosigners are known, of a wallet of `n`.
#[track_caller]
fn knows(run: &Run, who: &str, n: usize) {
    let have = who.len().to_string();
    let line = Text::fill(
        EN.restore_description_progress,
        &[&have, &n.to_string(), &known(who)],
    );
    assert!(says(run, line.as_str()), "{who}: {:?}", run.texts());
}

/// The wallet is whole: its slots are there to fill.
fn whole(run: &Run) -> bool {
    has(run, &restore(R::NotHere))
}

/// Invariant: A sheet an open vault kept from before a cosigner was replaced is shown among the keys known and decides nothing: the person's next new sheet, scanned, is put with their first alone, and one that says the rest makes the new wallet.
/// Regression: The old sheet's key stayed among those in hand, so the next sheet made a wallet of both key sets that nobody has, or was itself refused as another wallet's.
/// Owner: app
#[test]
fn a_replaced_cosigners_old_sheet_never_goes_among_the_new_ones() {
    let old = savings(3, "ABCDX", false);
    let new = savings(3, "ABCDE", false);
    let mut run = restoring(&[(&old, "CDX")], &new.sheet("BCD"));
    answer_the_vault_question(&mut run);
    knows(&run, "BCDX", 5);
    scanned(&mut run, &new.sheet("CDE"));
    knows(&run, "BCDE", 5);
    assert!(!whole(&run), "{:?}", run.texts());

    let mut run = restoring(&[(&old, "CDX")], &new.sheet("BCD"));
    answer_the_vault_question(&mut run);
    scanned(&mut run, &new.sheet("EAB"));
    assert!(whole(&run), "{:?}", run.texts());
    assert!(!says(&run, &known("X")), "{:?}", run.texts());
}

/// Invariant: A Taproot multisig is whole with a vault's sheet whichever order the keys come in.
/// Regression: Its keys were compared in the order written, so the wallet the vault completed was not told to be the one its record names, and Restore stood one key short with no word.
/// Owner: app
#[test]
fn a_taproot_multisig_is_whole_in_another_key_order() {
    let wallet = savings(2, "ABC", true);
    let mut run = restoring(&[(&wallet, "AB")], &wallet.sheet("BC"));
    answer_the_vault_question(&mut run);
    assert!(whole(&run), "{:?}", run.texts());
}

/// Invariant: A vault opened from Restore's own Vault question after the share file was read has its sheet taken.
/// Regression: The vaults were asked once, as the file was read, so the person came back from the unlock to a wallet still short.
/// Owner: app
#[test]
fn a_vault_opened_while_restore_is_up_is_asked() {
    let wallet = savings(2, "ABC", false);
    let mut run = on_files(&[(&wallet, "BC")], &wallet.sheet("AB"));
    to_files(&mut run);
    offer(&mut run, |o| matches!(o, Offer::RestoreShares));
    run.touch(&restore(R::Vault(V::Stick)));
    run.rest();
    open_the_vault(&mut run);
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.rest();
    for _ in 0..4 {
        if has(&run, &restore(R::Vault(V::No))) {
            break;
        }
        run.input(faraday_port::event::Input::Back);
        run.rest();
    }
    answer_the_vault_question(&mut run);
    assert!(whole(&run), "{:?}", run.texts());
}

/// Invariant: Where the sheets make two wallets of one name whole, Description names both by their keys beside the count of the person's own, takes neither, and still says so after Files' Restore is pressed again.
/// Regression: The line named one name twice; or it was a note of a few seconds over the question before, and the page said only that the wallet is short of a key.
/// Owner: app
#[test]
fn two_wallets_of_one_name_are_told_apart_for_as_long_as_they_tie() {
    let (old, new) = (savings(2, "ABC", false), savings(2, "ABD", false));
    let mut run = restoring(&[(&old, "BC"), (&new, "BD")], &new.sheet("AB"));
    answer_the_vault_question(&mut run);
    let named = |w: &Wallet| format!("Savings ({})", known(w.all));
    let line = Text::fill(EN.restore_two_wallets, &[&named(&old), &named(&new)]);
    for _ in 0..2 {
        knows(&run, "AB", 3);
        assert!(says(&run, line.as_str()), "{:?}", run.texts());
        assert!(!whole(&run));
        // Longer than a note is up.
        run.fixtures.advance(10_000);
        run.settle();
        run.rest();
        assert!(says(&run, line.as_str()), "{:?}", run.texts());
        to_files(&mut run);
        offer(&mut run, |o| matches!(o, Offer::RestoreShares));
    }
}

/// Invariant: A share sheet scanned in Restore is completed by an open vault's sheet of the same wallet.
/// Regression: Only share files asked the vaults, so a person with the printed sheet was told the wallet is short with the rest of it open in a vault.
/// Owner: app
#[test]
fn a_scanned_sheet_is_completed_by_an_open_vault() {
    let wallet = savings(2, "ABCD", false);
    let mut run = restoring(&[(&wallet, "CD")], &wallet.sheet("A"));
    answer_the_vault_question(&mut run);
    knows(&run, "ACD", 4);
    scanned(&mut run, &wallet.sheet("B"));
    assert!(whole(&run), "{:?}", run.texts());
}

/// The cosigners of the wallet Seeds stands on, of those of `among`: each slot's in turn, passed
/// with Not here.
fn cosigners(run: &mut Run, among: &str) -> String {
    let mut found = String::new();
    while whole(run) {
        let new = among
            .chars()
            .find(|w| !found.contains(*w) && says(run, &cosigner(*w).0));
        found.push(new.unwrap_or_else(|| panic!("a key of no one: {:?}", run.texts())));
        run.touch(&restore(R::NotHere));
        run.rest();
    }
    found
}

/// Description opened again from Your choices.
fn back_to_description(run: &mut Run) {
    run.touch(&restore_flow(FlowPress::Open(Step::Description)));
    run.rest();
}

/// Invariant: A wallet the vaults made whole leaves the person's sheet in hand: their next sheet, of the wallet as it is now, is put with it and makes that wallet, whatever the vaults keep of the old one.
/// Regression: The person's first sheet went as the old wallet was taken, so with every key of the new one given Restore stood a key short, the old wallet still its answer.
/// Owner: app
#[test]
fn the_persons_next_sheet_takes_down_a_wallet_the_vaults_made() {
    let (old, new) = (savings(2, "ABC", false), savings(2, "ABD", false));
    let mut run = restoring(&[(&old, "BC")], &new.sheet("AB"));
    answer_the_vault_question(&mut run);
    assert_eq!(cosigners(&mut run, "ABCD"), "ABC");
    back_to_description(&mut run);
    knows(&run, "AB", 3);
    scanned(&mut run, &new.sheet("AD"));
    assert_eq!(cosigners(&mut run, "ABCD"), "ABD");
}

/// Invariant: A sheet of another wallet scanned after a wrong one the vaults completed begins anew by itself, and the vaults are asked for it.
/// Regression: The vaults were asked no more once a wallet stood, or the right sheet was refused as another wallet's beside the wrong one.
/// Owner: app
#[test]
fn the_right_sheet_after_a_wrong_one_is_completed_by_the_vault_too() {
    let mut travel = savings(2, "XYZ", false);
    travel.name = "Travel";
    let right = savings(2, "ABC", false);
    let mut run = restoring(&[(&travel, "YZ"), (&right, "BC")], &travel.sheet("XY"));
    answer_the_vault_question(&mut run);
    assert_eq!(cosigners(&mut run, "ABCXYZ"), "XYZ");
    back_to_description(&mut run);
    scanned(&mut run, &right.sheet("AB"));
    assert_eq!(cosigners(&mut run, "ABCXYZ"), "ABC");
}
