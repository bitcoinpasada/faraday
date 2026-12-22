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

/// A kit whose one stick, named `stick`, holds `files`; `tag` keeps each test's folder its own.
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
pub(super) fn kit_of(tag: &str, stick: &str, files: &[(&str, &[u8])]) -> Kit {
    let dir = std::env::temp_dir().join(format!(
        "device-product-inbox-loader-{tag}-{}",
        std::process::id()
    ));
    let at = dir.join(stick);
    std::fs::create_dir_all(&at).expect("the kit folder");
    for (name, body) in files {
        std::fs::write(at.join(name), body).expect("the file");
    }
    Kit(dir)
}

/// [`kit_of`], its stick the boot stick.
pub(super) fn kit(tag: &str, files: &[(&str, &[u8])]) -> Kit {
    kit_of(tag, "boot", files)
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
pub(super) fn imported_at(kit: &Kit, (w, h, dpi): (u16, u16, u16)) -> Run {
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
pub(super) fn pulled(run: &mut Run) {
    run.fixtures
        .input(&[Scripted::Stick(StickId(Text::of("boot")), false)]);
    run.settle();
    run.rest();
}

pub(super) fn drawn(run: &Run, text: &str) -> bool {
    run.texts().iter().any(|t| t == text)
}

/// Whether `text` is drawn now or comes up within the time of a few notes: a note waits its
/// turn behind the one on show.
pub(super) fn comes(run: &mut Run, text: &str) -> bool {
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

pub(super) fn files_press(press: faraday_files_area::FilesPress) -> Press {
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
pub(super) const WIDE: (u16, u16, u16) = (1920, 1080, 160);

/// The 2-of-3 test wallet on mainnet: none of its keys is loaded, so the session holds it back.
pub(super) fn savings() -> String {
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

/// Invariant: A key ticked on the sheet of a wallet the Inbox's loader holds back reads "Checked by you" there, and the wallet its hold adds keeps the tick: its page counts one key fewer not checked.
/// Regression: The loader's sheet said "Not checked" of a cosigner's key and took no tick, where main's does, so the keys compared had to be ticked again on the wallet's page.
/// Owner: app
#[test]
fn a_key_ticked_on_the_loaders_sheet_stays_ticked_in_the_added_wallet() {
    let wallet = savings();
    let mut run = imported_at(
        &kit("confirm-tick", &[("savings.txt", wallet.as_bytes())]),
        WIDE,
    );
    let count = |run: &Run, want: &str| run.texts().iter().filter(|t| *t == want).count();
    assert_eq!(count(&run, EN.keycheck_unchecked), 3, "{:?}", run.texts());
    run.touch(&files_press(faraday_files_area::FilesPress::WalletTick(1)));
    run.rest();
    assert_eq!(count(&run, EN.keycheck_checked), 1, "{:?}", run.texts());
    run.hold(&files_press(faraday_files_area::FilesPress::WalletHold));
    run.rest();
    go_to(
        &mut run,
        faraday_device::Page::WALLETS,
        faraday_home::Place::Wallets,
    );
    run.rest();
    run.touch_where(super::wallet_card::card(|c| {
        matches!(c, faraday_wallets::Press::Open(_))
    }));
    run.rest();
    let line = faraday_strings::fill(EN.keycheck_line_many, &["2"]);
    let shown = run.texts().join(" ");
    assert!(shown.contains(&line), "{shown}");
}

/// `descriptor` with each key's origin at the longest path a key here can have: sixteen steps of
/// the largest index, the first one smaller by the key's place. The descriptor's paths as the
/// sheet words them, with the apostrophe, and the text with its checksum left off.
fn far_paths(descriptor: &str) -> (String, Vec<String>) {
    let (mut out, mut shown, mut rest) = (String::new(), Vec::new(), descriptor);
    rest = rest.split('#').next().unwrap_or(rest);
    while let Some((before, from)) = rest.split_once('[') {
        let (origin, after) = from.split_once(']').expect("an origin");
        let mut steps = vec!["2147483647".to_owned(); 16];
        steps[0] = (2_147_483_647 - shown.len()).to_string();
        let fp = origin.split('/').next().unwrap_or("");
        out.push_str(&format!("{before}[{fp}/{}h]", steps.join("h/")));
        shown.push(steps.join("'/") + "'");
        rest = after;
    }
    out.push_str(rest);
    (out, shown)
}

/// Invariant: Each key's path stands whole on the wallet confirmation sheet, the longest path a key here can have included, on the small panel and on a wide window: a person compares it with the key's own device.
/// Regression: The key block cut a long path ("48'/0'/..."), so a person could not compare the path of a key with its device (main draws the fingerprint and the path as a row of their own).
/// Owner: app
#[test]
fn a_key_s_path_stands_whole_on_the_sheet_the_longest_one_too() {
    let (far, paths) = far_paths(&savings());
    assert_eq!(paths.len(), 3);
    for (w, h, dpi) in [(480, 640, 286), WIDE] {
        let kit = kit("far-paths", &[("savings.txt", far.as_bytes())]);
        let mut run = imported_at(&kit, (w, h, dpi));
        assert!(drawn(&run, EN.wallet_confirm_head), "{:?}", run.texts());
        let mut frames = Vec::new();
        run.down_the_page(24, |run| {
            frames.push(run.texts().concat());
            false
        });
        for path in &paths {
            assert!(
                frames.iter().any(|f| f.contains(path.as_str())),
                "{path} whole at {w}x{h}: {frames:?}"
            );
        }
    }
}

/// Invariant: Two wallets of several keys brought in together come up on one sheet after the other, the first headed as the first of two and the next, once the first is answered, as the second of two.
/// Regression: Both sheets had the same head, so the second read as the first not gone away, and nothing said another was to come.
/// Owner: app
#[test]
fn two_wallets_waiting_say_which_of_them_the_sheet_is() {
    let one = savings();
    let other = one
        .split('#')
        .next()
        .unwrap_or(&one)
        .replacen("(2,", "(3,", 1);
    let files = [
        ("savings.txt", one.as_bytes()),
        ("strict.txt", other.as_bytes()),
    ];
    let mut run = imported_at(&kit("confirm-two", &files), WIDE);
    // The head may stand on two lines.
    let headed = |run: &Run, n: &str| {
        let head = faraday_strings::fill(EN.wallet_confirm_head_of, &[n, "2"]);
        run.texts().join(" ").contains(&head)
    };
    assert!(headed(&run, "1"), "{:?}", run.texts());
    let cancel = files_press(faraday_files_area::FilesPress::WalletCancel);
    run.touch_where(|p| *p == cancel);
    run.rest();
    assert!(headed(&run, "2"), "{:?}", run.texts());
    assert!(!headed(&run, "1"));
}

/// Coldcard's export of test seed 1 on mainnet: its BIP-84 account and, where `silent`, its
/// silent payments account beside it.
pub(super) fn export(silent: bool) -> String {
    faraday_testkit::coldcard_export_on(faraday_bip::keys::Network::Mainnet, silent)
}

fn account(which: faraday_present::account::Account) -> Press {
    files_press(faraday_files_area::FilesPress::Account(which))
}

/// The wallets the Wallets page lists, each by its Open: the page opened from Home.
pub(super) fn wallets_listed(run: &mut Run) -> usize {
    super::open_wallets(run);
    run.rest();
    run.runtime
        .hits()
        .iter()
        .filter(|h| {
            matches!(
                &h.press,
                Press::App(AppPress::Device(faraday_device::Press::Wallets(
                    faraday_wallets_area::Press::Wallets(faraday_wallets::Press::Open(_))
                )))
            )
        })
        .count()
}

/// Whether the one wallet's card, opened on the Wallets page, is a silent payments wallet's: its
/// Silent payments line is drawn.
pub(super) fn card_is_silent(run: &mut Run) -> bool {
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Wallets(faraday_wallets::Press::Open(_))
            )))
        )
    });
    run.rest();
    run.watch_text();
    drawn(run, EN.silent_silent_payments)
}

