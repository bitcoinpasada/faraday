//! Silent payments' ways in, pressed as drawn: the scan key and the `sp()` descriptor out through
//! the Secret out sheet, the DNS record's two fields, and a silent wallet's entry on the Wallets
//! tab.

use faraday_present::{FlowPress, Pressed as _};
use faraday_strings::EN;

use super::{
    Run, go_to, has, new_key_locked_in, open_keys_page, vaults_list_page, with_the_key_loaded,
    with_typed_at,
};
use crate::{AppPress, Press};

/// A press of the Silent payments page.
fn silent(p: FlowPress<faraday_silent::Step, faraday_silent::Press>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Silent(p),
    )))
}

pub(super) fn own(p: faraday_silent::Press) -> Press {
    silent(FlowPress::Own(p))
}

/// The page opened from Tools with a key chosen: on its Address card.
pub(super) fn at_the_address() -> Run {
    at_the_address_in(with_the_key_loaded())
}

/// The same on `run`, which has the key.
pub(super) fn at_the_address_in(mut run: Run) -> Run {
    run.watch_text();
    open_keys_page(&mut run, faraday_kernel::Tool::Silent);
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Silent(FlowPress::Own(faraday_silent::Press::Key(_)))
            )))
        )
    });
    run.rest();
    run
}

/// The page on its scan key card.
fn at_the_scan_key() -> Run {
    let mut run = at_the_address();
    // The container's Continue, found by what the runtime calls it.
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
    run
}

fn name_field() -> Press {
    own(faraday_silent::Press::Name(
        faraday_text_field::Press::Field,
    ))
}

fn domain_field() -> Press {
    own(faraday_silent::Press::Domain(
        faraday_text_field::Press::Field,
    ))
}

/// Invariant: The scan key goes out only through the Secret out sheet, which names what it is and what whoever holds it can do.
/// Regression: Silent payments had no way to send its scan key to the Secret out sheet, so it could be saved to a vault but never written out.
/// Owner: app
#[test]
fn the_scan_key_out_opens_the_secret_sheet() {
    let mut run = at_the_scan_key();
    assert!(
        !run.texts().iter().any(|t| t == EN.silent_a_silent_payments),
        "the sheet is not up before the press"
    );
    run.touch_where(|p| *p == own(faraday_silent::Press::ScanOut));
    run.rest();
    assert!(
        run.texts().iter().any(|t| t == EN.silent_a_silent_payments),
        "the Secret out sheet names what the scan key is: {:?}",
        run.texts()
    );
}

/// Invariant: The sp() descriptor, which carries the scan key, goes out through the Secret out sheet.
/// Regression: A silent wallet's sp() descriptor was written nowhere on next.
/// Owner: app
#[test]
fn the_descriptor_out_opens_the_secret_sheet() {
    let mut run = at_the_scan_key();
    run.touch_where(|p| *p == own(faraday_silent::Press::DescriptorOut));
    run.rest();
    assert!(
        run.texts()
            .iter()
            .any(|t| t == EN.silent_a_silent_payments_descriptor),
        "the sheet is titled by the descriptor: {:?}",
        run.texts()
    );
}

/// Invariant: A key waiting for its backup gives no sp() descriptor: its press opens no Secret out sheet and the page says why, as Scan key out beside it does (a backed-up key's press opens the sheet: `the_descriptor_out_opens_the_secret_sheet`).
/// Regression: The descriptor, which makes the key's address, went out through the Secret out sheet before the key's backup, while the scan key and the record file were held back.
/// Owner: app
#[test]
fn a_key_waiting_for_its_backup_gives_no_descriptor() {
    // The typed key is backed up; the one New key makes waits for its backup.
    let mut run = with_the_key_loaded();
    new_key_locked_in(&mut run);
    run.watch_text();
    open_keys_page(&mut run, faraday_kernel::Tool::Silent);
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Silent(FlowPress::Own(faraday_silent::Press::Key(fp)))
            ))) if fp.to_hex() != *b"bf459b98"
        )
    });
    run.rest();
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
    assert!(
        !run.texts().iter().any(|t| t == EN.silent_no_address),
        "no refusal before the press: {:?}",
        run.texts()
    );
    run.touch_where(|p| *p == own(faraday_silent::Press::DescriptorOut));
    run.rest();
    assert!(
        !run.texts()
            .iter()
            .any(|t| t == EN.silent_a_silent_payments_descriptor),
        "no Secret out sheet opens for a key waiting for its backup: {:?}",
        run.texts()
    );
    assert!(
        run.texts().iter().any(|t| t == EN.silent_no_address),
        "the page says why the descriptor is refused: {:?}",
        run.texts()
    );
}

