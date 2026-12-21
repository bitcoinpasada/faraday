//! A Krux code opened on the device, by presses alone: what it held goes where `docs/KEF.md` §6
//! says. A seed goes to the seed sheet with the code's id; a note offers its uses.

use faraday_fixture_adapters::Scripted;
use faraday_krux::{Press as KruxPress, Slot};
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;
use faraday_strings::{EN, fill};

use super::{KeysPress, Kit, Run, open_keys_page};
use crate::{AppPress, Page, Press};

/// The passphrase every code here is sealed under.
const PASSPHRASE: &str = "krux test";

/// A seed's 16 bytes of entropy that are not text: control characters.
const ENTROPY: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];

/// A Krux code of `plain` under [`PASSPHRASE`] with `id` in its header.
fn code(plain: &[u8], id: &str) -> Vec<u8> {
    faraday_testkit::krux_code(plain, PASSPHRASE, id.as_bytes()).expect("the code is sealed")
}

/// The device on the small panel with these Krux codes brought into the Inbox from a stick (a
/// visit's Copy, the stick then pulled), at the Krux tool's Read step, the ink recorded. The kit
/// holds the stick's folder until the test ends.
fn at_krux(test: &str, codes: &[(&str, Vec<u8>)]) -> (Run, Kit) {
    at_krux_on(test, codes, (480, 640, 286))
}

/// [`at_krux`] on a window of `size`.
pub(super) fn at_krux_on(
    test: &str,
    codes: &[(&str, Vec<u8>)],
    size: (u16, u16, u16),
) -> (Run, Kit) {
    let (mut run, kit) = in_the_inbox(test, codes, size);
    open_keys_page(&mut run, faraday_kernel::Tool::KruxCode);
    run.watch_text();
    (run, kit)
}

/// The device on a window of this size with these files brought into the Inbox from a stick, the
/// stick then pulled, on Files.
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
pub(super) fn in_the_inbox(
    test: &str,
    codes: &[(&str, Vec<u8>)],
    (width, height, dpi): (u16, u16, u16),
) -> (Run, Kit) {
    let dir =
        std::env::temp_dir().join(format!("device-product-krux-{test}-{}", std::process::id()));
    let stick = dir.join("stick");
    std::fs::create_dir_all(&stick).expect("the kit folder");
    for (name, bytes) in codes {
        std::fs::write(stick.join(name), bytes).expect("the code's file");
    }
    let kit = Kit(dir);
    let mut run = Run::start_kit(&kit.0, width, height, dpi);
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::FILES,
    ))));
    run.rest();
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Files(
                faraday_files_area::Press::StickVisit(faraday_stick_visit::Press::Copy)
            )))
        )
    });
    run.rest();
    run.fixtures.input(&[Scripted::Stick(
        faraday_port::storage::StickId(faraday_text::Text::of("stick")),
        false,
    )]);
    run.rest();
    (run, kit)
}

/// A press of the Krux tool's own control that `is`.
fn krux(is: impl Fn(&KruxPress) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Keys(KeysPress::Krux(
                FlowPress::Own(k)
            )))) if is(k)
        )
    }
}

/// A press of the seed sheet that `is`.
fn seed_sheet(is: impl Fn(&faraday_seeds::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Seeds(s)
            ))) if is(s)
        )
    }
}

/// The Inbox's code at `n` read, its passphrase typed, and Open pressed: the `n`th file the Read
/// step's pick draws, whose row names it by its id.
fn open(run: &mut Run, n: usize) {
    let mut ids: Vec<faraday_kernel::FileId> = Vec::new();
    for h in run.runtime.hits() {
        if let Press::App(AppPress::Device(faraday_device::Press::Keys(KeysPress::Krux(
            FlowPress::Own(KruxPress::File(id)),
        )))) = &h.press
            && !ids.contains(id)
        {
            ids.push(*id);
        }
    }
    let id = *ids.get(n).expect("the pick draws the code's row");
    run.touch_where(krux(|k| *k == KruxPress::File(id)));
    run.rest();
    run.touch_where(krux(|k| {
        matches!(
            k,
            KruxPress::Pass(Slot::Read, faraday_pass_field::Press::Box(_))
        )
    }));
    for c in PASSPHRASE.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.touch_where(krux(|k| *k == KruxPress::Open));
    run.rest();
}

fn shows(run: &Run, text: &str) -> bool {
    run.texts().iter().any(|t| t == text)
}

