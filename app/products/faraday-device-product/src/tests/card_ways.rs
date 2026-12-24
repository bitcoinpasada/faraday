//! The read card's ways over, run whole by drawn presses and the fixture's camera: a code read by
//! a scanner opened for another kind lands where the card's button says (`docs/SCANNING.md` §5.3).
//!
//! A test here can take over a second in a debug build: it starts the whole app, one of them for
//! each way over, and walks it press by press.

use faraday_strings::EN;
use faraday_vault_contents::Press as Contents;

use super::camera_holder::{decode_scanning, scan};
use super::decode_ways::{TALL, with_inbox};
use super::home_scan::seed_sheet;
use super::vault_file_offers::{home, offer, the_files_menu, with_the_vault_in};
use super::{KeysPress, Run, contents};
use crate::{AppPress, Page, Press};

/// Invariant: A setup code read by Decode's Scan with a vault in Files offers Unlock on that vault, and once its passphrase opens it a new entry's form stands there with the code's names in it; nothing is scanned twice.
/// Regression: The card offered to make a vault to a person who has one, and its press closed the sheet and lost the code.
/// Owner: app
#[test]
fn a_setup_code_read_at_decode_goes_into_the_vault_it_unlocks() {
    let mut run = with_the_vault_in();
    run.fixtures.camera(&["Camera"]);
    decode_scanning(&mut run);
    run.fixtures.camera_code(
        b"otpauth://totp/Example:ann%40example.com?secret=JBSWY3DPEHPK3PXP&issuer=Example",
    );
    run.settle();
    run.rest();
    assert!(!run.fixtures.camera_running(), "the card stands");
    run.touch(&scan(faraday_scan::Press::Go(0)));
    run.rest();
    let unlock = faraday_vaults::ANCHORS[1];
    assert_eq!(run.page(), (unlock.scope, unlock.n), "Unlock is open");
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
    assert!(
        !run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))),
        "the form is not under the Load sheet"
    );
    run.watch_text();
    assert!(
        run.texts().iter().any(|t| t.contains("ann@example.com")),
        "filled from the code: {:?}",
        run.texts()
    );
}

/// BOLT 11's own example, a donation of any amount.
const INVOICE: &str = "lnbc1pvjluezsp5zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zygspp5qqqsyqcyq5rqwzqfqqqsyqcyq5rqwzqfqqqsyqcyq5rqwzqfqypqdpl2pkx2ctnv5sxxmmwwd5kgetjypeh2ursdae8g6twvus8g6rfwvs8qun0dfjkxaq9qrsgq357wnc5r2ueh7ck6q93dj32dlqnls087fxdwk8qakdyafkq3yap9us6v52vjjsrvywa6rt52cm9r9zqt8r2t7mlcwspyetp5h2tztugp9lfyql";

/// The way over the card fills, pressed: its last.
pub(super) fn way_pressed(run: &mut Run) {
    let last = (0..3)
        .rev()
        .find(|i| run.draws_where(|p| *p == scan(faraday_scan::Press::Go(*i))))
        .expect("the card draws a way over");
    run.touch(&scan(faraday_scan::Press::Go(last)));
    run.rest();
}

/// Decode's Scan reads `code`, which stands on the card.
pub(super) fn carded_at_decode(run: &mut Run, code: &[u8]) {
    run.fixtures.camera(&["Camera"]);
    decode_scanning(run);
    run.fixtures.camera_code(code);
    run.settle();
    run.rest();
    assert!(!run.fixtures.camera_running(), "the card stands");
}

/// Invariant: Each way over the read card, pressed as it is drawn, ends the scan on the page that takes the code: a seed at Add a key with the seed sheet over it, a private key on the Sweep sheet, an aezeed at Lightning node key, an invoice at its decoder, a signed message at its check, an account key at Make a new wallet.
/// Regression: The way closed the sheet and nothing opened, or an empty page did, and the code was lost.
/// Owner: app
#[test]
fn each_way_drawn_ends_where_the_code_is_taken() {
    use faraday_seeds::Press as Seeds;
    type Up = fn(&Run) -> bool;
    let shows = |run: &mut Run, line: &str| {
        run.watch_text();
        run.texts().join(" ").contains(line)
    };
    let decode = faraday_device::Page::Signing(faraday_signing_area::Page::Decode);
    let seed_up: Up = |run| run.draws_where(seed_sheet(|p| matches!(p, Seeds::Cancel)));
    let sweep_up: Up = |run| run.draws_where(seed_sheet(|p| matches!(p, Seeds::SweepDone)));
    let nothing: Up = |_| true;
    let rows: [(&str, faraday_device::Page, Up, &str); 5] = [
        (
            faraday_app_test::test_seeds()[0].words,
            faraday_device::Page::Keys(faraday_keys_area::Page::Entry),
            seed_up,
            "",
        ),
        (
            "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn",
            decode,
            sweep_up,
            "",
        ),
        (
            super::convert_sources::AEZEED,
            faraday_device::Page::Tools(faraday_tools_area::Page::Lightning),
            nothing,
            "24 of 24",
        ),
        (
            INVOICE,
            faraday_device::Page::Tools(faraday_tools_area::Page::Invoice),
            nothing,
            "Please consider supporting this project",
        ),
        (
            "[73c5da0a/84h/0h/0h]xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V",
            faraday_device::Page::Wallets(faraday_wallets_area::Page::Create),
            nothing,
            "",
        ),
    ];
    for (code, page, up, line) in rows {
        let mut run = with_inbox(TALL, &[]);
        carded_at_decode(&mut run, code.as_bytes());
        way_pressed(&mut run);
        let anchor = faraday_device::anchor(page);
        assert_eq!(run.page(), (anchor.scope, anchor.n));
        assert!(up(&run), "its sheet is up on {}", anchor.scope);
        assert!(shows(&mut run, line), "{:?}", run.texts());
        assert!(
            !run.draws_where(|p| *p == scan(faraday_scan::Press::Cancel)),
            "the scan is done"
        );
    }
}

