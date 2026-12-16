//! What the Public files sheet offers beside its rows' files: a code to show and a picture of it,
//! the files of a key loaded here, More options; and what it makes for a silent payments wallet,
//! its `sp()` descriptor among it.

use faraday_app_test::test_compute;
use faraday_bip::keys::{MultisigScriptType, Network};
use faraday_bip::silent_wallet::SilentWallet;
use faraday_keys::Keys;
use faraday_public_files::{CodeRow, Press as Sheet, PublicFile as K};
use faraday_strings::EN;

use super::inbox_loader::{WIDE, comes, drawn, files_press, imported_at, kit, pulled, savings};
use super::public_files::{kept_outbox, make, open_card, open_sheet, sheet};
use super::wallet_card::act;
use super::{ORDINARY, ORDINARY_TOO, Run, key_typed_on, new_key_locked_in};
use crate::{AppPress, Press};

/// A control of the sheet pressed.
fn touch(run: &mut Run, press: &Sheet) {
    run.scroll_where(sheet(press.clone()));
    run.touch_where(sheet(press.clone()));
    run.rest();
}

/// A row of the sheet pressed.
fn press(run: &mut Run, what: K) {
    touch(run, &Sheet::Make(what));
}

fn png(what: K) -> Sheet {
    Sheet::Png(CodeRow::File(what))
}

fn scan(press: faraday_scan::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Scan(press)))
}

/// Show as QR of a row: the code's sheet is up with `title`, over the Public files sheet.
fn shown(run: &mut Run, row: CodeRow, title: &str) {
    touch(run, &Sheet::Show(row));
    assert!(
        super::has(run, &scan(faraday_scan::Press::QrDone)) && drawn(run, title),
        "{title}: {:?}",
        run.texts()
    );
}

/// The code's sheet put away: the Public files sheet is on show again.
fn done(run: &mut Run) {
    run.touch(&scan(faraday_scan::Press::QrDone));
    run.rest();
    assert!(
        drawn(run, EN.glance_sheet_public_files),
        "{:?}",
        run.texts()
    );
}

/// The files whose name holds `part`.
fn named<'a>(outbox: &'a [(String, Vec<u8>)], part: &str) -> Vec<&'a (String, Vec<u8>)> {
    outbox.iter().filter(|(n, _)| n.contains(part)).collect()
}

/// The text the pictures' codes hold together, read as a wallet app's camera reads them.
fn read(pictures: &[&(String, Vec<u8>)]) -> String {
    let mut parts = faraday_qr::Assembler::default();
    for (name, png) in pictures {
        let codes = faraday_files::qr_in_png(test_compute(), png).expect("a picture");
        let [code] = codes.as_slice() else {
            panic!("{name} holds one code")
        };
        let text = core::str::from_utf8(code).expect("text");
        match parts.feed(text) {
            faraday_qr::Step::Done(
                faraday_qr::Arrived::Text(t) | faraday_qr::Arrived::Descriptor(t),
            ) => return t.to_string(),
            faraday_qr::Step::Part { .. } => {}
            _ => return text.to_owned(),
        }
    }
    panic!("the parts are not whole")
}

