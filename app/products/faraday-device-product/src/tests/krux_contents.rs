//! A Krux code that holds something other than a seed or a note, opened as a person opens one (on
//! Add a key's Krux code form, the Seed card or What do you have?): what it held goes where its
//! kind goes (`docs/KEF.md` §6). An aezeed, and a code still sealed, stand as the read card; a
//! public kind Files knows is filed; any other with no place there is named as not taken, on the
//! sheet.

use faraday_forms::Form;
use faraday_strings::EN;

use super::krux_sheet::{PASSPHRASE, add, opened_with};
use super::seed_forms::tap;
use super::{Run, open_keys_page};

/// The sheet's line that names `label` as not taken here.
pub(super) fn not_taken(label: &str) -> String {
    faraday_text::Text::fill(EN.krux_handed, &[label]).to_string()
}

/// Whether a line says that something a code held is not taken here.
pub(super) fn says_not_taken(texts: &[String]) -> bool {
    let (head, tail) = EN.krux_handed.split_once("{}").expect("it names a kind");
    texts
        .iter()
        .any(|t| t.starts_with(head) && t.ends_with(tail) && t.len() > head.len() + tail.len())
}

/// A press on the scan sheet's own controls.
fn scan_press(is: impl Fn(&faraday_scan::Press) -> bool) -> impl Fn(&crate::Press) -> bool {
    move |p| matches!(p, crate::Press::App(crate::AppPress::Device(faraday_device::Press::Scan(s))) if is(s))
}

/// `held` sealed in a Krux code under [`PASSPHRASE`].
pub(super) fn sealed(held: &[u8]) -> Vec<u8> {
    faraday_testkit::krux_code(held, PASSPHRASE, b"paper").expect("it is sealed")
}

/// The Pi's panel.
const PI: (u16, u16, u16) = (480, 640, 286);

/// Add a key from Tools, on its Krux code form.
pub(super) fn to_the_form(run: &mut Run) {
    use faraday_add_key::Press as Add;
    use faraday_ways_in::Press as Way;
    open_keys_page(run, faraday_kernel::Tool::AddKey);
    run.rest();
    tap(run, add(|p| matches!(p, Add::Ways(Way::OtherForms))));
    tap(
        run,
        add(|p| matches!(p, Add::Ways(Way::Form(c)) if *c == Form::Krux.code())),
    );
}

/// The form's Scan, and the code sealing `held` read by it: its passphrase sheet is up.
pub(super) fn scanned_there(run: &mut Run, held: &[u8]) {
    tap(run, add(|p| *p == faraday_add_key::Press::KruxScan));
    run.fixtures.camera_sees_qr(&sealed(held));
    run.rest();
}

/// Add a key from Tools at `size`, on its Krux code form: the code sealing `held` scanned there,
/// its passphrase sheet up.
fn read_on_the_form(size: (u16, u16, u16), held: &[u8]) -> Run {
    let mut run = Run::start_cameras(size.0, size.1, size.2, &["Camera"]);
    run.watch_text();
    to_the_form(&mut run);
    scanned_there(&mut run, held);
    run
}

/// [`read_on_the_form`], the code opened with its passphrase.
fn opened_on_the_form(size: (u16, u16, u16), held: &[u8]) -> Run {
    let mut run = read_on_the_form(size, held);
    opened_with(&mut run, PASSPHRASE);
    run
}

/// Invariant: A codex32 string a Krux code held opens Add a key's codex32 form with the string in, and the sheet goes.
/// Regression: What the code held was dropped with "not taken here", so a share kept in a Krux code could not be loaded (main's `kef_road_after_seed`, `scan_part_routed`).
/// Owner: app
#[test]
fn a_codex32_string_a_code_held_opens_its_form_with_it_in() {
    let run = opened_on_the_form(PI, super::create_codex32::HAND_MADE[0].as_bytes());
    assert!(
        run.draws_where(add(|p| *p == faraday_add_key::Press::Part)),
        "the codex32 form: {:?}",
        run.texts()
    );
    let texts = run.texts();
    assert!(
        texts.iter().any(|t| t == EN.entry_form_count_one),
        "the string is in: {texts:?}"
    );
    assert!(!says_not_taken(&texts), "{texts:?}");
}