/// Invariant: A transaction id read by Decode's Scan is text: with a vault open Save as a note puts it there as a note.
/// Regression: Files held a scanned hash as a key's line, and the press did nothing and said nothing.
/// Owner: app
#[test]
fn a_transaction_id_read_goes_into_the_vault_as_a_note() {
    let mut run = with_the_vault_in();
    the_files_menu(&mut run);
    run.touch_where(offer(|o| matches!(o, faraday_files_area::Offer::Unlock(_))));
    run.rest();
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    home(&mut run);
    carded_at_decode(
        &mut run,
        b"f4184fc596403b9d638783cf57adfe4c75c605f6356fbc91338530e9831e9e16",
    );
    run.touch(&scan(faraday_scan::Press::Go(1)));
    run.rest();
    run.watch_text();
    let said = run.texts().join(" ");
    assert!(said.contains("in the vault as a note"), "{said}");
}

/// Invariant: A PSBT of the spend under way, read by Add a key's Scan, is offered to that spend and shown there, and one read with no spend under way is one to sign.
/// Regression: The card offered Sign for a cosigner's copy, which began the spend again without the signatures held.
/// Owner: app
#[test]
fn a_copy_of_the_spend_under_way_goes_to_its_signatures() {
    let psbt = faraday_testkit::registrable_with(super::ORDINARY).expect("a PSBT");
    let mut run = super::spend_codes::opened(TALL, "shared-unsigned.psbt", psbt.clone());
    let spend = run.page();
    run.fixtures.camera(&["Camera"]);
    super::open_keys_page(&mut run, faraday_kernel::Tool::AddKey);
    run.rest();
    let press = Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::AddKey(faraday_add_key::Press::Ways(faraday_ways_in::Press::Scan)),
    )));
    run.scroll_to(&press);
    run.touch(&press);
    run.rest();
    run.fixtures.camera_code(&psbt);
    run.settle();
    run.rest();
    run.watch_text();
    assert!(
        run.texts().iter().any(|t| t == EN.read_go_collect),
        "{:?}",
        run.texts()
    );
    way_pressed(&mut run);
    assert_eq!(run.page(), spend, "the same spend is shown");
}

/// Invariant: A GPG public key read by Decode's Scan opens Restore a GPG key from it.
/// Regression: The certificate was kept in Files at most, and the restore had to be found and begun by hand.
/// Owner: app
#[test]
fn a_gpg_public_key_read_opens_its_restore() {
    let cert = include_bytes!("../../../../../tools/vectors/paperkey/gpg-unprotected.asc");
    let mut run = with_inbox(TALL, &[]);
    carded_at_decode(&mut run, cert);
    run.watch_text();
    assert!(
        run.texts().iter().any(|t| t == EN.gpg_restore_files_action),
        "{:?}",
        run.texts()
    );
    way_pressed(&mut run);
    run.watch_text();
    let page = run.page();
    let decode = faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::Decode,
    ));
    assert_ne!(page, (decode.scope, decode.n));
    let texts = run.texts();
    // Its first card, on the very key the code held.
    for shown in [EN.gpg_restore_title, "unprotected@example.com"] {
        assert!(
            texts.iter().any(|t| t.contains(shown)),
            "{shown}: {texts:?}"
        );
    }
}

/// Invariant: What a person typed on a page outlives a card's way over to it: with words typed in Add a key, or an invoice typed and not decoded, the way says why it is not taken, and the card and the page it was read from stand.
/// Regression: The way opened the page with the code in place of what had been typed there, or with neither.
/// Owner: app
#[test]
fn a_way_to_a_page_typed_in_leaves_the_card() {
    use faraday_kernel::Tool;
    let rows = [
        (
            Tool::AddKey,
            "aband",
            faraday_app_test::test_seeds()[0].words,
            EN.read_key_typed,
        ),
        (Tool::Invoice, "lnbc1", INVOICE, EN.read_invoice_typed),
    ];
    for (tool, typed, code, why) in rows {
        let mut run = with_inbox(TALL, &[]);
        super::open_keys_page(&mut run, tool);
        run.rest();
        run.typed(typed);
        run.rest();
        run.watch_text();
        assert!(
            run.texts().iter().any(|t| t.contains(typed)),
            "{typed} is typed: {:?}",
            run.texts()
        );
        // The keyboard put away, and by the navigation: Back would be the person's own end of the
        // page's flow (A13).
        run.touch(&Press::App(AppPress::KeyboardHide));
        run.rest();
        run.touch(&Press::App(AppPress::Open(Page::Device(
            faraday_device::Page::Home,
        ))));
        run.rest();
        carded_at_decode(&mut run, code.as_bytes());
        let page = run.page();
        way_pressed(&mut run);
        run.watch_text();
        assert!(
            run.texts().join(" ").contains(why),
            "{why}: {:?}",
            run.texts()
        );
        assert_eq!(run.page(), page);
        assert!(run.draws_where(|p| *p == scan(faraday_scan::Press::Cancel)));
    }
}