/// Invariant: A name and a domain typed into the DNS record's boxes make its record under the address, and a part that is not a DNS name is told under its box.
/// Regression: Typing could not reach Silent payments' page, so the DNS record had no fields.
/// Owner: app
#[test]
fn the_dns_record_is_made_of_what_is_typed_in_its_two_boxes() {
    dns_record_typed(with_typed_at((1280, 900, 160), super::ORDINARY));
}

/// Invariant: The DNS record's boxes take typing on the small panel too: the Domain box is scrolled to, pressed and typed in.
/// Regression: The Domain box sat under the navigation bar on the small panel and its press did not give it the typing.
/// Owner: app
#[test]
fn the_dns_record_is_made_on_the_small_panel_too() {
    dns_record_typed(with_the_key_loaded());
}

fn dns_record_typed(run: Run) {
    let mut run = at_the_address_in(run);
    type_the_dns_record(&mut run);
    let human = "\u{20bf}alice@example.com";
    assert!(
        run.texts().iter().any(|t| t == human),
        "the record's name reads as typed: {:?}",
        run.texts()
    );
    assert!(!run.texts().iter().any(|t| t == EN.silent_dns_invalid));
    // A name that is not a DNS label is told, and makes no record.
    run.touch_where(|p| *p == name_field());
    run.typed("-");
    assert!(
        run.texts().iter().any(|t| t == EN.silent_dns_invalid),
        "the bad name is told: {:?}",
        run.texts()
    );
    assert!(!run.texts().iter().any(|t| t == human));
}

/// Types "alice" in the DNS record's Name box and "example.com" in its Domain box, as a person
/// does, scrolling the Domain box in on a small page.
pub(super) fn type_the_dns_record(run: &mut Run) {
    run.touch_where(|p| *p == name_field());
    run.typed("alice");
    // The box is drawn at the foot of a small page: one more turn brings all of it in.
    run.scroll_to(&domain_field());
    run.input(faraday_port::event::Input::Wheel {
        at: faraday_port::values::Point { x: 240, y: 300 },
        dx: 0,
        dy: 60,
    });
    run.rest();
    run.touch_where(|p| *p == domain_field());
    run.typed("example.com");
}

/// Invariant: A silent payments wallet of the session shows its own entry on the Wallets tab, which opens Silent payments on that wallet.
/// Regression: Nothing on the Wallets tab opened a silent wallet's page, so its address and labels were reachable only from Tools by choosing its key again.
/// Owner: app
#[test]
fn a_silent_wallets_entry_opens_its_page() {
    let mut run = at_the_address();
    run.touch_where(|p| *p == own(faraday_silent::Press::AddWallet));
    run.rest();
    // The wallet is held: leave the page, and open the card on the Wallets tab.
    run.touch_where(|p| *p == silent(FlowPress::Back));
    run.rest();
    go_to(
        &mut run,
        faraday_device::Page::Wallets(faraday_wallets_area::Page::WalletsStart),
        faraday_home::Place::Wallets,
    );
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Wallets(faraday_wallets::Press::Open(_))
            )))
        )
    });
    run.rest();
    assert!(
        run.texts().iter().any(|t| t == EN.silent_silent_payments),
        "the wallet's card has its Silent payments entry: {:?}",
        run.texts()
    );
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Wallets(faraday_wallets::Press::Silent(_))
            )))
        )
    });
    run.rest();
    assert!(
        has(&run, &silent(FlowPress::Back)),
        "Silent payments is open on the wallet: {:?}",
        run.texts()
    );
    assert!(
        run.draws_where(|p| *p == own(faraday_silent::Press::LabelUp)),
        "the wallet's page is on its Address card"
    );
}

/// Invariant: With no vault open the scan key card draws the way to one in Save's place and no Save into, both ways out stay, and a press on the way opens the vaults page.
/// Regression: The card's scan-key button toasted "No vault is open" on a press and nothing led to a vault.
/// Owner: app
#[test]
fn with_no_vault_open_the_scan_key_card_leads_to_the_vaults() {
    let mut run = at_the_scan_key();
    let way = own(faraday_silent::Press::Vault);
    assert!(
        run.draws_where(|p| *p == way),
        "the way to a vault is drawn"
    );
    assert!(
        !run.draws_where(|p| *p == own(faraday_silent::Press::ScanVault)),
        "no Save into with no vault open"
    );
    for out in [
        faraday_silent::Press::ScanOut,
        faraday_silent::Press::DescriptorOut,
    ] {
        assert!(
            run.draws_where(|p| *p == own(out.clone())),
            "a way out stays"
        );
    }
    run.touch_where(|p| *p == way);
    run.rest();
    assert_eq!(run.page(), vaults_list_page());
}