/// Invariant: A wallet description a Krux code held goes to the wallet's confirmation sheet, as one read on Home's Scan does, and its hold lands on Home.
/// Regression: The description was dropped with "not taken here", or opened Restore (F356 point 2).
/// Owner: app
#[test]
fn a_description_a_code_held_loads_the_wallet_on_home() {
    let mut run = opened_on_the_form(PI, super::restore_load_wallet::DESCRIPTION.as_bytes());
    let confirming = |run: &Run| {
        run.texts()
            .iter()
            .any(|t| t.starts_with(EN.wallet_confirm_head))
    };
    assert!(confirming(&run), "its sheet is up: {:?}", run.texts());
    run.hold(&crate::Press::App(crate::AppPress::Device(
        faraday_device::Press::Files(faraday_files_area::Press::Files(
            faraday_files_area::FilesPress::WalletHold,
        )),
    )));
    run.rest();
    assert_eq!(run.page(), super::home_scan::home_page(), "Home");
    assert!(!confirming(&run), "{:?}", run.texts());
}

/// A private key in WIF, which no form of Add a key takes.
pub(super) const WIF: &str = "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn";

/// Invariant: An address a Krux code held opens Check an address with it in.
/// Regression: The address was only said not to be taken, or was filed, where main's scanner handed it to its address check.
/// Owner: app
#[test]
fn an_address_a_code_held_is_taken_to_its_check() {
    let mut run = opened_on_the_form(PI, super::spend_backup::ADDRESS.as_bytes());
    let check = faraday_device::anchor(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::CheckAddress,
    ));
    assert_eq!(run.page(), (check.scope, check.n));
    assert!(
        run.page_lines()
            .concat()
            .replace(' ', "")
            .contains(super::spend_backup::ADDRESS),
        "{:?}",
        run.page_lines()
    );
    assert!(!says_not_taken(&run.texts()));
}

/// Invariant: An account key or a GPG public key a Krux code held is filed, the GPG key under its own name, and Files opens and says the name it has there.
/// Regression: It was only said not to be taken, so a public key kept in a Krux code never reached Files, where main filed it.
/// Owner: app
#[test]
fn a_public_key_a_code_held_is_filed_and_said() {
    let (cert, _) = faraday_testkit::gpg_to_restore().expect("a GPG key");
    let key = super::spend_backup::COSIGNERS[0].as_bytes();
    let own = faraday_backup_flow::scanned_gpg_name(cert.as_ref()).expect("its own name");
    let files = faraday_device::anchor(faraday_device::Page::FILES);
    for (held, name) in [(key, "scanned.txt"), (cert.as_ref(), own.as_str())] {
        let mut run = opened_on_the_form((1280, 800, 96), held);
        assert_eq!(run.page(), (files.scope, files.n), "{name}");
        let said = faraday_strings::fill(EN.scanned_is_in_files, &[name]);
        assert!(run.texts().contains(&said), "{:?}", run.texts());
        let lines = run.page_lines();
        assert!(lines.iter().any(|t| t == name), "{lines:?}");
    }
}

/// Invariant: What a Krux code held that has no place here (a private key in WIF) is said not to be taken, on the sheet that opened it, and is neither shown nor filed.
/// Regression: The sheet closed on nothing, or the key was drawn or filed, when its kind has no destination.
/// Owner: app
#[test]
fn what_a_code_held_with_no_place_is_said_not_taken() {
    let run = opened_on_the_form(PI, WIF.as_bytes());
    let texts = run.texts();
    assert!(texts.contains(&not_taken(EN.read_private_key)), "{texts:?}");
    assert!(!texts.iter().any(|t| t.contains(WIF)), "{texts:?}");
}

/// Invariant: A codex32 secret a Krux code held, read on My seed makes my wallet's Seed card, is the card's seed: its Account card comes next, as for a string read by the card's scanner.
/// Regression: The card's code was opened and its string dropped with "not taken here", or went to Add a key and loaded a key in place of answering the card (main's `kef_road_after_seed`, `seed_check::take_part`).
/// Owner: app
#[test]
fn a_codex32_secret_a_code_held_is_the_seed_cards_seed() {
    use super::seed_forms::{at_the_seed_card, seed};
    use faraday_seed_checks::Press as SeedPress;
    let mut run = Run::start_cameras(PI.0, PI.1, PI.2, &["Camera"]);
    run.watch_text();
    at_the_seed_card(&mut run);
    tap(
        &mut run,
        seed(|p| matches!(p, SeedPress::Ways(faraday_ways_in::Press::Scan))),
    );
    run.fixtures
        .camera_sees_qr(&sealed(b"ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw"));
    run.rest();
    opened_with(&mut run, PASSPHRASE);
    assert!(
        run.draws_where(seed(|p| {
            *p == SeedPress::Pick(faraday_seed_checks::Account::NativeSegwit)
        })),
        "the Account card: {:?}",
        run.texts()
    );
    assert!(!says_not_taken(&run.texts()));
}

