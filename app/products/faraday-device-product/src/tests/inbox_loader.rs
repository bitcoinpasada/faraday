//! The boot stick's Import, run whole by drawn presses: what the Inbox's loader loads of the files
//! it brought (a words file with its passphrase file, a SLIP-39 set, a codex32 set, a wallet of
//! several keys through its confirmation sheet), what it leaves (a short set, a key line), and
//! what the person is told.

use faraday_fixture_adapters::Scripted;
use faraday_port::event::Key;
use faraday_port::storage::StickId;
use faraday_present::Pressed as _;
use faraday_strings::EN;
use faraday_text::Text;

use super::{AppPress, Kit, ORDINARY, Press, Run, go_to, key};

/// SLIP-39's fourth vector: two shares of a 2-of-3 set, of one 128-bit secret.
const SLIP_A: &str = "shadow pistol academic always adequate wildlife fancy gross oasis cylinder mustang wrist rescue view short owner flip making coding armed";
const SLIP_B: &str = "shadow pistol academic acid actress prayer class unknown daughter sweater depict flip twice unkind craft early superior advocate guest smoking";
/// BIP-93's second vector: two strings of a 2-of-3 codex32 set.
const CODEX_A: &str = "MS12NAMEA320ZYXWVUTSRQPNMLKJHGFEDCAXRPP870HKKQRM";
const CODEX_C: &str = "MS12NAMECACDEFGHJKLMNPQRSTUVWXYZ023FTR2GDZMPY6PN";
/// The master fingerprints of [`ORDINARY`] with no passphrase and with "correct horse".
const ALONE: &str = "bf459b98";
const WITH_HORSE: &str = "219ae2e6";

/// A kit whose one stick, the boot stick, holds `files`; `tag` keeps each test's folder its own.
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
fn kit(tag: &str, files: &[(&str, &[u8])]) -> Kit {
    let dir = std::env::temp_dir().join(format!(
        "device-product-inbox-loader-{tag}-{}",
        std::process::id()
    ));
    let at = dir.join("boot");
    std::fs::create_dir_all(&at).expect("the kit folder");
    for (name, body) in files {
        std::fs::write(at.join(name), body).expect("the file");
    }
    Kit(dir)
}

fn import(kind: &'static str) -> impl Fn(&Press) -> bool {
    move |p: &Press| p.kind() == kind
}

/// The product with the kit's boot stick in, on Files, on the small panel, its import list
/// pressed through Import: every file is ticked until the person unticks one.
fn imported(kit: &Kit) -> Run {
    imported_at(kit, (480, 640, 286))
}

/// [`imported`] on a display of that width, height and density.
fn imported_at(kit: &Kit, (w, h, dpi): (u16, u16, u16)) -> Run {
    let mut run = Run::start_kit(&kit.0, w, h, dpi);
    run.watch_text();
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    run.touch_where(import("faraday-boot-import.Go"));
    run.rest();
    run
}

/// The boot stick pulled, and Files shown again.
fn pulled(run: &mut Run) {
    run.fixtures
        .input(&[Scripted::Stick(StickId(Text::of("boot")), false)]);
    run.settle();
    run.rest();
}

fn drawn(run: &Run, text: &str) -> bool {
    run.texts().iter().any(|t| t == text)
}

/// Whether `text` is drawn now or comes up within the time of a few notes: a note waits its
/// turn behind the one on show.
fn comes(run: &mut Run, text: &str) -> bool {
    for _ in 0..60 {
        if drawn(run, text) {
            return true;
        }
        run.fixtures.advance(250);
        run.settle();
        run.rest();
    }
    false
}

fn drawn_in(run: &Run, part: &str) -> bool {
    run.texts().iter().any(|t| t.contains(part))
}

/// "Stick removed · n key(s) loaded", or "Stick removed" for none.
fn removed(n: usize) -> String {
    match n {
        0 => faraday_strings::fill(EN.sticks_changed_removed_only, &[EN.medium_stick]),
        1 => faraday_strings::fill(
            EN.sticks_changed_removed,
            &[EN.medium_stick, "1", EN.sticks_changed_key],
        ),
        n => faraday_strings::fill(
            EN.sticks_changed_removed,
            &[EN.medium_stick, &n.to_string(), EN.sticks_changed_keys],
        ),
    }
}

