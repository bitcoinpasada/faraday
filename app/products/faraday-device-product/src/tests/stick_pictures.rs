//! A stick's files brought in by the visit, run whole by the stick put in and pulled and the presses
//! Files draws: what Import and load brought across a lock, and a picture read for its codes as the
//! camera reads them (`docs/FLOWS.md`, "The stick in Files"; `main`'s `qr_read`).

use faraday_fixture_adapters::Fixtures;
use faraday_port::bytes::Bytes;
use faraday_port::storage::{Carry, Files};
use faraday_stick_visit::Press as Visit;

use super::stick_visit_routes::{kit, open_files, plug};
use super::{AppPress, Kit, Press, Run, files_press_visit};

/// The twelve words of the seed every test here loads.
const WORDS: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// The same seed as a SeedQR's digits: each word's number, four digits.
fn seedqr_digits() -> Vec<u8> {
    let mut digits = "0000".repeat(11);
    digits.push_str("0003");
    digits.into_bytes()
}

/// A picture of one QR code holding `payload`, as a phone or a printer would keep it.
fn picture(payload: &[u8]) -> Vec<u8> {
    use faraday_codec::qr::{Ecc, Payload, encode};
    let c = faraday_app_test::test_compute();
    let data = if payload.iter().all(u8::is_ascii_digit) {
        Payload::Numeric(payload)
    } else {
        Payload::Bytes(payload)
    };
    let code = encode(c, data, Ecc::Low).expect("a code");
    faraday_codec::png::qr_png(&code, 4)
}

/// The product on Files with the kit's stick in, on a window wide enough for both cards and the
/// visit's lines, and the text watched.
fn on_files(kit: &Kit) -> Run {
    let mut fixtures = Fixtures::device(&kit.0);
    fixtures.display_of(1400, 900, 96);
    let mut run = Run::start_with(fixtures, 1400, 900);
    run.watch_text();
    open_files(&mut run);
    run
}

fn visit(is: impl Fn(&Visit) -> bool) -> impl Fn(&Press) -> bool {
    files_press_visit(is)
}

/// The stick's file in the first row ticked by the person.
fn tick_first(run: &mut Run) {
    run.touch_where(visit(|p| matches!(p, Visit::In(0))));
    run.rest();
}

/// Import, or Import and load with `load`, pressed and its reads answered.
fn import(run: &mut Run, load: bool) {
    if load {
        run.touch_where(visit(|p| matches!(p, Visit::CopyLoad)));
    } else {
        run.touch_where(visit(|p| matches!(p, Visit::Copy)));
    }
    run.rest();
}

/// Whether a line drawn holds `part`.
fn shows(run: &Run, part: &str) -> bool {
    run.texts().iter().any(|t| t.contains(part))
}

/// Whether a line drawn holds every fixed part of `line`, whatever fills its `{}`.
fn says(run: &Run, line: &str) -> bool {
    run.texts()
        .iter()
        .any(|t| line.split("{}").all(|part| t.contains(part)))
}

/// Lock, from the power menu, its sealing question answered where it asks: what the lock kept.
fn lock(run: &mut Run) -> Carry {
    run.touch(&Press::App(AppPress::PowerMenu));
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
        run.rest();
    }
    let kept = run.fixtures.kept().expect("the lock kept the carry");
    let again = |files: &Files| -> Files {
        files
            .iter()
            .map(|(name, bytes)| (name.clone(), Bytes::new(bytes.expose().clone())))
            .collect()
    };
    Carry {
        inbox: again(&kept.inbox),
        outbox: again(&kept.outbox),
        kept: again(&kept.kept),
    }
}

/// Invariant: A key file Import and load brought loads at the pull; with a lock between the import and the pull nothing of it crosses: the key file is gone from Files, the pull loads no key, and the wallet file brought beside it stays.
/// Regression: What Import and load kept to load at the pull was held by the visit's handles of files, which name other files once a lock has built the scope again; `main` kept nothing of the load over a lock, and a lock drops a key file from Files.
/// Owner: app
#[test]
fn import_and_load_carries_no_key_over_a_lock() {
    let files = [
        ("a-words.txt", WORDS.as_bytes().to_vec()),
        ("b-wallet.txt", faraday_testkit::savings().into_bytes()),
    ];
    // With no lock, the pull loads the key.
    let kit_one = kit("pictures-load", &files);
    let mut run = on_files(&kit_one);
    tick_first(&mut run);
    import(&mut run, true);
    plug(&mut run, false);
    assert!(shows(&run, "1 key loaded"), "{:?}", run.texts());

    let kit_two = kit("pictures-load-lock", &files);
    let mut run = on_files(&kit_two);
    tick_first(&mut run);
    import(&mut run, true);
    assert!(shows(&run, "a-words.txt") && shows(&run, "b-wallet.txt"));
    let kept = lock(&mut run);
    let names: Vec<&str> = kept.inbox.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["b-wallet.txt"], "what the lock kept of Files");
    // The next process, the stick still in, then pulled.
    let mut fixtures = Fixtures::device(&kit_two.0);
    fixtures.display_of(1400, 900, 96);
    fixtures.carrying(kept);
    let mut next = Run::start_with(fixtures, 1400, 900);
    next.watch_text();
    open_files(&mut next);
    plug(&mut next, false);
    assert!(!shows(&next, "key loaded"), "{:?}", next.texts());
    assert!(!shows(&next, "a-words.txt"), "{:?}", next.texts());
    assert!(shows(&next, "b-wallet.txt"), "{:?}", next.texts());
}