/// Invariant: An account key a Krux code held, read by What do you have?'s scanner, is named as not taken, on the sheet that opened it, and is not shown.
/// Regression: The key went to the tab's leftover scan ask, so it was dropped with nothing said, or filled the cosigner key of a form that shapes a wallet from seeds, which nothing on What do you have? asked for; or the line did not say what the code held.
/// Owner: app
#[test]
fn an_account_key_a_code_held_is_not_taken_by_what_do_you_have() {
    use super::spend_backup::{COSIGNERS, from_tools, own};
    let mut run = Run::start_cameras(PI.0, PI.1, PI.2, &["Camera"]);
    from_tools(&mut run);
    if !run.fixtures.camera_running() {
        run.bring_where(own(faraday_spend_backup::Press::Scan));
        run.rest();
    }
    run.fixtures
        .camera_sees_qr(&sealed(COSIGNERS[0].as_bytes()));
    run.rest();
    opened_with(&mut run, PASSPHRASE);
    let texts = run.texts();
    assert!(texts.contains(&not_taken(EN.read_account_key)), "{texts:?}");
    assert!(
        !texts.iter().any(|t| t.contains("xpub6ELk91Lhb")),
        "{texts:?}"
    );
}

/// Invariant: An LND aezeed a Krux code held stands as the read card, which names it and offers no way over the device does not take, and the sheet's line does not say it was not taken.
/// Regression: The aezeed was only said not to be taken, or its card offered Use in Lightning, which leads nowhere (main's `kef_road_after_seed` showed it the read card).
/// Owner: app
#[test]
fn an_aezeed_a_code_held_stands_as_the_read_card() {
    let run = opened_on_the_form(PI, super::convert_sources::AEZEED.as_bytes());
    let texts = run.texts();
    assert!(texts.iter().any(|t| t == EN.read_aezeed), "{texts:?}");
    assert!(
        !texts.iter().any(|t| t == EN.read_go_lightning),
        "{texts:?}"
    );
    assert!(!run.draws_where(scan_press(|p| matches!(p, faraday_scan::Press::Go(_)))));
    assert!(!says_not_taken(&texts), "{texts:?}");
    assert!(
        !texts.iter().any(|t| t.contains("judge emerge")),
        "{texts:?}"
    );
}

/// Invariant: A Krux code held in a Krux code and let go on with Not encrypted stands as the read card of an unknown code in place of the sheet, and the card does not offer to open it.
/// Regression: The code inside was only said not to be taken, or carded as a new Krux code (main's `kef_road_after_seed`: `unknown_kind`).
/// Owner: app
#[test]
fn a_code_still_sealed_stands_as_the_read_card() {
    use super::krux_sheet::sheet;
    use faraday_krux::Press as KruxPress;
    let inner = faraday_codec::kef::base43_encode(&sealed(b"inside"));
    let mut run = opened_on_the_form(PI, inner.as_bytes());
    tap(&mut run, sheet(|k| *k == KruxPress::NotEncrypted));
    let texts = run.texts();
    assert!(texts.iter().any(|t| t == EN.read_text), "{texts:?}");
    assert!(!run.draws_where(sheet(|_| true)), "the sheet is gone");
    assert!(!texts.iter().any(|t| t == EN.kef_open), "{texts:?}");
    assert!(!says_not_taken(&texts), "{texts:?}");
}

/// Invariant: A BIP-32 master extended private key a Krux code held, opened on Add a key's Krux code form, loads as the key it is.
/// Regression: The key was dropped with "not taken here", where main's scanner sent a master xprv to Add a key's xprv form (F356 point 2).
/// Owner: app
#[test]
fn a_master_xprv_a_code_held_loads_its_key() {
    // BIP-32's test vector 1: its master key, whose fingerprint is 3442193e.
    const XPRV: &str = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
    let mut run = opened_on_the_form(PI, XPRV.as_bytes());
    assert!(
        super::seed_forms::reads(&mut run, "3442193e"),
        "{:?}",
        run.page_lines()
    );
    assert!(!says_not_taken(&run.texts()));
}

