//! Spend from a backup walked by drawn presses and the fixture's camera (F351): a backup's seed
//! and its wallet read, the money checked, a transaction brought in, reviewed and signed on
//! Spend's page, and the tab come back to once it is finished.
//!
//! Each test starts the whole app and works its wallet out, so most take over a second.

use std::path::Path;

use faraday_files_area::{FilesPress, Offer};
use faraday_fixture_adapters::Fixtures;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Input, Key};
use faraday_port::storage::Carry;
use faraday_present::FlowPress as F;
use faraday_psbt::bitcoin::secp256k1::Secp256k1;
use faraday_psbt::bitcoin::sighash::SighashCache;
use faraday_spend_backup::{Form, Press as B, Step};
use faraday_strings::EN;
use faraday_text::Text;

use super::home_scan::{pane_keys, seed_sheet};
use super::inbox_loader::{imported_at, kit, pulled};
use super::restore_load_wallet::on_files_with;
use super::{
    AppPress, ORDINARY, Press, Run, SpendPress, at_place, files_press, go_to, spend_press,
    with_a_wallet_and_its_psbt_in_the_inbox_seen_by,
};

/// [`ORDINARY`]'s master fingerprint, its first native SegWit account as a descriptor and that
/// account's first receive address, worked out outside Faraday (BIP-39, BIP-32 and BIP-173 in
/// Python's standard library, with its own secp256k1).
pub(super) const DESCRIPTOR: &str = "wpkh([bf459b98/84h/0h/0h]xpub6CZCBwAz93TuUWXu5bhhDeSYf4xEg7oAmAbNnKmAvX1AgSSmTuQSYMoZ3mUEQ3XFcRsXE1wHDYAdLngWBenoRTP3Zk4LLswexiQAnfMvbDv/<0;1>/*)";
pub(super) const ADDRESS: &str = "bc1qwuf9k5d5h6nvrz0dyzdf2ppdzt7plkzwyuslyl";

/// The master fingerprints of [`ORDINARY`] and [`super::ORDINARY_TOO`], worked out the same way.
const FINGERPRINT: [u8; 4] = [0xbf, 0x45, 0x9b, 0x98];
const FINGERPRINT_TOO: [u8; 4] = [0x33, 0x14, 0x80, 0xdb];

/// A whole secret as one codex32 string, its 128 bits chosen for the test, and the first native
/// SegWit address of the key it makes, worked out the same way (the string by BIP-93's reference
/// checksum).
const CODEX32: &str = "ms10spndszxkaj66azmw3qcdwdard2qszzgwsj2xjaq6d9yx";
const CODEX32_ADDRESS: &str = "bc1qw9sntzk4q08czr9usl0m9z5gdn3r3hknf0dfy6";

/// [`ORDINARY`] as a SeedQR.
const SEEDQR: &str = "101209810791018202801228107708041164059800370419";

/// [`super::ORDINARY_TOO`] as a SeedQR.
const SEEDQR_TOO: &str = "183500011057184206322043187818840550066810070599";

/// Three cosigners' account keys at BIP-48's native SegWit path, and the first receive address
/// of the wallet that any three of these and the keys of [`ORDINARY`] and [`super::ORDINARY_TOO`]
/// spend from (a majority of five, as the form has it until the person says otherwise), worked out
/// outside Faraday as [`DESCRIPTOR`] is.
pub(super) const COSIGNERS: [&str; 3] = [
    "[e3648d1b/48h/0h/0h/2h]xpub6ELk91LhbGpKrE3YA6CdXSHnxrLXFyTLhAvWFQUF9sTXPbRE2XhgsGW5xSZxR1mwBXZhTBHaxi5ufDAhxtfKqcto7oCj2K3q83jLEQziAAv",
    "[9fa70af4/48h/0h/0h/2h]xpub6DhMyRL4FfAbc74m62q4bPyj1ub2J9NoJQjvJwE8sRinMoFRhvmG3D4vsVPZQi2s6hmgZnMU1Q97iwsHyPfdWJzW7ApCSwRmKMKokNMHYx3",
    "[03554ffd/48h/0h/0h/2h]xpub6EKBexVe8cjaP5bQgfAoYVQ23YdN63XEyD7k8CFaAEHCZdAXLpG7QGprNv9uDRn1eioVQwk5VdzCwRfM1gURKZJShAYPMSEt6ksSgNYU5xx",
];
const SHAPED: &str = "bc1q4sg9hvelndxmhzkhphv49uhtjxete46md3v9tw0gswtnggg7xenq0eqk3w";

