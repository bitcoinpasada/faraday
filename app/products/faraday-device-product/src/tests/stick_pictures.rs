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

/// One picture of `codes` side by side, each code as its luma made it.
fn side_by_side(codes: &[(usize, usize, Vec<u8>)]) -> Vec<u8> {
    let width = codes.iter().map(|c| c.0).sum();
    let height = codes.iter().map(|c| c.1).max().unwrap_or(0);
    let mut pixels = vec![255; width * height];
    let mut left = 0;
    for (w, h, luma) in codes {
        for y in 0..*h {
            pixels[y * width + left..][..*w].copy_from_slice(&luma[y * w..][..*w]);
        }
        left += w;
    }
    faraday_codec::png::grey_png(width, height, &pixels)
}

/// A QR code of `payload`, its width, height and luma.
fn luma(payload: &[u8]) -> (usize, usize, Vec<u8>) {
    use faraday_codec::qr::{Ecc, Payload, QUIET_ZONE, encode};
    let c = faraday_app_test::test_compute();
    let data = if payload.iter().all(u8::is_ascii_digit) {
        Payload::Numeric(payload)
    } else {
        Payload::Bytes(payload)
    };
    encode(c, data, Ecc::Low)
        .expect("a code")
        .to_luma(4, QUIET_ZONE)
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
    run.touch_where(visit(|p| matches!(p, Visit::In(..))));
    run.rest();
}

