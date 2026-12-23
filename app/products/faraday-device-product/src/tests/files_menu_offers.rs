//! The offers of a file's menu in Files that take the file to another feature's page, each run by
//! drawn presses from the file's ⋮ to the page open on that file (`main`'s `items::offer`).

use std::path::Path;

use faraday_files_area::{FilesPress, Offer};
use faraday_fixture_adapters::Fixtures;
use faraday_port::bytes::Bytes;
use faraday_port::storage::Carry;
use faraday_present::Pressed as _;
use faraday_present::vault_first::VaultPress;
use faraday_text::Text;

use super::inbox_loader::{kit, pulled};
use super::restore_load_wallet::{restore, restore_page};
use super::{AppPress, ORDINARY, Press, Run, files_press, go_to, krux_sheet};

/// The master key of BIP-32's test vector 1, as a file of one key line.
const KEY_LINE: &str = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
/// The master seed of that vector, as a file of one line of hex.
const KEY_SEED: &str = "000102030405060708090a0b0c0d0e0f";
/// The vector's key at m/0', as a wallet file that names that master key.
const ITS_WALLET: &str = "wpkh([3442193e/0h]xpub68Gmy5EdvgibQVfPdqkBBCHxA5htiqg55crXYuXoQRKfDBFA1WEjWgP6LHhwBZeNK1VTsfTFUHCdrfp1bgwQ9xv5ski8PX9rL2dZXvgGDnw/<0;1>/*)";
/// One codex32 string of a 2 of n seed (BIP 93's test vector 2).
const SHARE: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";

type Held<'a> = (&'a str, &'a [u8]);