/// Invariant: On a wallet's Public files sheet, PNG beside the descriptor writes a picture whose code holds the wallet's descriptor, and beside Specter DIY's command, under More options, the pictures of its command's numbered parts, which together give `addwallet` with the wallet's name.
/// Regression: The sheet offered neither picture, so a wallet's code left as a picture only through a backup's plan, and Specter DIY, which scans its command, was given a text file alone.
/// Owner: app
#[test]
fn the_descriptors_and_specter_diys_pictures_are_written_by_their_png() {
    let wallet = savings();
    let stick = kit("pictures", &[("savings.txt", wallet.as_bytes())]);
    let mut run = imported_at(&stick, WIDE);
    run.hold(&files_press(faraday_files_area::FilesPress::WalletHold));
    pulled(&mut run);
    open_sheet(&mut run);
    touch(&mut run, &png(K::Descriptor));
    touch(&mut run, &Sheet::More);
    touch(&mut run, &png(K::SpecterDiy));
    let outbox = kept_outbox(&mut run);
    let names: Vec<&String> = outbox.iter().map(|(n, _)| n).collect();
    assert!(names.iter().all(|n| n.ends_with(".png")), "{names:?}");
    let descriptor = named(&outbox, "-descriptor");
    assert!(!descriptor.is_empty(), "{names:?}");
    assert_eq!(read(&descriptor).trim(), wallet.trim());
    let specter = named(&outbox, "-specter-diy");
    assert!(specter.len() > 1, "its command is in parts: {names:?}");
    let command = read(&specter);
    assert!(command.starts_with("addwallet "), "{command}");
    assert!(command.contains("sortedmulti(2,"), "{command}");
}

/// The silent payments record, on Mainnet, of the key `points` makes, under the fingerprint of
/// the key `named` makes.
fn record(named: &str, points: &str) -> String {
    let c = test_compute();
    let one = |words: &str| {
        let mut keys = Keys::on(Network::Mainnet, true);
        assert!(keys.add_words(c, words, "key", None).is_ok());
        keys
    };
    let (under, over) = (one(named), one(points));
    let r = over.silent_receiver(c, 0, 0).expect("a receiver");
    SilentWallet {
        network: Network::Mainnet,
        fingerprint: under.info(0).expect("a key").fingerprint,
        account: 0,
        scan: r.scan_public_key(),
        spend: r.spend_public_key(),
        labels: 0,
    }
    .to_text()
}

/// The session with the silent payments wallet of `record`, brought on the boot stick while its
/// key is not loaded; the stick is out again.
fn with_the_record(tag: &str, record: &str) -> Run {
    let stick = kit(tag, &[("silent.txt", record.as_bytes())]);
    let mut run = imported_at(&stick, (480, 640, 286));
    pulled(&mut run);
    run
}

/// The words New key makes of the flips `new_key_locked_in` presses.
fn flipped_words() -> String {
    let mut entropy = [0u8; 16];
    for i in 0..128u32 {
        if i.wrapping_mul(2_654_435_761) >> 31 == 1 {
            entropy[i as usize / 8] |= 0x80 >> (i % 8);
        }
    }
    let english = faraday_bip::bip39::Language::English;
    let words = faraday_keys::words::from_entropy(english, &entropy).expect("twelve words");
    let words: Vec<&str> = words.indices().iter().map(|&i| english.word(i)).collect();
    words.join(" ")
}

/// How many filled squares the backup sheet in the Outbox draws: a code's are hundreds.
fn squares(outbox: &[(String, Vec<u8>)]) -> usize {
    let sheets = named(outbox, "-backup.pdf");
    let [(_, pdf)] = sheets.as_slice() else {
        panic!(
            "one sheet: {:?}",
            outbox.iter().map(|(n, _)| n).collect::<Vec<_>>()
        )
    };
    String::from_utf8_lossy(pdf).matches(" re f").count()
}