/// A press of the tab that `is`.
pub(super) fn tab(is: impl Fn(&F<Step, B>) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::SpendBackup(s)
            ))) if is(s)
        )
    }
}

pub(super) fn own(which: B) -> impl Fn(&Press) -> bool {
    tab(move |s| matches!(s, F::Own(p) if *p == which))
}

fn forward() -> impl Fn(&Press) -> bool {
    tab(|s| matches!(s, F::Forward(_)))
}

/// The page the tab is drawn on.
pub(super) fn tab_page() -> (&'static str, u32) {
    let a = faraday_device::anchor(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::SpendBackup,
    ));
    (a.scope, a.n)
}

/// Everything the page says, as one line.
pub(super) fn said(run: &mut Run) -> String {
    run.page_lines().join(" ")
}

/// This tool opened by its tile of Tools.
fn tool(run: &mut Run, which: faraday_kernel::Tool) {
    let _ = at_place(run, Some(faraday_home::Place::Tools));
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(which),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.rest();
}

/// The tab opened from Tools, the map's Start pressed: What do you have?.
pub(super) fn from_tools(run: &mut Run) {
    run.watch_text();
    tool(run, faraday_kernel::Tool::SpendBackup);
    assert_eq!(run.page(), tab_page());
    run.bring_where(forward());
    run.rest();
}

/// The seed read by the tab's scanner and loaded with no passphrase.
pub(super) fn seed_scanned(run: &mut Run) {
    seed_read(run, SEEDQR);
}

/// The seed of this SeedQR read by the tab's scanner, opened where it is not on already, and
/// loaded with no passphrase.
fn seed_read(run: &mut Run, code: &str) {
    if !run.fixtures.camera_running() {
        run.bring_where(own(B::Scan));
        run.rest();
    }
    assert!(run.fixtures.camera_running(), "the intake scanner is on");
    run.fixtures.camera_sees_qr(code.as_bytes());
    run.rest();
    run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::Plain));
    run.rest();
}

/// Check the money answered, the payment written and the PSBT read by the tab's scanner: Spend's
/// page is up.
pub(super) fn psbt_scanned(run: &mut Run, psbt: &[u8]) {
    run.bring_where(forward());
    run.rest();
    run.bring_where(forward());
    run.rest();
    run.bring_where(own(B::ScanPsbt));
    run.rest();
    run.fixtures.camera_sees_qr(psbt);
    run.rest();
    assert_eq!(run.page().0, "device.Signing", "{:?}", run.texts());
}

/// Spend's steps gone through by their drawn Continues and Sign here pressed.
fn signed(run: &mut Run) {
    let sign = spend_press(|s: &SpendPress| matches!(s, F::Own(faraday_spend::Press::SignHere)));
    let next = spend_press(|s: &SpendPress| matches!(s, F::Forward(_)));
    for _ in 0..30 {
        if run.draws_where(&sign) {
            break;
        }
        run.bring_where(&next);
        run.rest();
    }
    run.bring_where(&sign);
    run.rest();
}

/// The tab opened again from Tools once the spend is finished: it stands on Put everything away.
fn back_to_the_tab(run: &mut Run) {
    super::open_keys_page(run, faraday_kernel::Tool::SpendBackup);
    assert_eq!(run.page(), tab_page(), "{:?}", run.texts());
    run.scroll_where(own(B::PowerOff));
    assert!(run.draws_where(own(B::PowerOff)), "{:?}", run.texts());
}

