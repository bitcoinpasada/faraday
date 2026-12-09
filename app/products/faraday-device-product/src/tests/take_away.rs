//! The take-away of the Krux code tool and of Silent payments, by presses alone: the files a
//! flow made in the Outbox as ticked rows, Write to stick through the visit, and the flow's next
//! step starting it again (`docs/WORKSPACE.md` §15).

use faraday_fixture_adapters::Scripted;
use faraday_krux::{Press as KruxPress, Slot};
use faraday_pass_field::{Press as PassPress, Which};
use faraday_port::event::{Input, Key};
use faraday_present::{FlowPress, Pressed as _};
use faraday_strings::{EN, fill};

use super::silent::own as silent;
use super::{KeysPress, Kit, ORDINARY, Run, key_typed_on, open_keys_page, shows};
use crate::{AppPress, Press};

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

fn stick() -> faraday_port::storage::StickId {
    faraday_port::storage::StickId(faraday_text::Text::of("stick"))
}

/// The line a file's row carries while no stick is in.
fn waiting() -> String {
    fill(EN.files_waiting_medium, &[EN.medium_a_stick_inline])
}

/// Text typed into the box of a passphrase field of the Krux tool.
fn typed_into(run: &mut Run, slot: Slot, which: Which, text: &str) {
    run.touch_where(krux(
        |k| matches!(k, KruxPress::Pass(s, PassPress::Box(w)) if *s == slot && *w == which),
    ));
    for c in text.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
}

/// A kit holding one empty stick, named `stick`, for `test`.
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
fn kit_of(test: &str) -> Kit {
    let dir =
        std::env::temp_dir().join(format!("device-product-take-{test}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("stick")).expect("the kit folder");
    Kit(dir)
}

/// The device on the small panel with the kit's stick pulled out again (a field takes no key
/// while one is in), the ink recorded.
fn without_the_stick(kit: &Kit) -> Run {
    without_the_stick_at(kit, (480, 640, 286))
}

/// The same on a display of this width, height and dpi.
fn without_the_stick_at(kit: &Kit, (width, height, dpi): (u16, u16, u16)) -> Run {
    let mut run = Run::start_kit(&kit.0, width, height, dpi);
    run.fixtures.input(&[Scripted::Stick(stick(), false)]);
    run.rest();
    run.watch_text();
    run
}

/// The Krux tool on the small panel with a code of a typed text made under a passphrase, and the
/// tool on its Code step.
fn at_the_code(test: &str) -> (Run, Kit) {
    at_the_code_at(test, (480, 640, 286))
}

/// The same on a display of this size.
fn at_the_code_at(test: &str, size: (u16, u16, u16)) -> (Run, Kit) {
    let kit = kit_of(test);
    let mut run = without_the_stick_at(&kit, size);
    open_keys_page(&mut run, faraday_kernel::Tool::KruxCode);
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
    typed_into(&mut run, Slot::Text, Which::First, "a note to keep");
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
    typed_into(&mut run, Slot::Make, Which::First, "krux test");
    typed_into(&mut run, Slot::Make, Which::Again, "krux test");
    run.fixtures.randomness([7; 32]);
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    for _ in 0..20 {
        run.rest();
        if run.draws_where(krux(|k| *k == KruxPress::CopyByHand)) {
            break;
        }
    }
    (run, kit)
}

/// Invariant: When the Krux tool has made a code, the take-away stands with the code's files as rows that wait for a stick, Write to stick dimmed, and Make another code; Make another code starts the tool again at its first step.
/// Regression: The tool ended with its own buttons only, so the files it made had no row and no Write, or Make another code did not reset the tool.
/// Owner: app
#[test]
fn the_krux_tool_ends_with_its_files_and_a_next_step() {
    let (mut run, _kit) = at_the_code("rows");
    // The take-away stands under the card on the small panel: scrolled to as a person does.
    run.scroll_where(krux(|k| *k == KruxPress::Another));
    assert!(
        shows(&run, EN.take_away_head),
        "the take-away: {:?}",
        run.texts()
    );
    assert!(shows(&run, &waiting()), "files wait: {:?}", run.texts());
    assert!(shows(&run, EN.take_away_kind_picture));
    assert!(shows(&run, EN.kind_name_krux_code));
    assert!(shows(
        &run,
        &fill(EN.take_away_write, &[EN.medium_stick_inline])
    ));
    assert!(!run.draws_where(krux(|k| *k == KruxPress::Write)));
    run.touch_where(krux(|k| *k == KruxPress::Another));
    run.rest();
    assert!(!shows(&run, EN.take_away_head));
    assert!(
        run.draws_where(krux(|k| matches!(k, KruxPress::File(_)))) || shows(&run, EN.kef_tool_read),
        "the tool is on its first step again: {:?}",
        run.texts()
    );
}

/// The Lock sheet a stick put in raises over an unclean process, put away by its Cancel.
fn put_away_the_lock_sheet(run: &mut Run) {
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Power(
                faraday_power::Press::Away
            )))
        )
    });
    run.rest();
}