/// Invariant: A Krux code that holds a seed's entropy opens the seed sheet, titled for a CompactSeedQR, with the code's id beside the fingerprint, and the read ends without saying it was not taken; the sheet's Cancel leaves the person on the Krux tool's read, ready for another code.
/// Regression: The entropy is dropped with "What the code held is not taken here", the sheet has no id line, or Cancel leaves the Krux page.
/// Owner: app
#[test]
fn a_krux_code_of_a_seed_opens_the_seed_sheet() {
    let (mut run, _kit) = at_krux("seed", &[("seed.kef", code(&ENTROPY, "00000000"))]);
    let page = run.page();
    open(&mut run, 0);
    assert!(
        shows(&run, EN.seed_read_compact_read),
        "the seed sheet is up: {:?}",
        run.texts()
    );
    assert!(shows(&run, &fill(EN.kef_id_differs, &["00000000"])));
    assert!(!super::krux_contents::says_not_taken(&run.texts()));
    run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::Cancel));
    run.rest();
    assert!(!run.draws_where(seed_sheet(|_| true)), "the sheet is gone");
    assert_eq!(run.page(), page, "the person stays on the Krux tool");
    assert!(
        run.draws_where(krux(|k| matches!(k, KruxPress::File(_)))),
        "the read ended: the code is offered again"
    );
}

/// Invariant: A note of exactly 16 bytes offers Read as a seed beside Use as a passphrase, and Read as a seed sends those bytes to the seed sheet with the code's id; a note of another length offers only Use as a passphrase.
/// Regression: A real seed that happens to read as text is shown as a garbled note with no way to load it, or every note offers Read as a seed (main 765c9e129).
/// Owner: app
#[test]
fn a_note_of_sixteen_bytes_may_be_read_as_a_seed() {
    let (mut run, _kit) = at_krux(
        "note",
        &[
            ("a-sixteen.kef", code(b"sixteen bytes ok", "an id")),
            ("b-seventeen.kef", code(b"seventeen bytes!!", "an id")),
        ],
    );
    open(&mut run, 0);
    assert!(run.draws_where(krux(|k| *k == KruxPress::UsePassphrase)));
    run.touch_where(krux(|k| *k == KruxPress::ReadAsSeed));
    run.rest();
    assert!(
        shows(&run, EN.seed_read_compact_read),
        "the seed sheet is up: {:?}",
        run.texts()
    );
    assert!(shows(&run, &fill(EN.kef_id_line, &["an id"])));
    run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::Cancel));
    run.rest();
    open(&mut run, 1);
    assert!(run.draws_where(krux(|k| *k == KruxPress::UsePassphrase)));
    assert!(!run.draws_where(krux(|k| *k == KruxPress::ReadAsSeed)));
}

/// Invariant: A note of exactly 32 bytes offers Read as a seed beside Use as a passphrase, and Read as a seed sends those bytes to the seed sheet with the code's id.
/// Regression: A note of 16 or 32 bytes that is a seed's entropy offers no way to load it, so a 24-word seed's code can only be used as a passphrase (main 765c9e129).
/// Owner: app
#[test]
fn a_note_of_thirty_two_bytes_may_be_read_as_a_seed() {
    let (mut run, _kit) = at_krux(
        "note32",
        &[(
            "a-thirty-two.kef",
            code(b"0123456789abcdef0123456789abcdef", "an id"),
        )],
    );
    open(&mut run, 0);
    assert!(run.draws_where(krux(|k| *k == KruxPress::UsePassphrase)));
    assert!(run.draws_where(krux(|k| *k == KruxPress::ReadAsSeed)));
    run.touch_where(krux(|k| *k == KruxPress::ReadAsSeed));
    run.rest();
    assert!(
        shows(&run, &fill(EN.kef_id_line, &["an id"])),
        "the seed sheet is up with the code's id: {:?}",
        run.texts()
    );
}

/// Invariant: A note's Use as a passphrase ends the read and fills the next seed's passphrase fields: the seed sheet opens with them shown, and Use with this passphrase closes it with no typing.
/// Regression: The note is dropped, or the next seed sheet opens with empty fields and asks for the passphrase again.
/// Owner: app
#[test]
fn a_note_used_as_a_passphrase_fills_the_next_seed_sheet() {
    let (mut run, _kit) = at_krux(
        "carry",
        &[
            ("a-note.kef", code(b"my passphrase", "an id")),
            ("b-seed.kef", code(&ENTROPY, "an id")),
        ],
    );
    open(&mut run, 0);
    run.touch_where(krux(|k| *k == KruxPress::UsePassphrase));
    run.rest();
    assert!(
        !run.draws_where(krux(|k| *k == KruxPress::UsePassphrase)),
        "the note is no longer shown"
    );
    open(&mut run, 1);
    assert!(run.draws_where(seed_sheet(|s| *s == faraday_seeds::Press::WithPass)));
    assert!(!run.draws_where(seed_sheet(|s| *s == faraday_seeds::Press::AddPass)));
    run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::WithPass));
    run.rest();
    assert!(
        !run.draws_where(seed_sheet(|_| true)),
        "the carried passphrase was in both fields: {:?}",
        run.texts()
    );
}

/// A PSBT of an unsigned payment, as its base64 text (`tools/vectors/psbt/`): a public code.
const PSBT: &str = include_str!("../../../../../tools/vectors/psbt/bump-core-original.psbt");