/// Invariant: A picture of a SeedQR the person ticked comes in as its words, named after the picture and said so, and its key loads when the stick is pulled, after a plain Import too; on the visit's own tick it stays out, said so.
/// Regression: The visit put a picture's bytes in Files and dropped what its codes held, so a SeedQR on a stick never loaded its key (`main`'s `visit_seedqr`).
/// Owner: app
#[test]
fn a_seedqr_picture_comes_in_as_its_words_and_loads_at_the_pull() {
    let png = picture(&seedqr_digits());
    let kit_own = kit("pictures-seedqr", &[("wallet-seedqr.png", png.clone())]);
    let mut run = on_files(&kit_own);
    tick_first(&mut run);
    import(&mut run, false);
    assert!(
        says(&run, faraday_strings::EN.qr_read_a_seedqr_copied),
        "{:?}",
        run.texts()
    );
    assert!(shows(&run, "wallet-seedqr-words.txt"), "{:?}", run.texts());
    plug(&mut run, false);
    assert!(shows(&run, "1 key loaded"), "{:?}", run.texts());

    let kit_default = kit("pictures-seedqr-default", &[("photo.png", png)]);
    let mut run = on_files(&kit_default);
    import(&mut run, false);
    assert!(
        says(&run, faraday_strings::EN.storage_event_seed_not_copied),
        "{:?}",
        run.texts()
    );
    assert!(!shows(&run, "photo-words.txt"), "{:?}", run.texts());
}

/// Invariant: A wallet's description in two UR parts, one picture each, comes in whole once the second picture is read, as a wallet named after that picture, and said so.
/// Regression: The visit read no code of a picture beyond a SeedQR, so a transfer in parts kept as pictures could not be brought in from a stick (`main`'s `qr_read` read them as the camera does).
/// Owner: app
#[test]
fn ur_parts_in_two_pictures_come_in_whole() {
    let descriptor = faraday_testkit::savings();
    let mut encoder =
        faraday_codec::ur::Encoder::bytes(descriptor.as_bytes(), descriptor.len() / 2 + 16)
            .expect("the encoder");
    let one = encoder.next_part();
    let two = encoder.next_part();
    let kit = kit(
        "pictures-ur",
        &[
            ("part-1.png", picture(one.as_bytes())),
            ("part-2.png", picture(two.as_bytes())),
        ],
    );
    let mut run = on_files(&kit);
    import(&mut run, false);
    assert!(
        shows(&run, "part-2.png read into Files as part-2.txt"),
        "{:?}",
        run.texts()
    );
    assert!(shows(&run, "Wallet descriptor"), "{:?}", run.texts());
}

/// Invariant: A picture with no code that can be read comes in as a file, said so.
/// Regression: A picture whose codes could not be read came in with nothing said of it (`main`'s "no QR code read").
/// Owner: app
#[test]
fn a_picture_with_no_code_is_said_so() {
    let blank = faraday_codec::png::grey_png(64, 64, &[255; 64 * 64]);
    let kit = kit("pictures-none", &[("blank.png", blank)]);
    let mut run = on_files(&kit);
    import(&mut run, false);
    assert!(
        says(&run, faraday_strings::EN.qr_read_copied_no_qr),
        "{:?}",
        run.texts()
    );
}

/// Invariant: One picture of a transfer in two parts, read from a stick, holds the process until a lock: the stick's card asks to lock, and the lock keeps nothing of the part.
/// Regression: A part of a transfer read from a stick's picture was not held, so the process counted clean with a part of a secret in it (main bec169c60).
/// Owner: app
#[test]
fn a_part_read_from_a_picture_is_held_until_the_lock() {
    let descriptor = faraday_testkit::savings();
    let mut encoder =
        faraday_codec::ur::Encoder::bytes(descriptor.as_bytes(), descriptor.len() / 2 + 16)
            .expect("the encoder");
    let one = encoder.next_part();
    let kit = kit("pictures-part", &[("part-1.png", picture(one.as_bytes()))]);
    let mut run = on_files(&kit);
    assert!(!shows(&run, "Lock to use the stick"), "{:?}", run.texts());
    import(&mut run, false);
    // The card follows the clean marker, which the read's own frame does not show yet: the
    // clock's next second draws it.
    run.fixtures.advance(2_000);
    run.settle();
    run.rest();
    assert!(shows(&run, "Lock to use the stick"), "{:?}", run.texts());
    let kept = lock(&mut run);
    assert!(kept.inbox.is_empty(), "the lock kept a file of the part");
}