/// The signed PSBT the lock keeps of the Outbox holds a signature of the seed's key over the
/// transaction `sent` brought in.
fn signature_verifies(run: &mut Run, sent: &[u8]) {
    let menu = [AppPress::PowerMenu, AppPress::More].map(Press::App);
    let drawn = menu
        .iter()
        .find(|m| super::has(run, m))
        .expect("a way to Lock");
    run.touch(drawn);
    run.rest();
    run.touch(&Press::App(AppPress::Lock));
    run.rest();
    let sealing = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Power(
                faraday_power::Press::Lock | faraday_power::Press::LockWithoutSealing
            )))
        )
    };
    if run.draws_where(sealing) {
        run.touch_where(sealing);
    }
    let kept = run.fixtures.kept().expect("the lock kept the Outbox");
    let signed = kept
        .outbox
        .iter()
        .filter_map(|(_, bytes)| faraday_testkit::read_psbt(bytes.expose()))
        .find(|p| !p.inputs[0].partial_sigs.is_empty())
        .expect("the Outbox holds a signed PSBT");
    let sent = faraday_testkit::read_psbt(sent).expect("a PSBT");
    assert_eq!(signed.unsigned_tx, sent.unsigned_tx);
    let secp = Secp256k1::verification_only();
    let mut cache = SighashCache::new(&sent.unsigned_tx);
    for (i, input) in signed.inputs.iter().enumerate() {
        let (message, _) = sent
            .sighash_ecdsa(i, &mut cache)
            .expect("the input's sighash");
        let (key, signature) = input.partial_sigs.iter().next().expect("a signature");
        secp.verify_ecdsa(&message, &signature.signature, &key.inner)
            .expect("the signature is the key's, over this transaction");
    }
}

/// Invariant: From Tools, a backup's seed and its wallet's description read by the camera open Check the money on the wallet's own first address; the PSBT read next opens Spend, and once it is signed there its Done comes to the tab on Put everything away. The signature verifies against the key and the transaction brought in.
/// Regression: The tab's presses reached nothing, so a backup could be read and never spent from.
/// Owner: app
#[test]
fn a_backup_read_by_the_camera_signs_a_transaction() {
    let psbt = faraday_testkit::unsigned_for_address(ORDINARY, ADDRESS)
        .expect("the spend is made")
        .expect("the account of the key makes the address");
    let mut run = Run::start_cameras(1280, 800, 96, &["Camera"]);
    from_tools(&mut run);
    seed_scanned(&mut run);
    assert!(
        run.fixtures.camera_running(),
        "the camera comes back for the wallet"
    );
    run.fixtures.camera_sees_qr(DESCRIPTOR.as_bytes());
    run.rest();
    assert!(!run.fixtures.camera_running());
    assert!(
        said(&mut run).replace(' ', "").contains(ADDRESS),
        "Check the money draws the wallet's first address: {:?}",
        run.texts()
    );
    psbt_scanned(&mut run, &psbt);
    signed(&mut run);
    back_to_the_tab(&mut run);
    signature_verifies(&mut run, &psbt);
}

/// Invariant: With a spend begun from a backup under way, another transaction's PSBT read on Bring the transaction here does not replace it: Spend stands on the spend begun, says the file is for another transaction, and signs the one begun.
/// Regression: The PSBT read opened as a new spend, and what was signed or collected for the one under way was gone.
/// Owner: app
#[test]
fn a_second_transaction_does_not_replace_the_spend_under_way() {
    let psbt = faraday_testkit::unsigned_for_address(ORDINARY, ADDRESS)
        .expect("the spend is made")
        .expect("the account of the key makes the address");
    let other = faraday_testkit::unsigned(&faraday_testkit::kits()[1]).expect("another spend");
    let mut run = Run::start_cameras(1280, 800, 96, &["Camera"]);
    from_tools(&mut run);
    seed_scanned(&mut run);
    run.fixtures.camera_sees_qr(DESCRIPTOR.as_bytes());
    run.rest();
    psbt_scanned(&mut run, &psbt);
    super::open_keys_page(&mut run, faraday_kernel::Tool::SpendBackup);
    run.bring_where(tab(|s| matches!(s, F::Open(Step::Bring))));
    run.rest();
    run.bring_where(own(B::ScanPsbt));
    run.rest();
    run.fixtures.camera_sees_qr(&other);
    run.rest();
    assert_eq!(run.page().0, "device.Signing", "{:?}", run.texts());
    let refused = EN.spend_backup_psbt_not_this_spend;
    let refused = refused.trim_start_matches("{}").trim();
    let texts = run.texts().join(" ");
    assert!(texts.contains(refused), "{texts}");
    signed(&mut run);
    signature_verifies(&mut run, &psbt);
}