/// The import's toast: "Imported w wallet(s) · k key(s) · f file(s)".
fn imported_toast(wallets: usize, keys: usize, files: usize) -> String {
    let count =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    faraday_strings::fill(
        EN.boot_import_imported,
        &[
            &count(
                wallets,
                EN.boot_import_wallet_inline,
                EN.boot_import_wallets_inline,
            ),
            &count(keys, EN.boot_import_key, EN.boot_import_keys),
            &count(files, EN.boot_import_file, EN.boot_import_files_inline),
        ],
    )
}

fn files_press(press: faraday_files_area::FilesPress) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Files(
        faraday_files_area::Press::Files(press),
    )))
}

/// Invariant: A words file brought with the passphrase file named for the key the two make loads at the pull as that one key, with the passphrase, and not as the words' own key; a passphrase file named for another key leaves the words to load alone.
/// Regression: The Inbox's loader read only a words file, so the words loaded without the passphrase kept beside them, as another key.
/// Owner: app
#[test]
fn a_words_file_and_its_passphrase_file_load_as_one_key_at_the_pull() {
    let pass_name = format!("passphrase-{WITH_HORSE}.txt");
    let pair = kit(
        "pair",
        &[
            ("words.txt", ORDINARY.as_bytes()),
            (pass_name.as_str(), b"correct horse\n"),
        ],
    );
    let mut run = imported(&pair);
    assert!(drawn(&run, &imported_toast(0, 0, 2)), "{:?}", run.texts());
    pulled(&mut run);
    assert!(comes(&mut run, &removed(1)), "{:?}", run.texts());
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    assert!(drawn_in(&run, WITH_HORSE), "{:?}", run.texts());
    assert!(!drawn_in(&run, ALONE), "the words did not load alone");

    // A passphrase file named for no key these words make: the words load alone.
    let other = kit_other("pair-other");
    let mut run = imported(&other);
    pulled(&mut run);
    assert!(comes(&mut run, &removed(1)), "{:?}", run.texts());
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    assert!(drawn_in(&run, ALONE), "{:?}", run.texts());
    assert!(!drawn_in(&run, WITH_HORSE));
}

fn kit_other(tag: &str) -> Kit {
    kit(
        tag,
        &[
            ("words.txt", ORDINARY.as_bytes()),
            ("passphrase-00000000.txt", b"correct horse\n"),
        ],
    )
}

/// Invariant: Two shares of a 2-of-3 SLIP-39 set brought in load at the pull as one key; one share alone loads nothing and Files says how many of how many it holds.
/// Regression: The Inbox's loader left SLIP-39 shares unread, so a split seed brought on the boot stick never loaded.
/// Owner: app
#[test]
fn a_slip39_set_loads_as_one_key_and_a_short_one_waits_with_its_line() {
    let set = kit(
        "slip",
        &[("a.txt", SLIP_A.as_bytes()), ("b.txt", SLIP_B.as_bytes())],
    );
    let mut run = imported(&set);
    pulled(&mut run);
    assert!(comes(&mut run, &removed(1)), "{:?}", run.texts());

    let short = kit_one("slip-short", SLIP_A);
    let mut run = imported(&short);
    pulled(&mut run);
    assert!(comes(&mut run, &removed(0)), "{:?}", run.texts());
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    let line = faraday_strings::fill(EN.inbox_slip_39_shares, &["1", "2"]);
    assert!(drawn(&run, &line), "{:?}", run.texts());
}

fn kit_one(tag: &str, text: &str) -> Kit {
    kit(tag, &[("a.txt", text.as_bytes())])
}

