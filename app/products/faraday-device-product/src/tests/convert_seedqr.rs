//! Convert a seed's SeedQR on the device as a person makes and keeps one: a key typed in on Add
//! a key, Convert's SeedQR row, Save as a file through the Secret out sheet into the Outbox, and
//! Check my copy read back by the fixture's camera, a QR code held before it drawn into its frame
//! and read by the scanner's own pass.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press.

use faraday_codec::qr::{Ecc, Payload};
use faraday_convert::{Press as C, Target};
use faraday_port::event::Input;
use faraday_present::FlowPress;
use faraday_present::Pressed as _;
use faraday_strings::{EN, fill};

use super::backup_copy_scan::hex;
use super::restore_load_wallet::DESCRIPTION;
use super::{KeysPress, Run, has, key_typed_on, keys_press, open_keys_page};
use crate::{AppPress, Press};

/// SeedSigner's SeedQR specification, its Test SeedQRs (`tools/vectors/seedqr/vectors.json`):
/// the 12-word key, its SeedQR's digits and its CompactSeedQR's entropy.
const WORDS: &str = "forum undo fragile fade shy sign arrest garment culture tube off merit";
const DIGITS: &str = "073318950739065415961602009907670428187212261116";
const COMPACT: &str = "5bbd9d71a8ec7990831aff359d426545";

/// Another key of the same vectors, as its SeedQR's digits: another seed's code.
const OTHER_DIGITS: &str = "080301540200062600251559007008931730078802752004";

/// The master fingerprint of [`WORDS`] with no passphrase, worked out outside Faraday (BIP-39's
/// PBKDF2 and BIP-32's master key in Python's standard library, with its own secp256k1).
const FP: &str = "0948d268";

fn on_card(p: FlowPress<faraday_convert::Step, C>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::Convert(p),
    )))
}

/// Touches Convert's own drawn control that sends `p`.
fn press(run: &mut Run, p: C) {
    let press = on_card(FlowPress::Own(p));
    run.scroll_to(&press);
    assert!(has(run, &press), "Convert draws {}", press.kind());
    run.touch(&press);
    run.rest();
}

/// The key typed in on Add a key of a run on the small panel with a camera, and Convert open on
/// its SeedQR's Result.
fn at_the_seedqr() -> Run {
    at_the(Target::SeedQr)
}

/// As [`at_the_seedqr`], on `target`'s Result.
fn at_the(target: Target) -> Run {
    let run = Run::start_cameras(480, 640, 286, &["Camera"]);
    let mut run = key_typed_on(run, WORDS);
    open_keys_page(&mut run, faraday_kernel::Tool::Convert);
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::Convert(FlowPress::Own(C::Key(_))))
    }));
    run.rest();
    press(&mut run, C::To(target.place()));
    run.watch_text();
    run
}

/// Whether `needle` is drawn on Convert's card, the page turned by the wheel up and then down
/// until it is: on the small panel the card is taller than the screen.
fn shows(run: &mut Run, needle: &str) -> bool {
    for dy in [-40, 40] {
        for _ in 0..30 {
            if run.texts().join(" ").contains(needle) {
                return true;
            }
            run.input(Input::Wheel {
                at: faraday_port::values::Point { x: 240, y: 200 },
                dx: 0,
                dy,
            });
            run.rest();
        }
    }
    run.texts().join(" ").contains(needle)
}

/// The Secret out sheet's press named `name`, as drawn.
fn sheet(run: &Run, name: &str) -> Option<Press> {
    run.runtime
        .hits()
        .iter()
        .find(|h| {
            matches!(
                &h.press,
                Press::App(AppPress::Device(faraday_device::Press::Secrets(p)))
                    if format!("{p:?}") == name
            )
        })
        .map(|h| h.press.clone())
}

/// The lock the small panel's More offers, and its sealing where one is asked: the files the
/// Outbox holds, as the lock keeps them for the stick.
fn locked_outbox(run: &mut Run) -> Vec<(String, Vec<u8>)> {
    run.touch(&Press::App(AppPress::More));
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
    kept.outbox
        .iter()
        .map(|(n, b)| (n.as_str().to_owned(), b.expose().to_vec()))
        .collect()
}