/// Invariant: With the seed alone, That's everything opens Check the money on the first address of the wallet it makes.
/// Regression: A backup with no description had no way to its wallet.
/// Owner: app
#[test]
fn a_seed_alone_opens_its_wallet() {
    let mut run = Run::start_cameras(1280, 800, 96, &["Camera"]);
    from_tools(&mut run);
    seed_scanned(&mut run);
    run.input(Input::Key(Key::Escape));
    run.rest();
    assert!(!run.fixtures.camera_running());
    run.bring_where(own(B::Everything));
    run.rest();
    assert!(said(&mut run).replace(' ', "").contains(ADDRESS));
}

/// Invariant: With a spend brought from the tab begun, Start over asks first and names what is lost: Keep going leaves the spend open on Sign a transaction, and the yes empties What do you have? and leaves no spend there.
/// Regression: Start over forgot the backup beside a half-signed spend with no question asked.
/// Owner: app
#[test]
fn start_over_asks_before_a_begun_spend_goes() {
    let psbt = faraday_testkit::unsigned_for_address(ORDINARY, ADDRESS)
        .expect("the spend is made")
        .expect("the account of the key makes the address");
    let mut run = Run::start_cameras(1280, 800, 96, &["Camera"]);
    from_tools(&mut run);
    seed_scanned(&mut run);
    run.fixtures.camera_sees_qr(DESCRIPTOR.as_bytes());
    run.rest();
    psbt_scanned(&mut run, &psbt);
    let going = spend_press(|s: &SpendPress| matches!(s, F::Forward(_)));
    run.bring_where(&going);
    run.rest();

    for (yes, label) in [
        (B::StartOverNot, EN.flow_keep_going),
        (B::StartOverSure, EN.spend_backup_start_over),
    ] {
        tool(&mut run, faraday_kernel::Tool::SpendBackup);
        assert_eq!(run.page(), tab_page());
        run.bring_where(tab(|s| matches!(s, F::Open(Step::Holding))));
        run.rest();
        run.bring_where(own(B::StartOver));
        run.rest();
        let asked = said(&mut run);
        assert!(asked.contains(EN.flow_lost_spend), "{label}: {asked}");
        run.touch_where(own(yes.clone()));
        run.rest();
        let page = said(&mut run);
        assert!(!page.contains(EN.flow_lost_spend), "{page}");
        let kept = yes == B::StartOverNot;
        assert_eq!(
            page.contains(EN.spend_backup_nothing_in_yet),
            !kept,
            "{page}"
        );
        tool(&mut run, faraday_kernel::Tool::Sign);
        assert_eq!(run.page().0, "device.Signing");
        let sign =
            spend_press(|s: &SpendPress| matches!(s, F::Own(faraday_spend::Press::SignHere)));
        assert_eq!(run.draws_where(sign), kept, "{:?}", run.texts());
    }
}

