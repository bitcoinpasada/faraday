//! A Krux code that holds something other than a seed or a note, opened as a person opens one (on
//! Add a key's Krux code form, the Seed card or What do you have?): what it held goes where its
//! kind goes (`docs/KEF.md` §6), and what has no place there is said not to be taken, on the sheet.

use faraday_forms::Form;
use faraday_strings::EN;

use super::krux_sheet::{PASSPHRASE, add, opened_with};
use super::seed_forms::tap;
use super::{Run, open_keys_page};

/// `held` sealed in a Krux code under [`PASSPHRASE`].
fn sealed(held: &[u8]) -> Vec<u8> {
    faraday_testkit::krux_code(held, PASSPHRASE, b"paper").expect("it is sealed")
}

/// The Pi's panel.
const PI: (u16, u16, u16) = (480, 640, 286);

/// Add a key from Tools at `size`, on its Krux code form: the code sealing `held` scanned there
/// and opened with its passphrase.
fn opened_on_the_form(size: (u16, u16, u16), held: &[u8]) -> Run {
    use faraday_add_key::Press as Add;
    use faraday_ways_in::Press as Way;
    let mut run = Run::start_cameras(size.0, size.1, size.2, &["Camera"]);
    run.watch_text();
    open_keys_page(&mut run, faraday_kernel::Tool::AddKey);
    run.rest();
    tap(&mut run, add(|p| matches!(p, Add::Ways(Way::OtherForms))));
    tap(
        &mut run,
        add(|p| matches!(p, Add::Ways(Way::Form(c)) if *c == Form::Krux.code())),
    );
    tap(&mut run, add(|p| *p == Add::KruxScan));
    run.fixtures.camera_sees_qr(&sealed(held));
    run.rest();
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
    assert!(!texts.iter().any(|t| t == EN.krux_handed), "{texts:?}");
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

/// Invariant: What a Krux code held that has no place here (an address) is said not to be taken, on the sheet that opened it, and is not shown.
/// Regression: The sheet closed on nothing, or the address was drawn or filed, when its kind has no destination.
/// Owner: app
#[test]
fn what_a_code_held_with_no_place_is_said_not_taken() {
    let run = opened_on_the_form(PI, super::spend_backup::ADDRESS.as_bytes());
    let texts = run.texts();
    assert!(texts.iter().any(|t| t == EN.krux_handed), "{texts:?}");
    assert!(
        !texts
            .iter()
            .any(|t| t.contains(super::spend_backup::ADDRESS)),
        "{texts:?}"
    );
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
    assert!(!run.texts().iter().any(|t| t == EN.krux_handed));
}

/// Invariant: An account key a Krux code held, read by What do you have?'s scanner, is said not to be taken, on the sheet that opened it, and is not shown.
/// Regression: The key went to the tab's leftover scan ask, so it was dropped with nothing said, or filled the cosigner key of a form that shapes a wallet from seeds, which nothing on What do you have? asked for.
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
    assert!(texts.iter().any(|t| t == EN.krux_handed), "{texts:?}");
    assert!(
        !texts.iter().any(|t| t.contains("xpub6ELk91Lhb")),
        "{texts:?}"
    );
}