/// Invariant: A Coldcard export of a single-sig and a silent payments account brought in asks which loads on the account sheet over Files, the import's toast waiting for it; each choice adds that account's wallet alone and the toast counts it; Cancel and Escape put the sheet away with neither added and none counted.
/// Regression: The Inbox's loader read one account of such an export and never asked, so a person who brought it could get the account they did not want.
/// Owner: app
#[test]
fn a_coldcard_export_of_two_accounts_asks_which_loads() {
    use faraday_present::account::Account;
    let both = export(true);
    let single_name = faraday_strings::fill(EN.wallet_account_single, &["BIP-84"]);
    for (way, silent) in [(Account::SingleSig, false), (Account::Silent, true)] {
        let k = kit("account", &[("coldcard.json", both.as_bytes())]);
        let mut run = imported(&k);
        assert!(
            drawn(&run, EN.wallet_account_head),
            "the sheet is up: {:?}",
            run.texts()
        );
        assert!(drawn(&run, &single_name) && drawn(&run, EN.wallet_account_silent));
        assert!(
            !drawn(&run, &imported_toast(0, 0, 1)) && !drawn(&run, &imported_toast(1, 0, 1)),
            "the toast waits for the sheet"
        );
        run.touch(&account(way));
        run.rest();
        assert!(!drawn(&run, EN.wallet_account_head), "the sheet is gone");
        assert!(
            comes(&mut run, &imported_toast(1, 0, 1)),
            "{:?}",
            run.texts()
        );
        assert_eq!(
            wallets_listed(&mut run),
            1,
            "one wallet, the account chosen"
        );
        assert_eq!(card_is_silent(&mut run), silent, "{:?}", run.texts());
    }

    // Cancel, then Escape: neither account is added, and the toast counts none.
    for way in [None, Some(Key::Escape)] {
        let k = kit("account-out", &[("coldcard.json", both.as_bytes())]);
        let mut run = imported(&k);
        assert!(drawn(&run, EN.wallet_account_head));
        match way {
            None => run.touch(&files_press(faraday_files_area::FilesPress::AccountCancel)),
            Some(k) => key(&mut run, k),
        }
        run.rest();
        assert!(!drawn(&run, EN.wallet_account_head), "the sheet is gone");
        assert!(
            comes(&mut run, &imported_toast(0, 0, 1)),
            "{:?}",
            run.texts()
        );
        assert_eq!(wallets_listed(&mut run), 0, "neither account is added");
    }
}

