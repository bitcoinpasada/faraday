//! A key's details in the session pane, as a person uses them: each offer opens its page with the
//! key the details are of picked, not the first key held.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press; one that opens a vault works out its key too.

use faraday_present::SessionPress as S;

use super::electrum_words::{SEGWIT, add, on_the_electrum_form};
use super::{ORDINARY, ORDINARY_TOO, Run, has, key_typed_on, session_press, with_typed_at};
use crate::{AppPress, Page, Press};

const WIDE: (u16, u16, u16) = (1280, 800, 96);

/// Two keys held on a wide window, its text watched.
fn two_keys() -> Run {
    let mut run = key_typed_on(with_typed_at(WIDE, ORDINARY), ORDINARY_TOO);
    run.watch_text();
    run
}

/// The fingerprint of the key whose details are open: the one its Make a wallet names.
fn open_key(run: &Run) -> Option<[u8; 4]> {
    run.runtime
        .hits()
        .iter()
        .find_map(|h| match session_press(&h.press) {
            Some(S::MakeWallet(fp)) => Some(*fp),
            _ => None,
        })
}

/// Home's pane's Key rows, each once, in the order drawn.
fn key_rows(run: &Run) -> Vec<Press> {
    let mut rows: Vec<Press> = Vec::new();
    for h in run.runtime.hits() {
        if matches!(session_press(&h.press), Some(S::Key(_))) && !rows.contains(&h.press) {
            rows.push(h.press.clone());
        }
    }
    rows
}

/// The details of key `n` (from 0) open on Home's pane: its row pressed, and pressed once more
/// where that closed details already open. Its fingerprint.
fn open(run: &mut Run, n: usize) -> [u8; 4] {
    let home = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Home)));
    if has(run, &home) {
        run.touch(&home);
        run.rest();
    }
    let row = key_rows(run).swap_remove(n);
    run.touch(&row);
    run.rest();
    if open_key(run).is_none() {
        run.touch(&row);
        run.rest();
    }
    open_key(run).expect("the key's details are open")
}

/// Presses the offer of the open details that `is`.
fn offer(run: &mut Run, is: impl Fn(&S) -> bool) {
    run.touch_where(|p| session_press(p).is_some_and(&is));
    run.rest();
}

/// What the page reads once offer `is` of key `n`'s details is pressed, on a session of two keys:
/// the page reached, and its texts.
fn after(n: usize, is: fn(&S) -> bool) -> ((&'static str, u32), Vec<String>) {
    let mut run = two_keys();
    open(&mut run, n);
    offer(&mut run, is);
    (run.page(), run.texts())
}

/// Whether offer `is` opens the page `page` on the key whose details are open: pressed from each
/// of the two keys' details it reaches `page`, and reads differently, as a page works on the key
/// picked and on none other.
fn opens_on_the_key(is: fn(&S) -> bool, page: (&'static str, u32)) -> bool {
    let (first, one) = after(0, is);
    let (second, other) = after(1, is);
    first == page && second == page && one != other
}

/// The page the Home place `page` leads to, as the anchor says.
fn at(page: faraday_device::Page) -> (&'static str, u32) {
    let a = faraday_device::anchor(page);
    (a.scope, a.n)
}

/// Explore's address as it reads out for the key it is on.
fn address(run: &mut Run) -> Vec<String> {
    let code = Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Addresses(faraday_addresses::Press::Explore(
            faraday_addresses::ExplorePress::Code(faraday_kernel::CodeOf::Address),
        )),
    )));
    run.scroll_to(&code);
    run.rest();
    run.texts()
        .into_iter()
        .filter(|t| t.starts_with("bc1"))
        .collect()
}

/// Invariant: Each tool a key's details offer opens its page on the key whose details were open, the second key held and not the first: Explore reads out that key's address, Child seeds, Krux code, Silent payments and the node key name it.
/// Regression: A key's details offered three of main's fifteen tools, and the tools it did offer opened with the first key picked, whichever key's details they were.
/// Owner: app
#[test]
fn the_tools_in_a_keys_details_open_on_that_key() {
    use faraday_kernel::Tool;
    let mut run = two_keys();
    let first = open(&mut run, 0);
    offer(&mut run, |s| matches!(s, S::Use(Tool::Explore, _)));
    assert_eq!(
        run.page(),
        at(faraday_device::Page::Wallets(
            faraday_wallets_area::Page::Explore
        ))
    );
    let one = address(&mut run);
    let second = open(&mut run, 1);
    assert_ne!(first, second);
    offer(&mut run, |s| matches!(s, S::Use(Tool::Explore, _)));
    let other = address(&mut run);
    assert!(
        !one.is_empty() && !other.is_empty() && one != other,
        "Explore is on the second key"
    );

    let krux = at(faraday_device::Page::Keys(faraday_keys_area::Page::KefTool));
    assert!(opens_on_the_key(
        |s| matches!(s, S::Use(Tool::KruxCode, _)),
        krux
    ));
    let silent = at(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::Silent,
    ));
    assert!(opens_on_the_key(
        |s| matches!(s, S::Use(Tool::Silent, _)),
        silent
    ));
    let node = at(faraday_device::Page::Tools(
        faraday_tools_area::Page::Lightning,
    ));
    assert!(opens_on_the_key(
        |s| matches!(s, S::Use(Tool::LightningNode, _)),
        node
    ));
}