/// The product with `public` in the Inbox and `outbox` in the Outbox, as a lock leaves them, and
/// `secret` imported from the boot stick, which is out again; on Files.
pub(super) fn on_files(
    tag: &str,
    secret: &[Held<'_>],
    public: &[Held<'_>],
    outbox: &[Held<'_>],
) -> Run {
    on_files_at((1280, 1600, 160), tag, secret, public, outbox)
}

/// [`on_files`] on a display of `size`.
pub(super) fn on_files_at(
    size: (u16, u16, u16),
    tag: &str,
    secret: &[Held<'_>],
    public: &[Held<'_>],
    outbox: &[Held<'_>],
) -> Run {
    let held = |files: &[Held<'_>]| {
        files
            .iter()
            .map(|(name, bytes)| (Text::of(name), Bytes::new(bytes.to_vec())))
            .collect()
    };
    let stick = kit(&format!("offers-{tag}"), secret);
    let mut fixtures = match secret {
        [] => Fixtures::device(Path::new("")),
        _ => Fixtures::device(&stick.0),
    };
    fixtures.display_of(size.0, size.1, size.2);
    fixtures.carrying(Carry {
        inbox: held(public),
        outbox: held(outbox),
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, size.0, size.1);
    run.watch_text();
    to_files(&mut run);
    if !secret.is_empty() {
        run.touch_where(|p| p.kind() == "faraday-boot-import.Go");
        run.rest();
        pulled(&mut run);
    }
    run
}

pub(super) fn to_files(run: &mut Run) {
    go_to(run, faraday_device::Page::FILES, faraday_home::Place::Files);
    run.rest();
}

/// The menu of the first file listed that offers what `is` says opened, and that line pressed.
pub(super) fn offer(run: &mut Run, is: impl Fn(&Offer) -> bool) {
    let line = files_press(|f| matches!(f, FilesPress::Offer(o) if is(o)));
    let menu = files_press(|f| matches!(f, FilesPress::Menu(_)));
    let hits = run.runtime.hits();
    let menus: Vec<Press> = hits
        .iter()
        .filter(|h| menu(&h.press))
        .map(|h| h.press.clone())
        .collect();
    for row in menus {
        run.touch(&row);
        run.rest();
        if run.draws_where(&line) {
            run.touch_where(line);
            run.rest();
            return;
        }
        run.touch_where(files_press(|f| *f == FilesPress::Close));
        run.rest();
    }
    panic!("no file offers it: {:?}", run.page_lines());
}

/// A share sheet of `DESCRIPTION`'s wallet with its keys at `which`.
pub(super) fn share_sheet(which: &[usize]) -> String {
    let keys: Vec<&str> = super::restore_load_wallet::DESCRIPTION
        .split('[')
        .skip(1)
        .collect();
    let mut s = "# Partial\nName: T\nPolicy: 2 of 3\nFormat: P2WSH\n".to_owned();
    for k in which {
        let (origin, key) = keys[*k].split_once(']').expect("an origin");
        let (fp, path) = origin.split_once('/').expect("a path");
        let xpub = key.split('/').next().expect("a key");
        s.push_str(&format!("\nDerivation: m/{path}\n{fp}: {xpub}\n"));
    }
    s
}

fn page_of(page: faraday_device::Page) -> (&'static str, u32) {
    let a = faraday_device::anchor(page);
    (a.scope, a.n)
}

fn says(run: &mut Run, text: &str) -> bool {
    run.page_lines().iter().any(|l| l.contains(text))
}

/// Invariant: The Load of a key line, an xprv or a master seed in hex, in its file's menu loads its key and shows Wallets, with the wallet of the Inbox that names the key loaded after it, whose own file's Back up then opens its backup; a seed words file's Restore stands on Restore with the seed taken for its slot, and its Check a backup opens My seed makes my wallet with the words in.
/// Regression: The menu made these offers and never drew them, so a seed or a wallet in Files could only be used by going round through another page.
/// Owner: app
#[test]
fn a_seed_files_offers_open_the_pages_that_take_the_seed() {
    use faraday_wallets_area::Page as W;
    let wallet: Held<'_> = ("savings.txt", ITS_WALLET.as_bytes());
    // The one master key, as its xprv and as its seed in hex (KEY-FORMS §6.3).
    for (tag, line) in [("line", KEY_LINE), ("hex", KEY_SEED)] {
        let mut run = on_files(tag, &[("line.txt", line.as_bytes())], &[wallet], &[]);
        offer(&mut run, |o| matches!(o, Offer::LoadKey(_)));
        assert_eq!(
            run.page(),
            page_of(faraday_device::Page::Wallets(W::Wallets))
        );
        // The vector's key is a published one: its caution is answered Keep.
        run.touch_where(|p| p.kind() == "faraday-device.Keep");
        run.rest();
        to_files(&mut run);
        offer(&mut run, |o| matches!(o, Offer::BackUp(_)));
        assert_eq!(
            run.page(),
            page_of(faraday_device::Page::Wallets(W::Backup))
        );
    }

    let words: Held<'_> = ("seed.txt", ORDINARY.as_bytes());
    let mut run = on_files("restore", &[words], &[], &[]);
    offer(&mut run, |o| matches!(o, Offer::Restore(_)));
    assert_eq!(run.page(), restore_page());
    assert!(says(&mut run, krux_sheet::KEY), "{:?}", run.page_lines());

    let mut run = on_files("check", &[words], &[], &[]);
    offer(&mut run, |o| matches!(o, Offer::CheckBackup(_)));
    assert_eq!(
        run.page(),
        page_of(faraday_device::Page::Checks(
            faraday_checks_area::Page::SeedCheck
        ))
    );
    assert!(
        run.draws_where(|p| matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Checks(
                faraday_checks_area::Press::SeedChecks(faraday_present::FlowPress::Own(
                    faraday_seed_checks::Press::NoPass
                ))
            )))
        )),
        "the words are in, so the passphrase is asked: {:?}",
        run.page_lines()
    );
}

/// Invariant: From the menu of one share of a seed Load opens Add a key on the share's form with it in, where Add a key is begun for itself, and Restore opens it begun for the open slot; from a key file's menu Use the key opens Make a new wallet; a Krux code's Open code asks its passphrase and opens the seed in it.
/// Regression: These offers were made and never drawn, so a share or a code in Files had a menu without a way on.
/// Owner: app
#[test]
fn a_share_a_key_and_a_krux_code_open_the_page_that_takes_them() {
    use faraday_keys_area::Page as K;
    for (tag, restore) in [("share-load", false), ("share-restore", true)] {
        let mut run = on_files(tag, &[("share.txt", SHARE.as_bytes())], &[], &[]);
        offer(&mut run, |o| match o {
            Offer::LoadKey(_) => !restore,
            Offer::Restore(_) => restore,
            _ => false,
        });
        assert_eq!(run.page(), page_of(faraday_device::Page::Keys(K::Entry)));
        assert!(
            says(&mut run, "name"),
            "the share of the set called name is in: {:?}",
            run.page_lines()
        );
    }

    let key = ITS_WALLET
        .trim_start_matches("wpkh(")
        .replace("/<0;1>/*)", "");
    let mut run = on_files("key", &[], &[("key.txt", key.as_bytes())], &[]);
    offer(&mut run, |o| matches!(o, Offer::UseKey(_)));
    assert_eq!(
        run.page(),
        page_of(faraday_device::Page::Wallets(
            faraday_wallets_area::Page::Create
        ))
    );

    let mut run = on_files("krux", &[("code.kef", &krux_sheet::code())], &[], &[]);
    offer(&mut run, |o| matches!(o, Offer::OpenCode(_)));
    krux_sheet::opened_with(&mut run, krux_sheet::PASSPHRASE);
    assert!(run.draws_where(super::home_scan::seed_sheet(|_| true)));
}

/// Invariant: From a split sheet's menu Restore from the share files reads every sheet held, so two sheets that hold a 2 of 3's keys between them make its description, its slots open to fill; from the menu of a file waiting for the stick Show as QR brings its code sheet up over Files, titled with the file's name.
/// Regression: A wallet's sheets in Files were one by one scanned again to restore it, and a file could leave only by stick.
/// Owner: app
#[test]
fn share_files_restore_together_and_an_outbox_file_is_shown_as_a_code() {
    let (one, two) = (share_sheet(&[0, 1]), share_sheet(&[1, 2]));
    let mut run = on_files(
        "sheets",
        &[],
        &[("a.txt", one.as_bytes()), ("b.txt", two.as_bytes())],
        &[],
    );
    offer(&mut run, |o| matches!(o, Offer::RestoreShares));
    assert_eq!(run.page(), restore_page());
    run.touch_where(|p| *p == restore(faraday_restore::Press::Vault(VaultPress::No)));
    run.rest();
    assert!(
        run.draws_where(|p| *p == restore(faraday_restore::Press::NotHere))
            && says(&mut run, "bf459b98"),
        "the two sheets are the wallet, its slots to fill: {:?}",
        run.page_lines()
    );

    let mut run = on_files(
        "outbox",
        &[],
        &[],
        &[("savings.txt", ITS_WALLET.as_bytes())],
    );
    let files = run.page();
    offer(&mut run, |o| matches!(o, Offer::ShowQr(_)));
    assert_eq!(run.page(), files, "the sheet stands over Files");
    assert!(
        run.draws_where(|p| matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Scan(
                faraday_scan::Press::QrDone
            )))
        )),
        "the code's sheet is up"
    );
    assert!(run.texts().iter().any(|t| t.contains("savings.txt")));
}