/// Invariant: While a silent payments wallet's key waits for its backup, its Public files sheet offers no picture of its address, its sp() descriptor does not leave, and the backup sheet it writes has no code of it; the same wallet with no key waiting is offered the picture and its sheet has the code.
/// Regression: The files were made as if no key waited, so the address of a key not yet backed up left as a code to be paid (main 9dded92c6).
/// Owner: app
#[test]
fn a_silent_wallets_address_leaves_as_no_code_while_its_key_waits_for_its_backup() {
    let record = record(&flipped_words(), &flipped_words());
    let mut run = with_the_record("silent-free", &record);
    open_sheet(&mut run);
    assert!(run.draws_where(sheet(png(K::Descriptor))));
    press(&mut run, K::BackupSheet);
    assert!(squares(&kept_outbox(&mut run)) > 200, "the address's code");

    let mut run = with_the_record("silent-held", &record);
    new_key_locked_in(&mut run);
    open_sheet(&mut run);
    assert!(run.draws_where(make(K::Descriptor)), "the sheet is up");
    assert!(
        !run.draws_where(sheet(png(K::Descriptor))),
        "no picture row"
    );
    press(&mut run, K::BackupSheet);
    // Its sp() descriptor is under More options, and its press says why it does not leave.
    touch(&mut run, &Sheet::More);
    press(&mut run, K::SpDescriptor);
    assert!(
        !drawn(&run, EN.silent_a_silent_payments_descriptor)
            && comes(&mut run, EN.silent_no_address),
        "{:?}",
        run.texts()
    );
    assert!(squares(&kept_outbox(&mut run)) < 50, "no code on the sheet");
}

/// Invariant: A silent payments wallet whose record a loaded key contradicts has no files: a press on a row says the wallet has none of that kind, and nothing goes in the Outbox.
/// Regression: The files were made without asking the loaded keys, so a record that names a loaded key over another key's points was written out as that key's wallet.
/// Owner: app
#[test]
fn a_silent_record_a_loaded_key_contradicts_has_no_files() {
    let run = with_the_record("silent-differs", &record(ORDINARY, ORDINARY_TOO));
    let mut run = key_typed_on(run, ORDINARY);
    run.watch_text();
    open_sheet(&mut run);
    for (n, what) in [
        Sheet::Make(K::Descriptor),
        Sheet::Make(K::BackupSheet),
        png(K::Descriptor),
        Sheet::Show(CodeRow::File(K::Descriptor)),
    ]
    .iter()
    .enumerate()
    {
        touch(&mut run, what);
        assert!(
            comes(&mut run, EN.public_files_none_made),
            "press {n}: {:?}",
            run.texts()
        );
    }
    assert!(kept_outbox(&mut run).is_empty());
}

/// A 2-of-3 wallet, on Mainnet, of the key of `words` and two whose seeds are not here; that
/// key's account key as the wallet writes it, and its fingerprint.
fn one_of_three(words: &str) -> (String, String, [u8; 4]) {
    let c = test_compute();
    let mut keys = Keys::on(Network::Mainnet, true);
    assert!(keys.add_words(c, words, "key", None).is_ok());
    let own = keys
        .multisig_account(c, 0, MultisigScriptType::NativeSegwit, 0, false)
        .expect("the key")
        .expect("its account");
    let fp = own.fingerprint;
    let own = format!(
        "[{}/48h/0h/0h/2h]{}",
        faraday_keys::fp_text(fp).as_str(),
        own.xpub
    );
    let savings = savings();
    let first = savings.find('[').expect("a key");
    let end = savings[first..].find("/<0;1>").expect("its branches") + first;
    let body = format!("{}{}{}", &savings[..first], own, &savings[end..]);
    let body = body.split('#').next().expect("the descriptor");
    let wallet = faraday_bip::policy::WalletPolicy::parse_any(c, body).expect("the wallet");
    let key = wallet.keys().iter().find(|k| k.fingerprint() == Some(fp));
    let own = key.expect("the key").key_text().to_string();
    (wallet.to_descriptor_checksummed().to_string(), own, fp.0)
}