/// Invariant: Spend from this wallet, on the card of a wallet whose key is loaded and whose transaction waits in Files, opens that transaction on Spend's page, the tab behind it; it is signed, the signature verifies, and the spend finished leads back to the tab.
/// Regression: The card's Spend opened a Spend page with nothing on it, or asked for the transaction already in Files.
/// Owner: app
#[test]
fn the_wallet_cards_spend_walks_the_tab_and_signs() {
    let (mut run, psbt) = with_a_wallet_and_its_psbt_in_the_inbox_seen_by(&[]);
    super::open_wallets(&mut run);
    let card = |is: fn(&faraday_wallets::Press) -> bool| {
        move |p: &Press| {
            matches!(
                p,
                Press::App(AppPress::Device(faraday_device::Press::Wallets(
                    faraday_wallets_area::Press::Wallets(c)
                ))) if is(c)
            )
        }
    };
    run.touch_where(card(|c| matches!(c, faraday_wallets::Press::Open(_))));
    run.rest();
    run.bring_where(card(|c| {
        matches!(
            c,
            faraday_wallets::Press::Act {
                act: faraday_wallets::Act::Spend,
                ..
            }
        )
    }));
    run.rest();
    assert_eq!(run.page().0, "device.Signing");
    signed(&mut run);
    back_to_the_tab(&mut run);
    signature_verifies(&mut run, &psbt);
}

/// Invariant: On the small panel the tab's first page scrolls to every way in, and Type the words opens Add a key, whose typed seed comes back to What do you have?.
/// Regression: The typed seed stayed on Add a key, and the person was left on the Keys page.
/// Owner: app
#[test]
fn words_typed_for_the_tab_come_back_to_it() {
    let mut run = Run::start();
    from_tools(&mut run);
    run.bring_where(own(B::TypeWords));
    run.rest();
    assert_ne!(run.page(), tab_page());
    for c in ORDINARY.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.input(Input::Key(Key::Enter));
    run.rest();
    assert_eq!(run.page(), tab_page(), "{:?}", said(&mut run));
    run.bring_where(own(B::Everything));
    run.rest();
    assert!(said(&mut run).contains(EN.spend_backup_yes_my_money));
}

/// Types this text into the field that is focused.
fn typed(run: &mut Run, text: &str) {
    for c in text.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
}

