//! Home's Scan while a multisig being made waits for a cosigner's key, and the key held here shown
//! to the cosigners, by drawn presses and the fixture's camera (`docs/WALLETS.md` §14).

use faraday_create::{KeyOut, NewKind, Press as C};
use faraday_present::Pressed as _;
use faraday_strings::EN;

use super::home_scan::{WIDE, open_scan, seed_sheet, seed_sheet_up, seeds};
use super::{AppPress, Press, Run, create_press, has};

/// A cosigner's native SegWit multisig account key on Bitcoin, with its origin.
const KEY: &str = "[0f056943/48h/0h/0h/2h]xpub6EfEGa5isJbQFSswM5Uptw5BSq2Td1ZDJr3QUNUcMySpC7itZ3ccypVHtLPnvMzKQ2qxrAgH49vhVxRcaQLFbixAVRR8RACrYTp88Uv9h8Z";

/// Make a new wallet on Keys for a multisig of three, Key 1 the key Home's Scan loaded.
pub(super) fn key_1_held() -> Run {
    let (code, title, ..) = &seeds()[0];
    let mut run = seed_sheet_up(WIDE[0], code, title);
    run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::Plain));
    run.rest();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    run.rest();
    let no = faraday_present::vault_first::VaultPress::No;
    for press in [C::Vault(no), C::Kind(NewKind::Multi.index())] {
        run.touch(&create_press(press));
        run.rest();
    }
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Create(faraday_present::FlowPress::Own(C::SlotHere(
                    0,
                    _
                )))
            )))
        )
    });
    run.rest();
    run
}

/// Invariant: With Key 1 of a multisig a key held here, Home opened and its Scan pressed, a cosigner's key read by the camera stands in Key 2 with Make a new wallet on screen and Key 3 asked next; Key 1 opened again shows its xpub as a code, titled for the key.
/// Regression: Home's Scan said it does not take an account key, and a held key had no way out of its slot: a cosigner's key had to be scanned on its slot, and the held one read out of another page.
/// Owner: app
#[test]
fn a_cosigners_key_scanned_at_home_stands_in_the_slot_that_waits() {
    let mut run = key_1_held();
    run.touch(&Press::App(AppPress::Open(super::Page::Device(
        faraday_device::Page::Home,
    ))));
    run.rest();
    run.touch(&open_scan());
    run.fixtures.camera_sees_qr(KEY.as_bytes());
    run.rest();
    assert!(!run.fixtures.camera_running(), "the read ended the scan");
    assert!(
        has(&run, &create_press(C::Scan(2))),
        "Make a new wallet asks for Key 3: {:?}",
        run.texts()
    );
    let shown = run.texts();
    let name = EN.create_slot_mark.replace("{}", "2");
    let row = shown.iter().rposition(|t| *t == name);
    assert!(
        row.and_then(|i| shown.get(i + 1))
            .is_some_and(|t| t.contains("0f056943")),
        "the key stands in Key 2: {shown:?}"
    );

    run.touch(&create_press(C::SlotPick(0)));
    run.rest();
    run.touch(&create_press(C::KeyOut(0, KeyOut::Code)));
    run.rest();
    let title = faraday_strings::fill(
        EN.code_view_xpub_kind,
        &["bf459b98", EN.create_multisig_native],
    );
    assert!(
        run.texts().contains(&title),
        "the code is up, titled for Key 1: {:?}",
        run.texts()
    );
}

/// Invariant: While a slot of a multisig being made waits for a cosigner's key, a wallet's description with no one key for it, read on Home's Scan, is still loaded as a wallet: its confirmation sheet is up over Home, and Make a new wallet does not open.
/// Regression: Every description scanned while a slot waited went to the slot, so Home's Scan loaded no wallet until the one being made was done.
/// Owner: app
#[test]
fn a_wallet_scanned_at_home_is_loaded_while_a_slot_waits() {
    let mut run = key_1_held();
    run.touch(&Press::App(AppPress::Open(super::Page::Device(
        faraday_device::Page::Home,
    ))));
    run.rest();
    run.touch(&open_scan());
    run.fixtures
        .camera_sees_qr(super::restore_load_wallet::DESCRIPTION.as_bytes());
    run.rest();
    assert!(
        run.texts()
            .iter()
            .any(|t| t.starts_with(EN.wallet_confirm_head)),
        "the wallet's sheet is up: {:?}",
        run.texts()
    );
    assert_eq!(run.page(), super::home_scan::home_page(), "Home stays");
}

/// Invariant: While a slot of a multisig being made waits for a cosigner's key, a description Home's Scan reads that does not load leaves the scan taking that key: shown next, it stands in the slot.
/// Regression: The scan came back as plain Home's Scan, which said the account key was not taken, and the slot stayed empty.
/// Owner: app
#[test]
fn a_cosigners_key_shown_after_a_description_not_loaded_stands_in_its_slot() {
    use super::home_scan::{description_not_loading, says_not_loaded};
    let mut run = key_1_held();
    run.touch(&Press::App(AppPress::Open(super::Page::Device(
        faraday_device::Page::Home,
    ))));
    run.rest();
    run.touch(&open_scan());
    run.fixtures
        .camera_sees_qr(description_not_loading().as_bytes());
    run.rest();
    assert!(says_not_loaded(&run.texts()), "{:?}", run.texts());
    assert!(run.fixtures.camera_running(), "the scan stays open");
    run.fixtures.camera_sees_qr(KEY.as_bytes());
    run.rest();
    assert!(!run.fixtures.camera_running(), "{:?}", run.texts());
    assert!(
        has(&run, &create_press(C::Scan(2))),
        "Make a new wallet asks for Key 3: {:?}",
        run.texts()
    );
    let shown = run.texts();
    let name = faraday_strings::fill(EN.create_slot_mark, &["2"]);
    let row = shown.iter().rposition(|t| *t == name);
    assert!(
        row.and_then(|i| shown.get(i + 1))
            .is_some_and(|t| t.contains("0f056943")),
        "the key stands in Key 2: {shown:?}"
    );
}