/// Invariant: A codex32 share a Krux code held, read by What do you have?'s scanner, opens Add a key's codex32 form with the share in; the share that completes the set, read on the form's own Scan, brings the person back to the tab.
/// Regression: The share was dropped with "not taken here", or Add a key forgot it was begun for the tab (main's `intake_key_part`).
/// Owner: app
#[test]
fn a_share_a_code_held_opens_its_form_for_what_do_you_have() {
    use super::create_codex32::HAND_MADE;
    use super::spend_backup::{from_tools, own, said, tab_page};
    use faraday_add_key::Press as Add;
    let mut run = Run::start_cameras(1280, 800, 96, &["Camera"]);
    from_tools(&mut run);
    run.bring_where(own(faraday_spend_backup::Press::Scan));
    run.rest();
    run.fixtures
        .camera_sees_qr(&sealed(HAND_MADE[0].as_bytes()));
    run.rest();
    opened_with(&mut run, PASSPHRASE);
    let texts = run.texts();
    assert!(
        texts.iter().any(|t| t == EN.entry_form_count_one),
        "the share is in its form: {texts:?}"
    );
    run.bring_where(add(|p| *p == Add::Ways(faraday_ways_in::Press::Scan)));
    run.rest();
    run.fixtures.camera_sees_qr(HAND_MADE[1].as_bytes());
    run.rest();
    assert_eq!(run.page(), tab_page(), "{:?}", said(&mut run));
}

/// Invariant: A wallet description a Krux code held that does not load is said on the sheet that opened the code, which stays up.
/// Regression: The sheet closed and the refusal was a passing note, so the person was left with nothing loaded and nothing on screen saying why (F356 point 9).
/// Owner: app
#[test]
fn a_description_a_code_held_that_does_not_load_is_said_on_the_sheet() {
    use super::home_scan::{description_not_loading, says_not_loaded};
    let run = opened_on_the_form(PI, description_not_loading().as_bytes());
    assert!(says_not_loaded(&run.texts()), "{:?}", run.texts());
    assert!(
        run.draws_where(super::krux_sheet::sheet(|_| true)),
        "the sheet stays: {:?}",
        run.texts()
    );
}

/// Invariant: After a Krux code's description was cancelled on its confirmation sheet, a description read by a later code's read card's Scan again that does not load is said on that scan, open with its camera on, and no Krux sheet comes up.
/// Regression: The device remembered the first code as the one whose description was loading, so the refusal brought the Krux sheet back up and the scan in use stayed closed (F356 point 9).
/// Owner: app
#[test]
fn a_description_scanned_after_a_cancelled_krux_one_is_said_on_the_scan() {
    use super::home_scan::{description_not_loading, says_not_loaded};
    use super::krux_sheet::sheet;
    let files = |is: fn(&faraday_files_area::FilesPress) -> bool| {
        move |p: &crate::Press| {
            matches!(
                p,
                crate::Press::App(crate::AppPress::Device(faraday_device::Press::Files(
                    faraday_files_area::Press::Files(f)
                ))) if is(f)
            )
        }
    };
    let aezeed = sealed(super::convert_sources::AEZEED.as_bytes());
    let (mut run, _kit) =
        super::krux_reads::in_the_inbox("cancelled", &[("aezeed.kef", aezeed)], PI);
    run.fixtures.camera(&["Camera"]);
    run.settle();
    run.watch_text();
    to_the_form(&mut run);
    scanned_there(&mut run, super::restore_load_wallet::DESCRIPTION.as_bytes());
    opened_with(&mut run, PASSPHRASE);
    tap(
        &mut run,
        files(|f| *f == faraday_files_area::FilesPress::WalletCancel),
    );
    // The form's From Files asks no scan.
    tap(
        &mut run,
        add(|p| matches!(p, faraday_add_key::Press::KruxFile(_))),
    );
    opened_with(&mut run, PASSPHRASE);
    tap(
        &mut run,
        scan_press(|p| matches!(p, faraday_scan::Press::Again)),
    );
    assert!(run.fixtures.camera_running(), "{:?}", run.texts());
    run.fixtures
        .camera_sees_qr(description_not_loading().as_bytes());
    run.rest();
    assert!(says_not_loaded(&run.texts()), "{:?}", run.texts());
    assert!(!run.draws_where(sheet(|_| true)), "{:?}", run.texts());
    assert!(run.fixtures.camera_running(), "the scan stays open");
}