/// Invariant: A key's Make a wallet, Start a multisig with it and Restore with it each open their flow with that key (the second held) in the first slot; a multisig starts as 2 of 2.
/// Regression: The details offered Make a wallet only, and it began on the first key held or on none.
/// Owner: app
#[test]
fn a_keys_wallet_offers_begin_on_that_key() {
    let create = at(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::Create,
    ));
    let restore = at(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::Restore,
    ));
    assert!(opens_on_the_key(|s| matches!(s, S::MakeWallet(_)), create));
    assert!(opens_on_the_key(
        |s| matches!(s, S::MultisigWith(_)),
        create
    ));
    assert!(opens_on_the_key(
        |s| matches!(s, S::RestoreWith(_)),
        restore
    ));
}

/// Invariant: Sign a message is offered in a key's details only once a wallet of the key alone is loaded, and opens that page.
/// Regression: The details offered no way from a key to Sign a message.
/// Owner: app
#[test]
fn sign_a_message_is_offered_once_the_key_has_a_wallet_and_opens_its_page() {
    let mut run = on_the_electrum_form(Run::start_at(WIDE.0, WIDE.1, WIDE.2));
    add(&mut run, SEGWIT, "");
    run.watch_text();
    let sign = |s: &S| matches!(s, S::Use(faraday_kernel::Tool::SignMessage, _));
    open(&mut run, 0);
    assert!(!run.draws_where(|p| session_press(p).is_some_and(sign)));
    offer(&mut run, |s| matches!(s, S::ElectrumWallet(_)));
    open(&mut run, 0);
    offer(&mut run, sign);
    assert_eq!(
        run.page(),
        at(faraday_device::Page::Signing(
            faraday_signing_area::Page::Message
        ))
    );
}

/// Whether the details drawn offer the press that `is`.
fn offers(run: &Run, is: impl Fn(&S) -> bool) -> bool {
    run.draws_where(|p| session_press(p).is_some_and(&is))
}

/// A SeedQR of [`ORDINARY`], worked out from the BIP-39 list outside Faraday, and one of its words
/// changed (the last, "crucial", made the next on the list).
const ORDINARY_QR: &str = "101209810791018202801228107708041164059800370419";
const ORDINARY_QR_LAST_WORD_OFF: &str = "101209810791018202801228107708041164059800370420";

/// The Add to vault offer of the open details is the one `SaveKey` names.
fn is_save(s: &S) -> bool {
    matches!(s, S::SaveKey(_))
}

/// Invariant: A key's details offer Add to vault only while one vault is open and can take the key; pressing it saves the key there, so the offer goes and Vaults' pane reads the key In a vault.
/// Regression: A key's details had no way to save the key into the open vault, which main's details offer.
/// Owner: app
#[test]
fn a_keys_details_offer_add_to_vault_while_one_vault_is_open() {
    use super::vaults_marks::{to_vaults, unlocked, vaults_at};
    let mut loose = key_typed_on(Run::start_at(WIDE.0, WIDE.1, WIDE.2), ORDINARY);
    loose.watch_text();
    open(&mut loose, 0);
    assert!(
        !offers(&loose, is_save),
        "no vault is open: nothing to add the key to"
    );

    let mut run = key_typed_on(unlocked(vaults_at(WIDE)), ORDINARY);
    run.watch_text();
    open(&mut run, 0);
    assert!(offers(&run, is_save), "{:?}", run.texts());
    offer(&mut run, is_save);
    open(&mut run, 0);
    assert!(!offers(&run, is_save), "the key is in the vault now");
    to_vaults(&mut run);
    let said = faraday_strings::EN.session_mark_in_a_vault;
    assert!(run.texts().iter().any(|t| t == said), "{:?}", run.texts());
}