/// Invariant: For the one key of a 2-of-3 wallet loaded here, the Public files sheet writes its account key and its signed BIP 129 record by their rows, shows each as a code to scan, and keeps each code as a picture, from the sheet's PNG or the code's own; the cosigners whose seeds are not here have none.
/// Regression: The account key files were made only by a backup's checklist, so a cosigner's key could not be given out from the wallet.
/// Owner: app
#[test]
fn a_loaded_keys_files_and_codes_leave_by_their_rows() {
    let (wallet, own, fp) = one_of_three(ORDINARY);
    let stick = kit("account-keys", &[("savings.txt", wallet.as_bytes())]);
    let mut run = imported_at(&stick, WIDE);
    run.hold(&files_press(faraday_files_area::FilesPress::WalletHold));
    pulled(&mut run);
    let mut run = key_typed_on(run, ORDINARY);
    run.watch_text();
    open_sheet(&mut run);
    let (key, record) = (CodeRow::Key(fp), CodeRow::Record(fp));
    touch(&mut run, &Sheet::Key(key));
    touch(&mut run, &Sheet::Key(record));
    let name = faraday_keys::fp_text(faraday_bip::keys::Fingerprint(fp));
    let name = name.as_str();
    let title = [name, EN.create_multisig_native];
    shown(
        &mut run,
        key,
        &faraday_strings::fill(EN.code_view_xpub_kind, &title),
    );
    run.touch(&scan(faraday_scan::Press::QrPng));
    run.rest();
    done(&mut run);
    touch(&mut run, &Sheet::Png(record));
    let outbox = kept_outbox(&mut run);
    let bytes = |end: &str| {
        let want = format!("xpub-{name}{end}");
        let found = outbox.iter().find(|(n, _)| *n == want);
        found.unwrap_or_else(|| {
            panic!(
                "{want}: {:?}",
                outbox.iter().map(|(n, _)| n).collect::<Vec<_>>()
            )
        })
    };
    let names: Vec<&String> = outbox.iter().map(|(n, _)| n).collect();
    assert_eq!(names.len(), 4, "the loaded key's alone: {names:?}");
    assert!(String::from_utf8_lossy(&bytes(".txt").1).contains(&own));
    let signed = String::from_utf8_lossy(&bytes("-bsms.txt").1).into_owned();
    assert!(signed.contains(&own), "{signed}");
    assert_eq!(read(&[bytes("-bsms.png")]), signed);
    let account = read(&[bytes(".png")]).to_lowercase();
    assert!(account.starts_with("ur:crypto-account/"), "{account}");
}

/// Invariant: Show as QR beside the descriptor, the multisig config, BIP 129's record and Specter DIY's command opens the code's sheet, titled by what it is, over the Public files sheet, which Done brings back; the files few people need are not on the sheet until More options is pressed.
/// Regression: The sheet offered files alone, so a wallet app that scans could take none of them but the descriptor from the wallet's card, and every kind stood in one long list.
/// Owner: app
#[test]
fn each_code_shows_over_the_sheet_and_more_options_opens_the_rest() {
    let wallet = savings();
    let stick = kit("codes", &[("savings.txt", wallet.as_bytes())]);
    let mut run = imported_at(&stick, WIDE);
    run.hold(&files_press(faraday_files_area::FilesPress::WalletHold));
    pulled(&mut run);
    run.watch_text();
    open_sheet(&mut run);
    for (what, title) in [
        (K::Descriptor, EN.code_view_wallet_descriptor),
        (K::MultisigConfig, EN.code_view_multisig),
        (K::Bsms, EN.code_view_bsms_descriptor),
    ] {
        let title = faraday_strings::fill(title, &["Savings"]);
        shown(&mut run, CodeRow::File(what), &title);
        done(&mut run);
    }
    run.scroll_where(sheet(Sheet::More));
    assert!(!run.draws_where(make(K::Electrum)));
    touch(&mut run, &Sheet::More);
    run.scroll_where(make(K::Electrum));
    assert!(run.draws_where(make(K::Electrum)), "{:?}", run.texts());
    assert!(!run.draws_where(sheet(Sheet::More)));
    let title = faraday_strings::fill(EN.code_view_specter_diy, &["Savings"]);
    shown(&mut run, CodeRow::File(K::SpecterDiy), &title);
}