/// Invariant: A Coldcard export of its single-sig accounts alone loads its wallet with no account sheet; one whose silent payments account is damaged loads neither account and is said not loaded with that account's line.
/// Regression: Every export asked, or a damaged account was dropped and the other loaded without a word.
/// Owner: app
#[test]
fn a_coldcard_export_of_one_account_loads_with_no_sheet_and_a_damaged_one_is_refused() {
    let one = export(false);
    let k = kit("account-one", &[("coldcard.json", one.as_bytes())]);
    let mut run = imported(&k);
    assert!(!drawn(&run, EN.wallet_account_head), "{:?}", run.texts());
    assert!(
        comes(&mut run, &imported_toast(1, 0, 1)),
        "{:?}",
        run.texts()
    );
    assert_eq!(wallets_listed(&mut run), 1);

    let damaged = export(true).replace("m/352'/0'/0'", "m/352'/1'/0'");
    let k = kit("account-damaged", &[("coldcard.json", damaged.as_bytes())]);
    let mut run = imported(&k);
    assert!(!drawn(&run, EN.wallet_account_head), "{:?}", run.texts());
    let mut said = false;
    for _ in 0..60 {
        // The note may wrap: its lines read in order, joined by the spaces they broke at.
        if run.texts().join(" ").contains(EN.wallet_sp_origin) {
            said = true;
            break;
        }
        run.fixtures.advance(250);
        run.settle();
        run.rest();
    }
    assert!(said, "{:?}", run.texts());
    assert_eq!(wallets_listed(&mut run), 0);
}

/// Invariant: A descriptor file brought in with its checksum comes up on the confirmation sheet with that checksum and "holds", never "worked out here, none given".
/// Regression: The Inbox's loader made the sheet without the checksum the file gave, so the sheet read a checksum the setup gave as worked out here.
/// Owner: app
#[test]
fn a_descriptor_file_with_its_checksum_reads_holds_on_its_sheet() {
    let wallet = savings();
    let (_, sum) = wallet
        .rsplit_once('#')
        .expect("the file gives its checksum");
    let kit = kit("given", &[("savings.txt", wallet.as_bytes())]);
    let run = imported_at(&kit, WIDE);
    assert!(drawn(&run, EN.wallet_confirm_head), "{:?}", run.texts());
    let holds = faraday_strings::fill(EN.mscheck_checksum_holds, &[sum]);
    assert!(drawn(&run, &holds), "{:?}", run.texts());
    assert!(
        !run.texts()
            .iter()
            .any(|t| t.contains(super::multisig_pick::worked_out())),
        "{:?}",
        run.texts()
    );
}