/// The next process, started from what the lock kept, with the kit's stick in, the ink record on.
fn after_the_lock(run: &Run, kit: &Kit) -> Run {
    let kept = run.fixtures.kept().expect("the lock kept the carry");
    let again = |files: &faraday_port::storage::Files| -> faraday_port::storage::Files {
        files
            .iter()
            .map(|(name, bytes)| {
                (
                    name.clone(),
                    faraday_port::bytes::Bytes::new(bytes.expose().clone()),
                )
            })
            .collect()
    };
    let mut fixtures = faraday_fixture_adapters::Fixtures::device(&kit.0);
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: again(&kept.inbox),
        outbox: again(&kept.outbox),
        kept: again(&kept.kept),
    });
    let mut next = Run {
        runtime: faraday_runtime::Runtime::new(
            crate::Device,
            std::sync::Arc::new(super::NoWake),
            faraday_runtime::Workers::Inline,
        ),
        fixtures,
        last: Vec::new(),
        size: (480, 640),
    };
    next.settle();
    next.watch_text();
    next
}

/// Invariant: On a wide window the take-away is on screen with no scrolling, its Make another code pressable, and the press starts the tool again.
/// Regression: The take-away stood only under the card, below the fold, or its next step did nothing on a wide window.
/// Owner: app
#[test]
fn the_take_away_stands_in_the_pane_on_a_wide_window() {
    let (mut run, _kit) = at_the_code_at("wide", (1366, 768, 96));
    assert!(
        shows(&run, EN.take_away_head),
        "the pane holds it with no scrolling: {:?}",
        run.texts()
    );
    assert!(run.draws_where(krux(|k| *k == KruxPress::Another)));
    run.touch_where(krux(|k| *k == KruxPress::Another));
    run.rest();
    assert!(!shows(&run, EN.take_away_head));
}

/// Invariant: With a stick in, the Krux tool's take-away offers Write to stick, which asks to lock first (the tool holds what was typed), naming both files; the Lock writes the picture and the file to the stick in the next process.
/// Regression: Write sent the files to a visit that ticked nothing, so it wrote nothing and said nothing, or the take-away vanished when the stick came and Write could not be pressed.
/// Owner: app
#[test]
fn the_krux_tools_write_puts_both_files_on_the_stick_through_the_lock() {
    let (mut run, kit) = at_the_code("write");
    run.fixtures.input(&[Scripted::Stick(stick(), true)]);
    run.rest();
    put_away_the_lock_sheet(&mut run);
    run.scroll_where(krux(|k| *k == KruxPress::Write));
    assert!(
        run.draws_where(krux(|k| *k == KruxPress::Write)),
        "the stick's arrival did not take the take-away away: {:?}",
        run.texts()
    );
    run.touch_where(krux(|k| *k == KruxPress::Write));
    run.rest();
    assert_eq!(
        run.sheets(),
        1,
        "the sheet asks to lock first: {:?}",
        run.texts()
    );
    let names: Vec<String> = run
        .texts()
        .iter()
        .filter(|t| t.contains("krux-v20-"))
        .cloned()
        .collect();
    assert!(
        !names.is_empty(),
        "the sheet names the files: {:?}",
        run.texts()
    );
    run.touch_where(|p| p.kind() == "faraday-stick-visit.Lock");
    for _ in 0..10 {
        run.rest();
    }
    let next = after_the_lock(&run, &kit);
    let mut next = next;
    for _ in 0..10 {
        next.rest();
    }
    let written: Vec<String> = next
        .fixtures
        .written()
        .iter()
        .map(|(_, name, _)| name.as_str().to_owned())
        .collect();
    assert!(
        written.iter().any(|n| n.ends_with(".kef")) && written.iter().any(|n| n.ends_with(".png")),
        "both files reached the stick: {written:?}, {:?}",
        next.texts()
    );
}

/// A press of Silent payments' own control that `is`.
fn silent_press(is: impl Fn(&faraday_silent::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Silent(FlowPress::Own(k))
            ))) if is(k)
        )
    }
}

/// Silent payments on the small panel for a loaded key, its record put in the Outbox on the
/// Address card.
fn at_the_record(test: &str) -> (Run, Kit) {
    let kit = kit_of(test);
    let run = without_the_stick(&kit);
    let mut run = key_typed_on(run, ORDINARY);
    run.watch_text();
    open_keys_page(&mut run, faraday_kernel::Tool::Silent);
    run.touch_where(silent_press(|k| matches!(k, faraday_silent::Press::Key(_))));
    run.rest();
    run.touch_where(|p| *p == silent(faraday_silent::Press::Record));
    run.rest();
    (run, kit)
}