/// Invariant: A key with words offers Scan my copy: a SeedQR of its words held before the camera says the copy matches, and one with a word wrong says which word differs; a key of an xprv alone, with no words, offers none.
/// Regression: A key's details had no Scan my copy, which Back up answered only inside its own flow.
/// Owner: app
#[test]
fn scan_my_copy_in_a_keys_details_compares_the_copy_with_the_keys_words() {
    let scan = |s: &S| matches!(s, S::ScanCopy(_));
    let strings = &faraday_strings::EN;
    for (code, says) in [
        (ORDINARY_QR, strings.backup_your_copy_scans.to_string()),
        (
            ORDINARY_QR_LAST_WORD_OFF,
            faraday_strings::fill(strings.backup_your_copy_scans_but, &["12"]),
        ),
    ] {
        let mut run = key_typed_on(
            Run::start_cameras(WIDE.0, WIDE.1, WIDE.2, &["Camera"]),
            ORDINARY,
        );
        run.watch_text();
        open(&mut run, 0);
        // The line that said the key was added gives way before the copy's is told.
        for _ in 0..10 {
            run.fixtures.advance(1000);
            run.rest();
        }
        offer(&mut run, scan);
        assert!(run.fixtures.camera_running(), "the camera comes on");
        run.fixtures.camera_sees_qr(code.as_bytes());
        run.rest();
        assert!(!run.fixtures.camera_running(), "the read ends the scan");
        assert!(run.texts().contains(&says), "{says:?} in {:?}", run.texts());
    }
    let mut run = Run::start_cameras(WIDE.0, WIDE.1, WIDE.2, &["Camera"]);
    super::vaults_marks::xprv_typed_on(&mut run);
    run.watch_text();
    open(&mut run, 0);
    assert!(
        !offers(&run, scan),
        "a key with no words has no copy to scan"
    );
}

/// Invariant: A key that a wallet writes an account key of offers Show xpub QR and Xpub file: the first puts the code on the sheet and Done leaves the details as they were, with no Public files sheet behind it; the second puts the file in the Outbox; a key no wallet has offers neither.
/// Regression: A key's details had no way to its account key as a code or a file, and Public files listed none for a wallet of one key.
/// Owner: app
#[test]
fn a_keys_details_offer_its_account_key_as_a_code_and_a_file() {
    let qr = |s: &S| matches!(s, S::ShowXpub(_));
    let file = |s: &S| matches!(s, S::XpubFile(_));
    let mut run = on_the_electrum_form(Run::start_at(WIDE.0, WIDE.1, WIDE.2));
    add(&mut run, SEGWIT, "");
    run.watch_text();
    open(&mut run, 0);
    assert!(!offers(&run, qr) && !offers(&run, file), "no wallet yet");
    offer(&mut run, |s| matches!(s, S::ElectrumWallet(_)));
    open(&mut run, 0);
    assert!(offers(&run, qr) && offers(&run, file));
    offer(&mut run, qr);
    let sheet = |p: &Press| matches!(p, Press::App(AppPress::Device(faraday_device::Press::Scan(s))) if *s == faraday_scan::Press::QrDone);
    assert!(run.draws_where(sheet), "the code is on the sheet");
    run.touch_where(sheet);
    run.rest();
    assert!(!run.draws_where(sheet), "Done puts the sheet away");
    assert!(
        !run.draws_where(|p| matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::PublicFiles(_)
            )))
        )),
        "no Public files sheet stands behind the code"
    );
    assert!(offers(&run, file), "the details stand as they were");
    offer(&mut run, file);
    assert!(
        run.texts().iter().any(|t| t.contains("xpub-")),
        "{:?}",
        run.texts()
    );
}

/// Invariant: Scan my copy pressed on a key's details with a stick in waits under the Pull sheet with the camera off, and the camera comes on once the stick is out.
/// Regression: Every camera scan of main waits for the stick (main 9eabb721a); a key's details' Scan my copy would have opened the camera over a stick.
/// Owner: app
#[test]
fn scan_my_copy_in_a_keys_details_waits_for_the_stick() {
    use super::Kit;
    use super::backup_kef_paper::{plug, pull_sheet};
    let kit = Kit::with_an_empty_stick();
    let mut run = Run::start_kit(&kit.0, WIDE.0, WIDE.1, WIDE.2);
    plug(&mut run, false);
    run.fixtures.camera(&["Camera"]);
    run.settle();
    let mut run = key_typed_on(run, ORDINARY);
    run.watch_text();
    open(&mut run, 0);
    plug(&mut run, true);
    open(&mut run, 0);
    offer(&mut run, |s| matches!(s, S::ScanCopy(_)));
    assert!(pull_sheet(&run), "{:?}", run.texts());
    assert!(!run.fixtures.camera_running(), "no camera over a stick");
    plug(&mut run, false);
    assert!(
        run.fixtures.camera_running(),
        "the stick is out: the scan begins"
    );
}