/// Import, or Import and load with `load`, pressed and its reads answered.
fn import(run: &mut Run, load: bool) {
    if load {
        run.touch_where(visit(|p| matches!(p, Visit::CopyLoad(_))));
    } else {
        run.touch_where(visit(|p| matches!(p, Visit::Copy(_))));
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

/// The next process, started from what the lock kept, on Files with the kit's stick in.
fn next_process(kit: &Kit, kept: Carry) -> Run {
    let mut fixtures = Fixtures::device(&kit.0);
    fixtures.display_of(1400, 900, 96);
    fixtures.carrying(kept);
    let mut next = Run::start_with(fixtures, 1400, 900);
    next.watch_text();
    open_files(&mut next);
    next
}

/// What a lock keeps of a stick's `pictures`, every one ticked by the person and imported.
fn kept_of(tag: &str, pictures: &[(&str, Vec<u8>)]) -> (Vec<String>, Carry) {
    // A note beside them, which a lock drops: without it there may be nothing to lock.
    let mut files = pictures.to_vec();
    files.push(("z-note.txt", b"a short note".to_vec()));
    let kit = kit(tag, &files);
    let mut run = on_files(&kit);
    for (name, _) in pictures {
        let tick = || visit(|p| matches!(p, Visit::In(_, n) if n.as_str() == *name));
        // The visit ticks them by itself: its tick is taken off, then the person's put on.
        run.touch_where(tick());
        run.rest();
        run.touch_where(tick());
        run.rest();
    }
    import(&mut run, false);
    for (name, _) in pictures {
        assert!(shows(&run, name), "{name} is in Files: {:?}", run.texts());
    }
    let kept = lock(&mut run);
    let names = kept.inbox.iter().map(|(n, _)| n.to_string()).collect();
    (names, kept)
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
    assert!(
        !says(&run, faraday_strings::EN.storage_event_seed_not_copied),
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

/// Invariant: A wallet's picture outlives a lock, though the next process reads none of its codes: it is in Files and goes to another stick as it came; a SeedQR's picture does not outlive it.
/// Regression: A lock dropped every picture of the Inbox, a wallet's with a seed's (`main` kept what each picture's codes hold).
/// Owner: app
#[test]
fn a_wallets_picture_outlives_a_lock_and_a_seedqrs_does_not() {
    let wallet = picture(faraday_testkit::savings().trim().as_bytes());
    let (names, kept) = kept_of(
        "pictures-lock",
        &[
            ("a-wallet.png", wallet.clone()),
            ("b-photo.png", picture(&seedqr_digits())),
        ],
    );
    assert!(names.contains(&"a-wallet.png".to_owned()), "{names:?}");
    assert!(!names.iter().any(|n| n.contains("photo")), "{names:?}");
    assert!(
        kept.inbox.iter().any(|(_, b)| *b.expose() == wallet),
        "the picture is as it came"
    );
    let other = kit("pictures-lock-next", &[]);
    let mut next = next_process(&other, kept);
    assert!(shows(&next, "a-wallet.png"), "{:?}", next.texts());
    let rows = std::cell::RefCell::new(Vec::new());
    let _ = next.draws_where(visit(|p| {
        if matches!(p, Visit::Inbox(_)) {
            rows.borrow_mut().push(p.clone());
        }
        false
    }));
    for p in rows.into_inner() {
        next.touch_where(visit(|q| *q == p));
        next.rest();
    }
    next.touch_where(visit(|p| matches!(p, Visit::Write(_))));
    next.settle();
    next.rest();
    let wrote = next
        .fixtures
        .written()
        .iter()
        .any(|(_, name, _)| name.as_str() == "a-wallet.png");
    assert!(wrote, "{:?}", next.texts());
}

/// BIP 32's first test vector's master private key, and a key in wallet import format.
const XPRV: &str = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
const WIF: &str = "L1aW4aubDFB7yfras2S1mN3bqg9nwySY8nkoLmJebSLD5BWv3ENZ";
/// BIP 173's address, and BIP 352's first test vector's.
const ADDRESS: &str = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4";
const SILENT: &str = "sp1qqgste7k9hx0qftg6qmwlkqtwuy6cycyavzmzj85c6qdfhjdpdjtdgqjuexzk6murw56suy3e0rd2cgqvycxttddwsvgxe2usfpxumr70xc9pkqwv";

/// Every picture imported is in `names`, or none is.
fn keeps(tag: &str, pictures: &[(&str, Vec<u8>)], kept: bool) {
    for (i, few) in pictures.chunks(4).enumerate() {
        let (names, _) = kept_of(&format!("pictures-{tag}-{i}"), few);
        for (name, _) in few {
            let is = names.iter().any(|n| n == name);
            assert_eq!(is, kept, "{tag}: {name} of {names:?}");
        }
    }
}

/// Invariant: A lock keeps a picture whose code is a file that cannot hold a secret: a PSBT or a wallet in one UR code, a transaction, a signed message, and a wallet's beside an address; it drops one of an address, a payment request, a silent payments address, a Lightning node's id or a Krux encrypted code.
/// Regression: What was kept was every picture the scanner names as public, so a lock kept an address's and dropped a PSBT's; `main` goes by the kind of file the codes are (`picture_holds`).
/// Owner: app
#[test]
fn a_lock_keeps_a_picture_by_the_files_its_codes_are() {
    use faraday_codec::ur::Encoder;
    let psbt = faraday_testkit::spend_complete().expect("a PSBT");
    let tx = super::decode_ways::FINISHED.trim();
    let ur = Encoder::psbt(&psbt, 4_000).expect("one part").next_part();
    let wallet = faraday_testkit::savings();
    let wallet_ur = Encoder::bytes(wallet.trim().as_bytes(), 4_000)
        .expect("one part")
        .next_part();
    let signed = faraday_psbt::message::signed_text(ADDRESS, &signature(), "a message");
    let beside = [luma(wallet.trim().as_bytes()), luma(ADDRESS.as_bytes())];
    keeps(
        "files",
        &[
            ("a-psbt.png", picture(ur.as_bytes())),
            ("b-wallet.png", picture(wallet_ur.as_bytes())),
            ("c-tx.png", picture(tx.as_bytes())),
            ("d-signed.png", picture(signed.as_bytes())),
            ("e-beside.png", side_by_side(&beside)),
        ],
        true,
    );
    let krux = faraday_testkit::krux_code(&[7; 16], "a passphrase", b"key").expect("a code");
    let node = "0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    keeps(
        "no-files",
        &[
            ("a-address.png", picture(ADDRESS.as_bytes())),
            (
                "b-request.png",
                picture(format!("bitcoin:{ADDRESS}?amount=0.1&label=Rent").as_bytes()),
            ),
            ("c-silent.png", picture(SILENT.as_bytes())),
            ("d-node.png", picture(node.as_bytes())),
            ("e-krux.png", picture(&krux)),
        ],
        false,
    );
}

/// A signature's bytes of the length a legacy one has, as a signed message's file writes them: a
/// kind is told by the form, not by the check.
fn signature() -> String {
    faraday_psbt::base64::encode(&[31; 65])
}

/// Invariant: A lock drops a picture whose code starts as an address or a payment request does and goes on with a private key or a seed's words, alone and beside a wallet's code.
/// Regression: A code was taken for public by its first letters, so a key's picture outlived the lock.
/// Owner: app
#[test]
fn a_key_behind_an_addresss_first_letters_does_not_outlive_a_lock() {
    let wallet = || luma(faraday_testkit::savings().trim().as_bytes());
    let codes = [
        format!("bitcoin:{XPRV}"),
        format!("sp1{XPRV}"),
        format!("bitcoin:{WIF}"),
        format!("bitcoin:{WORDS}"),
        format!("bitcoin:{ADDRESS}?label={WIF}"),
    ];
    let alone: Vec<(String, Vec<u8>)> = codes
        .iter()
        .enumerate()
        .map(|(i, code)| (format!("k{i}.png"), picture(code.as_bytes())))
        .collect();
    let beside = codes.iter().enumerate().map(|(i, code)| {
        let both = side_by_side(&[wallet(), luma(code.as_bytes())]);
        (format!("w{i}.png"), both)
    });
    let all: Vec<(String, Vec<u8>)> = alone.into_iter().chain(beside).collect();
    let all: Vec<(&str, Vec<u8>)> = all.iter().map(|(n, b)| (n.as_str(), b.clone())).collect();
    keeps("keys", &all, false);
}

/// Invariant: The stick's notice of its unprotected secrets names the picture of a private key, imported on the person's own tick or left out on the visit's.
/// Regression: A key's picture the person ticked came in with nothing said of it, and only one left out was named.
/// Owner: app
#[test]
fn a_private_keys_picture_is_in_the_sticks_notice() {
    for own in [true, false] {
        let kit = kit(
            &format!("pictures-notice-{own}"),
            &[("key.png", picture(WIF.as_bytes()))],
        );
        let mut run = on_files(&kit);
        if own {
            tick_first(&mut run);
            tick_first(&mut run);
        }
        import(&mut run, false);
        assert!(
            says(&run, "1 unprotected secret: key.png"),
            "own {own}: {:?}",
            run.texts()
        );
    }
}

/// Invariant: A lock drops a picture that holds a wallet's code beside another that is a seed's, that does not read, or that is cut off: only a picture whose every code was read and is public is kept.
/// Regression: A picture was kept for the one code in it that read as public, with a seed's code beside it that a person could still read (a scratched or cropped SeedQR).
/// Owner: app
#[test]
fn a_picture_with_a_code_in_doubt_does_not_outlive_a_lock() {
    let wallet = || luma(faraday_testkit::savings().trim().as_bytes());
    let seed = luma(&seedqr_digits());
    // Scratched: the middle of the code is gone, its corner squares stay.
    let mut scratched = seed.clone();
    let (side, at) = (seed.0, |modules: usize| (4 + modules) * 4);
    for y in at(9)..side - at(0) {
        for x in at(9)..side - at(0) {
            scratched.2[y * side + x] = 255;
        }
    }
    // Cut off: its left corner squares alone.
    let mut cut = seed.clone();
    for y in 0..side {
        for x in at(12)..side {
            cut.2[y * side + x] = 255;
        }
    }
    let (alone, _) = kept_of("pictures-alone", &[("w.png", side_by_side(&[wallet()]))]);
    assert!(alone.contains(&"w.png".to_owned()), "{alone:?}");
    for (tag, beside) in [("mixed", seed), ("scratched", scratched), ("cut", cut)] {
        let (names, _) = kept_of(
            &format!("pictures-{tag}"),
            &[("w.png", side_by_side(&[wallet(), beside]))],
        );
        assert!(!names.contains(&"w.png".to_owned()), "{tag}: {names:?}");
    }
}

/// Sixteen letters, as a phone's picture of a short note would hold them: a CompactSeedQR too.
const SIXTEEN: &[u8] = b"meet at 5 by sea";

/// Whether Home lists a key as loaded, by the fingerprint of the sixteen letters' seed.
fn a_key_is_loaded(run: &mut Run) -> bool {
    let home = super::Page::Device(faraday_device::Page::Home);
    run.touch(&Press::App(AppPress::Open(home)));
    run.rest();
    shows(run, "7449bb56")
}

/// A press on a button of the sheet drawn, by its words.
fn press_button(run: &mut Run, is: impl Fn(&Visit) -> bool) {
    run.touch_where(visit(is));
    run.rest();
}

/// Invariant: A picture whose code is 16 or 32 bytes of text that also read as a seed asks: Load as a key brings its words in and the key loads at the pull, or at once where the stick went while the sheet asked; Leave as a file, and Escape, load nothing and say so.
/// Regression: Such a code was passed over on a stick visit with nothing asked, so its key could not be loaded (main c3dd3d15d).
/// Owner: app
#[test]
fn a_code_that_may_be_text_or_a_seed_asks_and_loads_only_on_load() {
    let files = [("note.png", picture(SIXTEEN))];
    let asked = |tag: &str| {
        let kit = kit(tag, &files);
        let mut run = on_files(&kit);
        import(&mut run, false);
        assert!(
            shows(&run, faraday_strings::EN.text_seed_load),
            "{:?}",
            run.texts()
        );
        (kit, run)
    };
    let load = |p: &Visit| matches!(p, Visit::LoadText);
    let leave = |p: &Visit| matches!(p, Visit::LeaveText);

    let (_kit, mut run) = asked("pictures-ask-load");
    press_button(&mut run, load);
    assert!(shows(&run, "note-words.txt"), "{:?}", run.texts());
    assert!(!shows(&run, "key loaded"), "{:?}", run.texts());
    plug(&mut run, false);
    assert!(shows(&run, "1 key loaded"), "{:?}", run.texts());

    let (_kit, mut run) = asked("pictures-ask-pulled");
    plug(&mut run, false);
    press_button(&mut run, load);
    assert!(shows(&run, "note-words.txt"), "{:?}", run.texts());
    assert!(a_key_is_loaded(&mut run), "{:?}", run.texts());

    for escape in [false, true] {
        let (_kit, mut run) = asked(&format!("pictures-ask-leave-{escape}"));
        if escape {
            run.fixtures
                .input(&[faraday_fixture_adapters::Scripted::Key(
                    faraday_port::event::Key::Escape,
                )]);
            run.settle();
            run.rest();
        } else {
            press_button(&mut run, leave);
        }
        assert!(
            says(&run, faraday_strings::EN.qr_read_text_left),
            "{:?}",
            run.texts()
        );
        plug(&mut run, false);
        assert!(!shows(&run, "key loaded"), "{:?}", run.texts());
        assert!(!shows(&run, "note-words.txt"), "{:?}", run.texts());
        assert!(shows(&run, "note.png"), "{:?}", run.texts());
        assert!(
            !says(&run, faraday_strings::EN.storage_event_seed_not_copied),
            "{:?}",
            run.texts()
        );
        assert!(!a_key_is_loaded(&mut run), "{:?}", run.texts());
    }
}

/// Invariant: The boot stick's import brings in what a picture's code holds: a wallet's description asks to be added as a wallet.
/// Regression: The boot import read no code of a picture beyond a SeedQR, and said of a wallet's that its codes are not read here.
/// Owner: app
#[test]
fn the_boot_import_brings_in_a_pictures_wallet() {
    let kit = super::boot_landing::kit(
        "pictures",
        &[(
            "savings.png",
            &picture(faraday_testkit::savings().trim().as_bytes()),
        )],
    );
    let mut fixtures = Fixtures::device(&kit.0);
    fixtures.display_of(1400, 900, 96);
    let mut run = Run::start_with(fixtures, 1400, 900);
    run.watch_text();
    run.rest();
    run.touch_where(|p| faraday_present::Pressed::kind(p) == "faraday-boot-import.Go");
    run.rest();
    // The wallet it holds asks to be added, as one from a file does.
    assert!(shows(&run, "Add this wallet"), "{:?}", run.texts());
    assert!(shows(&run, "Savings"), "{:?}", run.texts());
}
