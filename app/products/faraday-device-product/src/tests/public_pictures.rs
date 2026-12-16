//! The Public files sheet's two pictures, the descriptor's and Specter DIY's, and what the sheet
//! makes for a silent payments wallet whose key waits for its backup or contradicts its record.

use faraday_app_test::test_compute;
use faraday_bip::keys::Network;
use faraday_bip::silent_wallet::SilentWallet;
use faraday_keys::Keys;
use faraday_public_files::PublicFile as K;
use faraday_strings::EN;

use super::inbox_loader::{WIDE, files_press, imported_at, kit, pulled, savings};
use super::public_files::{kept_outbox, make, open_sheet};
use super::{ORDINARY, ORDINARY_TOO, Run, key_typed_on, new_key_locked_in};

/// A row of the sheet pressed.
fn press(run: &mut Run, what: K) {
    run.scroll_where(make(what));
    run.touch_where(make(what));
    run.rest();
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

/// Invariant: On a wallet's Public files sheet, the descriptor's picture row writes a picture whose code holds the wallet's descriptor, and Specter DIY's picture row the pictures of its command's numbered parts, which together give `addwallet` with the wallet's name.
/// Regression: The sheet offered neither picture, so a wallet's code left as a picture only through a backup's plan, and Specter DIY, which scans its command, was given a text file alone.
/// Owner: app
#[test]
fn the_descriptors_and_specter_diys_pictures_are_written_by_their_rows() {
    let wallet = savings();
    let stick = kit("pictures", &[("savings.txt", wallet.as_bytes())]);
    let mut run = imported_at(&stick, WIDE);
    run.hold(&files_press(faraday_files_area::FilesPress::WalletHold));
    pulled(&mut run);
    open_sheet(&mut run);
    press(&mut run, K::DescriptorQr);
    press(&mut run, K::SpecterDiyQr);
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

/// Invariant: While a silent payments wallet's key waits for its backup, its Public files sheet offers no picture of its address, and the backup sheet it writes has no code of it; the same wallet with no key waiting is offered the picture and its sheet has the code.
/// Regression: The files were made as if no key waited, so the address of a key not yet backed up left as a code to be paid (main 9dded92c6).
/// Owner: app
#[test]
fn a_silent_wallets_address_leaves_as_no_code_while_its_key_waits_for_its_backup() {
    let record = record(&flipped_words(), &flipped_words());
    let mut run = with_the_record("silent-free", &record);
    open_sheet(&mut run);
    assert!(run.draws_where(make(K::DescriptorQr)));
    press(&mut run, K::BackupSheet);
    assert!(squares(&kept_outbox(&mut run)) > 200, "the address's code");

    let mut run = with_the_record("silent-held", &record);
    new_key_locked_in(&mut run);
    open_sheet(&mut run);
    assert!(run.draws_where(make(K::Descriptor)), "the sheet is up");
    assert!(!run.draws_where(make(K::DescriptorQr)), "no picture row");
    press(&mut run, K::BackupSheet);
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
    for what in [K::Descriptor, K::BackupSheet, K::DescriptorQr] {
        press(&mut run, what);
        assert!(
            super::inbox_loader::comes(&mut run, EN.public_files_none_made),
            "{}: {:?}",
            what.wire(),
            run.texts()
        );
    }
    assert!(kept_outbox(&mut run).is_empty());
}