/// Invariant: On the small panel two seeds scanned with no description are shaped into their wallet by I can't find one: a cosigner's account key typed and taken with Enter, one scanned and one from a key file of Files make it a wallet of five keys, Change takes a key typed again by its button, and Make the wallet asks on the confirmation sheet, whose hold opens Check the money on that wallet's own first address.
/// Regression: I can't find one drew nothing, so the seeds of a wallet with no description left had no way to the money.
/// Owner: app
#[test]
fn seeds_with_no_description_are_shaped_into_their_wallet() {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(480, 640, 286);
    fixtures.camera(&["Camera"]);
    fixtures.carrying(Carry {
        inbox: vec![(
            Text::of("cosigner.txt"),
            Bytes::new(COSIGNERS[2].as_bytes().to_vec()),
        )],
        outbox: Vec::new(),
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, 480, 640);
    from_tools(&mut run);
    seed_read(&mut run, SEEDQR);
    seed_read(&mut run, SEEDQR_TOO);
    if run.fixtures.camera_running() {
        run.input(Input::Key(Key::Escape));
        run.rest();
    }
    let form = |press| own(B::Shape(press));
    run.bring_where(own(B::NoDescription));
    run.rest();
    for _ in 0..3 {
        run.bring_where(form(Form::Keys(true)));
        run.rest();
    }
    run.bring_where(form(Form::TypeKey));
    run.rest();
    typed(&mut run, COSIGNERS[0]);
    run.input(Input::Key(Key::Enter));
    run.rest();
    run.bring_where(form(Form::ScanKey));
    run.rest();
    assert!(run.fixtures.camera_running(), "the scanner is on");
    run.fixtures.camera_sees_qr(COSIGNERS[1].as_bytes());
    run.rest();
    assert!(!run.fixtures.camera_running(), "the key ended the scan");
    run.bring_where(tab(|s| matches!(s, F::Own(B::Shape(Form::FileKey(_))))));
    run.rest();
    run.bring_where(form(Form::Change(0)));
    run.rest();
    typed(&mut run, COSIGNERS[0]);
    run.bring_where(form(Form::UseTyped));
    run.rest();
    run.bring_where(form(Form::Make));
    run.rest();
    run.hold(&Press::App(AppPress::Device(
        faraday_device::Press::Wallets(faraday_wallets_area::Press::SpendBackup(F::Own(
            B::Confirm,
        ))),
    )));
    let page = said(&mut run);
    assert!(page.contains(EN.spend_backup_yes_my_money), "{page}");
    assert!(page.replace(' ', "").contains(SHAPED), "{page}");
}

/// Invariant: A seed that is none of a described wallet's keys is said, by the wallet's shown name, to be none of them, and gets the sheet that asks its passphrase; the sheet cancelled, the wallet's own seed read next loads with nothing asked, the wallet's row under Spend from opens Check the money, and both seeds are still loaded.
/// Regression: The cancelled sheet left its seed marked, so the next seed read was taken for that one with a passphrase and the first was removed; a wallet with no name of its own was left out of the line.
/// Owner: app
#[test]
fn a_seed_whose_passphrase_sheet_is_cancelled_stays_loaded() {
    let mut run = Run::start_cameras(1920, 1080, 96, &["Camera"]);
    from_tools(&mut run);
    seed_read(&mut run, SEEDQR_TOO);
    run.fixtures.camera_sees_qr(DESCRIPTOR.as_bytes());
    run.rest();
    let stray = faraday_strings::fill(
        EN.spend_backup_seed_not_wallets,
        &["331480db", EN.wallet_default_name],
    );
    let page = said(&mut run);
    assert!(page.contains(&stray), "{page}");
    run.bring_where(tab(|s| matches!(s, F::Own(B::StrayPass(_)))));
    run.rest();
    run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::Cancel));
    run.rest();
    assert_eq!(run.page(), tab_page());
    // The seed that is none of the wallet's is still said, so the page stays until the person
    // goes on.
    run.bring_where(own(B::Scan));
    run.rest();
    run.fixtures.camera_sees_qr(SEEDQR.as_bytes());
    run.rest();
    run.bring_where(tab(|s| matches!(s, F::Own(B::Choose(_)))));
    run.rest();
    let page = said(&mut run);
    assert!(page.replace(' ', "").contains(ADDRESS), "{page}");
    run.touch(&Press::App(AppPress::Open(super::Page::Device(
        faraday_device::Page::Home,
    ))));
    run.rest();
    let mut keys = pane_keys(&mut run);
    keys.sort_unstable();
    assert_eq!(keys, [FINGERPRINT_TOO, FINGERPRINT]);
}

/// Invariant: A codex32 string scanned in the tab loads as the key it makes and the tab comes back with it: That's everything opens the wallet of that key.
/// Regression: The tab's scanner named a codex32 string and dropped it, or left the person on Add a key.
/// Owner: app
#[test]
fn a_codex32_string_scanned_for_the_tab_is_its_seed() {
    let mut run = Run::start_cameras(1280, 800, 96, &["Camera"]);
    from_tools(&mut run);
    run.bring_where(own(B::Scan));
    run.rest();
    run.fixtures.camera_sees_qr(CODEX32.as_bytes());
    run.rest();
    assert_eq!(run.page(), tab_page(), "{:?}", said(&mut run));
    run.bring_where(own(B::Everything));
    run.rest();
    assert!(said(&mut run).replace(' ', "").contains(CODEX32_ADDRESS));
}

/// The Spend from a backup line of the menu of Files' one file pressed.
fn offered_in_files(run: &mut Run) {
    run.touch_where(files_press(|f| matches!(f, FilesPress::Menu(_))));
    run.rest();
    run.touch_where(files_press(|f| {
        matches!(
            f,
            FilesPress::Offer(Offer::SpendFromBackup(_) | Offer::SpendFromWords(_))
        )
    }));
    run.rest();
}