/// The same on the flow's last step.
fn at_the_last_step(test: &str) -> (Run, Kit) {
    let (mut run, kit) = at_the_record(test);
    assert!(
        !shows(&run, EN.take_away_head),
        "no take-away on the Address card: {:?}",
        run.texts()
    );
    for _ in 0..2 {
        run.touch_where(|p| p.kind() == "faraday-present.Forward");
        run.rest();
    }
    (run, kit)
}

/// Invariant: When a record was put in the Outbox, Silent payments' last step ends with the take-away: the record's file waiting for a stick, the address and the record as codes to show, Write to stick dimmed and Make another record; Make another record starts the flow again at its key.
/// Regression: The flow ended with its own buttons only, so the record file had no row and no Write, or Make another record left the old key and label standing.
/// Owner: app
#[test]
fn silent_payments_ends_with_its_record_and_a_next_step() {
    let (mut run, _kit) = at_the_last_step("silent-rows");
    // The take-away stands under its head with the record's file waiting, in view before the
    // page is scrolled.
    assert!(shows(&run, EN.take_away_head), "{:?}", run.texts());
    assert!(
        run.texts()
            .iter()
            .any(|t| t.starts_with("silent-") && t.ends_with(".txt")),
        "the record's file has its row: {:?}",
        run.texts()
    );
    assert!(shows(&run, &waiting()), "{:?}", run.texts());
    // The record has its code row beside the address's, above the next step.
    let record_code = silent_press(|k| *k == faraday_silent::Press::RecordCode);
    run.scroll_where(&record_code);
    assert!(run.draws_where(&record_code), "{:?}", run.texts());
    run.scroll_where(silent_press(|k| *k == faraday_silent::Press::Another));
    assert!(shows(&run, EN.show_as_qr));
    assert!(shows(&run, EN.silent_make_another_record));
    assert!(!run.draws_where(silent_press(|k| *k == faraday_silent::Press::Write)));
    run.touch_where(silent_press(|k| *k == faraday_silent::Press::Another));
    run.rest();
    assert!(!shows(&run, EN.take_away_head));
    assert!(
        run.draws_where(silent_press(|k| matches!(k, faraday_silent::Press::Key(_)))),
        "the flow offers its keys again: {:?}",
        run.texts()
    );
}

/// Invariant: A flow whose record was never put in the Outbox ends with no take-away: no file row, no Write and no Make another record.
/// Regression: The take-away stood on a flow that produced nothing.
/// Owner: app
#[test]
fn silent_payments_has_no_take_away_without_a_record() {
    let kit = kit_of("silent-none");
    let run = without_the_stick(&kit);
    let mut run = key_typed_on(run, ORDINARY);
    run.watch_text();
    open_keys_page(&mut run, faraday_kernel::Tool::Silent);
    run.touch_where(silent_press(|k| matches!(k, faraday_silent::Press::Key(_))));
    run.rest();
    for _ in 0..2 {
        run.touch_where(|p| p.kind() == "faraday-present.Forward");
        run.rest();
    }
    assert!(!shows(&run, EN.take_away_head), "{:?}", run.texts());
    assert!(!run.draws_where(silent_press(|k| *k == faraday_silent::Press::Another)));
}

/// Invariant: With a stick in, Silent payments' Write to stick asks to lock first, naming the record's file; the Lock writes it to the stick in the next process.
/// Regression: Write sent the file to a visit that ticked nothing, so it wrote nothing and said nothing.
/// Owner: app
#[test]
fn silent_payments_write_puts_the_record_on_the_stick_through_the_lock() {
    let (mut run, kit) = at_the_last_step("silent-write");
    run.fixtures.input(&[Scripted::Stick(stick(), true)]);
    run.rest();
    put_away_the_lock_sheet(&mut run);
    run.scroll_where(silent_press(|k| *k == faraday_silent::Press::Write));
    run.touch_where(silent_press(|k| *k == faraday_silent::Press::Write));
    run.rest();
    assert_eq!(
        run.sheets(),
        1,
        "the sheet asks to lock first: {:?}",
        run.texts()
    );
    assert!(
        run.texts().iter().any(|t| t.contains("silent-")),
        "the sheet names the file: {:?}",
        run.texts()
    );
    run.touch_where(|p| p.kind() == "faraday-stick-visit.Lock");
    for _ in 0..10 {
        run.rest();
    }
    let mut next = after_the_lock(&run, &kit);
    for _ in 0..10 {
        next.rest();
    }
    assert!(
        next.fixtures
            .written()
            .iter()
            .any(|(_, name, _)| name.as_str().starts_with("silent-")),
        "the record reached the stick: {:?}",
        next.texts()
    );
}