/// Invariant: On the device, a SeedQR made by Convert and saved as a file through the Secret out sheet's hold waits in the Outbox as `seedqr-{fingerprint}.png`: a picture whose one code reads back as the SeedQR digits SeedSigner's specification publishes for the key's words, labelled "Seed {fingerprint}" over its word count and that it spends.
/// Regression: Save wrote the bare code, so a printed SeedQR said nothing of whose seed it is or that it spends; or the code in the picture was not the key's SeedQR; or the hold wrote nothing.
/// Owner: app
#[test]
fn a_saved_seedqr_is_the_published_code_labelled_with_its_seed() {
    let mut run = at_the_seedqr();
    press(&mut run, C::Save);
    if let Some(unprotected) = sheet(&run, "Unprotected") {
        run.touch(&unprotected);
        run.rest();
    }
    let hold = sheet(&run, "Hold").expect("the Secret out sheet asks the hold");
    run.hold(&hold);
    run.rest();
    let outbox = locked_outbox(&mut run);
    let name = format!("seedqr-{FP}.png");
    let (_, picture) = outbox
        .iter()
        .find(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("{name} waits in the Outbox: {outbox:?}"));
    let c = faraday_app_test::test_compute();
    let codes = faraday_files::qr_in_png(c, picture).expect("the picture reads");
    assert_eq!(
        codes.as_slice(),
        [DIGITS.as_bytes().to_vec()],
        "one code, the key's published SeedQR"
    );
    // The code drawn from the published digits, labelled as the picture of a seed is.
    let grid = faraday_codec::qr::encode(c, Payload::Numeric(DIGITS.as_bytes()), Ecc::Low)
        .expect("a SeedQR");
    let title = fill(EN.secrets_seed, &[FP]);
    let line = fill(EN.secrets_words_secret, &["12"]);
    let labelled = faraday_organisms::labelled_png(c, &grid, &title, &[&line]);
    assert!(
        labelled.expose()[..] == picture[..],
        "the picture is the code labelled with its seed"
    );
}

/// Presses Check my copy: the scanner comes up over Convert, whose presses are no longer drawn,
/// and the camera runs.
fn check(run: &mut Run) {
    press(run, C::Check);
    assert!(run.fixtures.camera_running(), "the camera's stream runs");
    assert!(
        !run.draws_where(|p| matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Keys(
                KeysPress::Convert(_)
            )))
        )),
        "the scanner stands over Convert: no press changes the result while it reads"
    );
}

/// `code` held before the camera on Check my copy's scanner: it is named on the line as
/// `named`, the camera staying on and the result answering nothing.
fn named_on_the_line(run: &mut Run, code: &[u8], named: &str) {
    run.fixtures.camera_sees_qr(code);
    run.rest();
    let line = fill(EN.read_not_here, &[named]);
    let drawn = run.texts().join(" ");
    assert!(drawn.contains(&line), "{line} in {drawn}");
    assert!(run.fixtures.camera_running(), "the camera stays on");
}

/// `code` held before the camera on Check my copy's scanner: the camera closes and the result
/// says `said`, and none of the other answers.
fn answered(run: &mut Run, code: &[u8], said: &str) {
    run.fixtures.camera_sees_qr(code);
    run.rest();
    assert!(
        !run.fixtures.camera_running(),
        "the camera closed on the code"
    );
    assert!(shows(run, said), "{said} in {:?}", run.texts());
    for other in [
        EN.convert_copy_matches,
        EN.read_another_seed,
        "differs from the seed",
    ] {
        if !said.contains(other) {
            assert!(!shows(run, other), "{other} is not said: {:?}", run.texts());
        }
    }
}

/// Invariant: On the device, Check my copy on a SeedQR result opens the camera under a scanner that stands over Convert; a code that is not a SeedQR (a wallet's descriptor, the same key's CompactSeedQR) is named on the scanner's line with the camera staying on and no answer given; another key's SeedQR closes it and says it is another seed's; the key's SeedQR with one word changed says that word differs; the key's own SeedQR, SeedSigner's published digits, says the copy matches.
/// Regression: Every code read went to the comparison, so a wrong code held up by mistake was answered "Your copy differs" with nothing naming it and the camera off, and a copy with a word wrong or of another seed was said only to differ, where main named each (`convert_copy_scanned`); or any SeedQR read was said to match.
/// Owner: app
#[test]
fn check_my_copy_reads_a_seedqr_by_the_camera_and_names_what_is_not_one() {
    let mut run = at_the_seedqr();
    check(&mut run);
    named_on_the_line(&mut run, DESCRIPTION.as_bytes(), EN.read_wallet);
    named_on_the_line(&mut run, &hex(COMPACT), EN.read_compact_seedqr);
    answered(&mut run, OTHER_DIGITS.as_bytes(), EN.read_another_seed);
    // The third word's number, 0739, drawn as 0740: that word differs.
    let wrong = DIGITS.replacen("0739", "0740", 1);
    check(&mut run);
    answered(
        &mut run,
        wrong.as_bytes(),
        &fill(EN.copy_check_word_differs, &["3"]),
    );
    check(&mut run);
    answered(&mut run, DIGITS.as_bytes(), EN.convert_copy_matches);
}

/// Invariant: On the device, Check my copy on a CompactSeedQR result takes the key's CompactSeedQR, its published entropy read as bytes, and says the copy matches; the same key's SeedQR held up is named on the scanner's line with the camera staying on.
/// Regression: A CompactSeedQR's entropy, seldom text, was read as lossy text and never matched; or the other SeedQR form went to the comparison and was said to differ with nothing naming it.
/// Owner: app
#[test]
fn check_my_copy_of_a_compact_seedqr_takes_its_bytes_and_names_the_other_form() {
    let mut run = at_the(Target::CompactSeedQr);
    check(&mut run);
    named_on_the_line(&mut run, DIGITS.as_bytes(), EN.read_seedqr);
    answered(&mut run, &hex(COMPACT), EN.convert_copy_matches);
}