/// Invariant: Spend from a backup in the menu of a wallet's file in Files opens the tab on Check the money, on that wallet's own first address.
/// Regression: The offer opened the tab empty, or was not drawn.
/// Owner: app
#[test]
fn a_wallet_file_in_files_is_spent_from_by_its_menu() {
    let mut run = on_files_with((480, 640, 286), "mine.txt", DESCRIPTOR);
    run.watch_text();
    offered_in_files(&mut run);
    assert_eq!(run.page(), tab_page());
    assert!(said(&mut run).replace(' ', "").contains(ADDRESS));
}

/// The next process, after a lock pressed on the page on show.
fn locked_and_back(run: &mut Run) -> Run {
    super::lock_truth::press_lock(run);
    let lock = Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Lock,
    )));
    if super::has(run, &lock) {
        run.touch(&lock);
    }
    let mut next = super::lock_truth::after_the_lock_with(run, None);
    next.watch_text();
    next
}

/// Invariant: A lock with the tab on screen comes back to the tab, left and opened again with nothing pressed on it included: with a description that came in and the money said to show, its wallet opens again by itself and Write the payment stands as it was left.
/// Regression: The lock left the person on Home with the tab empty, so everything in the envelope was brought in again; or the description waited for a press on Open; or a tab only opened was forgotten.
/// Owner: app
#[test]
fn a_lock_comes_back_to_the_tab_with_what_came_in() {
    for opened_again in [false, true] {
        let mut run = on_files_with((480, 640, 286), "mine.txt", DESCRIPTOR);
        run.watch_text();
        offered_in_files(&mut run);
        run.bring_where(forward());
        run.rest();
        if opened_again {
            tool(&mut run, faraday_kernel::Tool::SpendBackup);
        }
        assert_eq!(run.page(), tab_page());
        let mut next = locked_and_back(&mut run);
        assert_eq!(next.page(), tab_page(), "{:?}", next.texts());
        let page = said(&mut next);
        assert!(page.contains(EN.spend_backup_have_psbt_button), "{page}");
    }
}

/// Invariant: Spend from a backup in the menu of a file of seed words, brought in from the boot stick, opens the tab with its seed in: That's everything opens its wallet.
/// Regression: The words' offer reached nothing, so a seed in Files had to be typed again.
/// Owner: app
#[test]
fn a_words_file_in_files_is_spent_from_by_its_menu() {
    let words = kit("spend-words", &[("words.txt", ORDINARY.as_bytes())]);
    let mut run = imported_at(&words, (480, 640, 286));
    pulled(&mut run);
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    offered_in_files(&mut run);
    assert_eq!(run.page(), tab_page());
    run.bring_where(own(B::Everything));
    run.rest();
    assert!(said(&mut run).replace(' ', "").contains(ADDRESS));
}

/// Invariant: Where What do you have? asks for the wallet's description, its Scan the descriptor opens the tab's scanner named for what it asks for, and the tab still takes a seed read there.
/// Regression: The scanner opened from that question took the descriptor alone, or was titled for anything (main db0b428b9)
/// Owner: app
#[test]
fn the_descriptors_scanner_says_what_it_asks_for() {
    let mut run = Run::start_cameras(480, 640, 286, &["Camera"]);
    from_tools(&mut run);
    seed_read(&mut run, SEEDQR);
    seed_read(&mut run, SEEDQR_TOO);
    if run.fixtures.camera_running() {
        run.input(Input::Key(Key::Escape));
        run.rest();
    }
    run.bring_where(own(B::ScanDescription));
    run.rest();
    assert!(run.fixtures.camera_running(), "the scanner is on");
    let texts = run.texts().join(" ");
    assert!(texts.contains(EN.scan_title_description), "{texts}");
    assert!(!texts.contains(EN.scan_scan_a_qr_code), "{texts}");
    run.fixtures.camera_sees_qr(SEEDQR.as_bytes());
    run.rest();
    assert!(!run.fixtures.camera_running(), "the seed is read");
}