/// On a laptop's window (its rail draws Scan), a note and a seed's code in the Inbox, the note
/// opened and its Use as a passphrase pressed: the passphrase is carried to the next seed's fields.
fn carrying(test: &str) -> (Run, Kit) {
    let (mut run, kit) = at_krux_on(
        test,
        &[
            ("a-note.kef", code(b"my passphrase", "an id")),
            ("b-seed.kef", code(&ENTROPY, "an id")),
            ("c-public.kef", code(PSBT.trim().as_bytes(), "an id")),
        ],
        (1280, 800, 96),
    );
    open(&mut run, 0);
    run.touch_where(krux(|k| *k == KruxPress::UsePassphrase));
    run.rest();
    (run, kit)
}

/// The seed's code opened on the Krux tool: its sheet asks for the passphrase afresh, Add a
/// passphrase drawn and Use with this passphrase not.
fn the_seed_sheet_asks_afresh(run: &mut Run) {
    open_keys_page(run, faraday_kernel::Tool::KruxCode);
    open(run, 1);
    assert!(
        run.draws_where(seed_sheet(|s| *s == faraday_seeds::Press::AddPass)),
        "the seed sheet asks for a passphrase: {:?}",
        run.texts()
    );
    assert!(
        !run.draws_where(seed_sheet(|s| *s == faraday_seeds::Press::WithPass)),
        "nothing carried fills its fields"
    );
}

/// Invariant: A note used as a passphrase is forgotten once a stick is put in: after the stick is put in and pulled, the next seed's sheet asks for its passphrase with empty fields.
/// Regression: A stick plugged in and pulled left the carried passphrase held, and it filled the next, unrelated seed read (main e867840c5).
/// Owner: app
#[test]
fn a_stick_put_in_forgets_a_note_carried_as_a_passphrase() {
    let (mut run, _kit) = carrying("carry-stick");
    let stick = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
    for put_in in [true, false] {
        run.fixtures
            .input(&[Scripted::Stick(stick.clone(), put_in)]);
        run.settle();
        run.rest();
        let away = Press::App(AppPress::Device(faraday_device::Press::Power(
            faraday_power::Press::Away,
        )));
        if run.draws_where(|p| *p == away) {
            run.touch(&away);
            run.rest();
        }
    }
    the_seed_sheet_asks_afresh(&mut run);
}

/// Invariant: A note used as a passphrase is forgotten once a scan reads something that is no seed and no Krux code (a PSBT on Home's Scan): the next seed's sheet asks for its passphrase with empty fields.
/// Regression: A carried passphrase outlived scans of other codes and filled the passphrase of the next, unrelated seed read (main e867840c5).
/// Owner: app
#[test]
fn a_scan_of_another_code_forgets_a_note_carried_as_a_passphrase() {
    let (mut run, _kit) = carrying("carry-scan");
    run.fixtures.camera(&["Camera"]);
    run.settle();
    run.touch(&super::home_scan::open_scan());
    run.rest();
    assert!(run.fixtures.camera_running(), "Home's Scan is on");
    run.fixtures.camera_code(PSBT.trim().as_bytes());
    run.settle();
    run.rest();
    assert!(!run.fixtures.camera_running(), "the PSBT ended the scan");
    the_seed_sheet_asks_afresh(&mut run);
}

/// Invariant: A note used as a passphrase is forgotten once a Krux code that holds something public (a PSBT) is opened on the Krux tool: the next seed's sheet asks for its passphrase with empty fields.
/// Regression: Only a scan's read forgot the note, so a public code opened from Files left it held for the next, unrelated seed read (main e867840c5).
/// Owner: app
#[test]
fn a_public_krux_code_opened_forgets_a_note_carried_as_a_passphrase() {
    let (mut run, _kit) = carrying("carry-public");
    open_keys_page(&mut run, faraday_kernel::Tool::KruxCode);
    open(&mut run, 2);
    the_seed_sheet_asks_afresh(&mut run);
}

/// Invariant: An address a Krux code held, opened by the Krux codes tool's own read, is named on the tool as not taken, the address not shown, and the person stays on the tool.
/// Regression: The tool's read ended on nothing said, or drew the address (main's `kef_road_after_seed` handed it on; next has no place for it).
/// Owner: app
#[test]
fn an_address_the_tools_read_opened_is_named_not_taken() {
    use super::spend_backup::ADDRESS;
    let (mut run, _kit) = at_krux(
        "address",
        &[("address.kef", code(ADDRESS.as_bytes(), "addr"))],
    );
    let page = run.page();
    open(&mut run, 0);
    let line = super::krux_contents::not_taken(EN.read_address);
    assert!(shows(&run, &line), "{:?}", run.texts());
    assert!(!run.texts().iter().any(|t| t.contains(ADDRESS)));
    assert_eq!(run.page(), page, "the person stays on the Krux tool");
}