/// Invariant: A silent payments wallet's sp() descriptor, under More options, opens the Secret out sheet and is in the Outbox only once the person holds there, with the key's origin; with no key loaded that gives the wallet, the press names the key to load and nothing leaves.
/// Regression: The descriptor carries the scan key, so as a public file it would leave with no word of what it gives away; the sheet did not offer it at all.
/// Owner: app
#[test]
fn a_silent_wallets_sp_descriptor_leaves_only_through_the_secret_sheet() {
    use faraday_secrets::Press as S;
    let secret = |p: S| Press::App(AppPress::Device(faraday_device::Press::Secrets(p)));
    let mut run = with_the_record("silent-sp", &record(ORDINARY, ORDINARY));
    run.watch_text();
    open_sheet(&mut run);
    touch(&mut run, &Sheet::More);
    press(&mut run, K::SpDescriptor);
    let c = test_compute();
    let mut keys = Keys::on(Network::Mainnet, true);
    assert!(keys.add_words(c, ORDINARY, "key", None).is_ok());
    let fp = faraday_keys::fp_text(keys.info(0).expect("the key").fingerprint);
    let load = faraday_strings::fill(EN.silent_descriptor_needs_key, &[fp.as_str()]);
    assert!(comes(&mut run, &load), "{:?}", run.texts());
    assert!(!drawn(&run, EN.silent_a_silent_payments_descriptor));
    assert!(kept_outbox(&mut run).is_empty());

    let run = with_the_record("silent-sp-key", &record(ORDINARY, ORDINARY));
    let mut run = key_typed_on(run, ORDINARY);
    run.watch_text();
    open_sheet(&mut run);
    touch(&mut run, &Sheet::More);
    press(&mut run, K::SpDescriptor);
    assert!(
        drawn(&run, EN.silent_a_silent_payments_descriptor),
        "{:?}",
        run.texts()
    );
    run.scroll_to(&secret(S::Unprotected));
    run.touch(&secret(S::Unprotected));
    run.rest();
    run.hold(&secret(S::Hold));
    run.rest();
    let outbox = kept_outbox(&mut run);
    let [(name, text)] = outbox.as_slice() else {
        panic!(
            "one file: {:?}",
            outbox.iter().map(|(n, _)| n).collect::<Vec<_>>()
        )
    };
    assert!(name.ends_with("-sp-descriptor.txt"), "{name}");
    let origin = format!("sp([{}/352h/0h/0h]spscan1q", fp.as_str());
    let text = String::from_utf8_lossy(text);
    assert!(
        text.starts_with(&origin),
        "the key's origin, then its scan key"
    );
}

/// Invariant: Show wallet QR on a wallet's card says to back up before receiving while a key of the wallet waits for its backup, and says nothing of it while none waits.
/// Regression: The code of a wallet's descriptor, which makes its addresses, was shown with no word that a key was not yet backed up (main 6b6f01d22).
/// Owner: app
#[test]
fn a_wallets_code_says_to_back_up_first_while_a_key_waits() {
    let (wallet, ..) = one_of_three(&flipped_words());
    let cautioned = |tag: &str, waits: bool| {
        let stick = kit(tag, &[("savings.txt", wallet.as_bytes())]);
        let mut run = imported_at(&stick, (480, 640, 286));
        let hold = files_press(faraday_files_area::FilesPress::WalletHold);
        run.scroll_to(&hold);
        run.hold(&hold);
        pulled(&mut run);
        if waits {
            new_key_locked_in(&mut run);
        }
        run.watch_text();
        open_card(&mut run);
        run.scroll_where(act(faraday_wallets::Act::ShowWallet));
        run.touch_where(act(faraday_wallets::Act::ShowWallet));
        run.rest();
        assert!(super::has(&run, &scan(faraday_scan::Press::QrDone)));
        drawn(&run, EN.glance_back_up_before)
    };
    assert!(!cautioned("code-free", false), "no key of it waits");
    assert!(cautioned("code-held", true));
}