/// Invariant: Two strings of a 2-of-3 codex32 set brought in load at the pull as one key; one string alone loads nothing and Files says how many of how many it holds.
/// Regression: The Inbox's loader left codex32 strings unread, so a split seed brought on the boot stick never loaded.
/// Owner: app
#[test]
fn a_codex32_set_loads_as_one_key_and_a_short_one_waits_with_its_line() {
    let set = kit(
        "codex",
        &[("a.txt", CODEX_A.as_bytes()), ("c.txt", CODEX_C.as_bytes())],
    );
    let mut run = imported(&set);
    pulled(&mut run);
    assert!(comes(&mut run, &removed(1)), "{:?}", run.texts());

    let short = kit_one("codex-short", CODEX_A);
    let mut run = imported(&short);
    pulled(&mut run);
    assert!(comes(&mut run, &removed(0)), "{:?}", run.texts());
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    let line = faraday_strings::fill(EN.inbox_codex32_shares_inline, &["1", "2"]);
    assert!(drawn(&run, &line), "{:?}", run.texts());
}

/// Invariant: A file of one extended private key brought in is put in Files and loads at no time, neither at Import nor at the pull.
/// Regression: A key line would load by itself, where a listed one loads only when the person opens it (a hex one may be a hash).
/// Owner: app
#[test]
fn a_key_line_brought_in_loads_at_no_time() {
    const XPRV: &str = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
    let line = kit_one("line", XPRV);
    let mut run = imported(&line);
    assert!(drawn(&run, &imported_toast(0, 0, 1)), "{:?}", run.texts());
    pulled(&mut run);
    assert!(comes(&mut run, &removed(0)), "{:?}", run.texts());
}

/// Whether Files' panel of what the files give still lists the wallet as one to load: it lists
/// none the session holds.
fn offered(run: &Run) -> bool {
    drawn(run, "Savings")
}

/// A window wide and tall enough for the sheet of a wallet of three keys whole.
const WIDE: (u16, u16, u16) = (1920, 1080, 160);

/// The 2-of-3 test wallet on mainnet: none of its keys is loaded, so the session holds it back.
fn savings() -> String {
    faraday_testkit::savings_on(faraday_bip::keys::Network::Mainnet)
}

/// Invariant: A wallet of several keys brought in comes up on the wallet confirmation sheet over Files, and the import's toast waits for it: the sheet's hold adds it and the toast counts it; Cancel and Escape put the sheet away with the wallet not added and not counted.
/// Regression: The session held such a wallet back and the Inbox's loader dropped it, so a multisig wallet brought on the boot stick never loaded and no sheet asked.
/// Owner: app
#[test]
fn a_wallet_of_several_keys_waits_for_its_sheet_and_its_hold_adds_it() {
    let wallet = savings();
    let first = kit("confirm", &[("savings.txt", wallet.as_bytes())]);
    let mut run = imported_at(&first, WIDE);
    let hold = files_press(faraday_files_area::FilesPress::WalletHold);
    assert!(
        drawn(&run, EN.wallet_confirm_head),
        "the sheet is up: {:?}",
        run.texts()
    );
    assert!(
        !drawn(&run, &imported_toast(0, 0, 1)) && !drawn(&run, &imported_toast(1, 0, 1)),
        "the toast waits for the sheet"
    );
    run.hold(&hold);
    assert!(drawn(&run, &imported_toast(1, 0, 1)), "{:?}", run.texts());
    assert!(!drawn(&run, EN.wallet_confirm_head), "the sheet is gone");
    assert!(!offered(&run), "the wallet is added: {:?}", run.texts());

    // Cancel, then Escape: the wallet is not added, and the toast does not count it.
    let cancel = files_press(faraday_files_area::FilesPress::WalletCancel);
    for way in [None, Some(Key::Escape)] {
        let out = kit("confirm-out", &[("savings.txt", wallet.as_bytes())]);
        let mut run = imported_at(&out, WIDE);
        assert!(drawn(&run, EN.wallet_confirm_head));
        match way {
            None => run.touch_where(|p| *p == cancel),
            Some(k) => key(&mut run, k),
        }
        run.rest();
        assert!(!drawn(&run, EN.wallet_confirm_head), "the sheet is gone");
        assert!(drawn(&run, &imported_toast(0, 0, 1)), "{:?}", run.texts());
        assert!(offered(&run), "the wallet is not added: {:?}", run.texts());
    }
}
