//! A held pointer's or touchscreen's presses, as the adapter tells them (F202): the root places
//! each on the controls the last frame drew, and only a press on its own target, drawn, counts
//! towards letting it in.

use faraday_port::Order;
use faraday_port::devices::InputId;
use faraday_port::event::{DevicesFact as F, Input, Key};
use faraday_port::values::Point;
use faraday_strings::{EN, fill};

use super::{Run, at_seed_type, device_fact, keys_of, shows};
use crate::{AppPress, Press};

/// The session's fixed randomness in these runs.
const RANDOM: [u8; 32] = [7; 32];

/// A wide display.
const WIDE: (u16, u16, u16) = (1280, 720, 160);

impl Run {
    /// The device's runtime on a `width` by `height` display at `dpi`, the session's randomness
    /// given from the start.
    fn start_random(width: u16, height: u16, dpi: u16) -> Run {
        let mut fixtures = faraday_fixture_adapters::Fixtures::device(std::path::Path::new(""));
        fixtures.display_of(width, height, dpi);
        fixtures.randomness(RANDOM);
        let _runtime = faraday_runtime::Runtime::new(
            crate::Device,
            std::sync::Arc::new(super::NoWake),
            faraday_runtime::Workers::Inline,
        );
        Run::start_with(fixtures, width, height)
    }

    /// The centre of the top layer's drawn control whose press `is`, if it is drawn.
    fn centre_of(&self, is: impl Fn(&faraday_devices::Press) -> bool) -> Option<Point> {
        let top = self.runtime.hits().iter().map(|h| h.layer).max()?;
        let hit = self.runtime.hits().iter().find(|h| {
            h.layer == top
                && matches!(
                    &h.press,
                    Press::App(AppPress::Device(faraday_device::Press::Devices(p))) if is(p)
                )
        })?;
        Some(Point {
            x: hit.rect.x + hit.rect.w / 2,
            y: hit.rect.y + hit.rect.h / 2,
        })
    }

    /// Where held device `id`'s target is drawn.
    fn target_of(&self, id: u32) -> Option<Point> {
        self.centre_of(|p| matches!(p, faraday_devices::Press::Target { id: t, .. } if *t == id))
    }

    /// Held device `id` presses at `at`.
    fn held_press(&mut self, id: u32, at: Point) {
        device_fact(
            self,
            F::Tapped {
                id: InputId(id),
                at,
            },
        );
        self.rest();
    }

    /// What the adapter was told of held device `id`: `Some(true)` let in, `Some(false)` kept
    /// out, `None` nothing yet.
    fn decided(&self, id: u32) -> Option<bool> {
        self.fixtures.orders().iter().find_map(|o| match o {
            Order::DecideInput { id: i, believed } if i.0 == id => Some(*believed),
            _ => None,
        })
    }
}

/// A held device of the kinds given, announced and used, its New input sheet up.
fn held(run: &mut Run, id: u32, (pointer, touch): (bool, bool)) {
    device_fact(
        run,
        F::NewInput {
            id: InputId(id),
            name: faraday_text::Text::of("Held"),
            keyboard: false,
            pointer,
            touch,
        },
    );
    device_fact(run, F::Used { id: InputId(id) });
    run.rest();
    assert_eq!(run.sheets(), 1, "the New input sheet is up");
}

/// Nothing trusted points: a held pointer is let in by targets.
fn alone(run: &mut Run) {
    device_fact(
        run,
        F::Trust {
            pointer: false,
            keyboard: false,
        },
    );
}

/// A place on the New input sheet's layer with no control: the screen's top left corner, in the
/// whole-window sheet's padding.
const BESIDE: Point = Point { x: 2, y: 2 };

fn tries_left(n: usize) -> String {
    fill(EN.new_input_tries_left, &[&n.to_string()])
}

/// Presses held device `id`'s target, as drawn, until it is let in or no target is drawn; how
/// many it pressed.
fn press_targets(run: &mut Run, id: u32) -> usize {
    let mut pressed = 0;
    while let Some(at) = run.target_of(id) {
        run.held_press(id, at);
        pressed += 1;
        assert!(pressed <= faraday_devices::TARGETS_MAX, "a target too many");
    }
    pressed
}

/// Invariant: Before the session's randomness has come there is no target, and a held pointer's presses anywhere count for nothing.
/// Regression: A press beside counted while no target was drawn, so a device was kept out for missing what it could not see.
/// Owner: app
#[test]
fn before_the_randomness_a_press_beside_counts_nothing() {
    let mut run = Run::start_at(WIDE.0, WIDE.1, WIDE.2);
    alone(&mut run);
    run.watch_text();
    held(&mut run, 7, (true, false));
    assert_eq!(run.target_of(7), None);
    for _ in 0..faraday_devices::TAP_TRIES {
        run.held_press(7, BESIDE);
    }
    assert_eq!(run.decided(7), None);
    assert_eq!(run.sheets(), 1);
    assert!(!run.texts().contains(&tries_left(2)), "{:?}", run.texts());
}

/// Invariant: On the small panel a new touchscreen's sheet, and a new pointer's while nothing trusted points, is the whole window with room for a target: each is let in by pressing its targets where they are drawn, and a press beside first takes a try.
/// Regression: The sheet was a dialog whose room was worked out from the display's pixels, so on the Pi's panel no target was drawn and a touchscreen could never be let in.
/// Owner: app
#[test]
fn on_the_small_panel_a_touchscreen_and_a_lone_pointer_are_let_in_by_their_targets() {
    let mut run = Run::start_random(480, 640, 286);
    run.watch_text();
    held(&mut run, 8, (false, true));
    assert!(
        run.texts().iter().any(|t| t == EN.new_input_tap_target),
        "{:?}",
        run.texts()
    );
    run.held_press(8, BESIDE);
    assert!(run.texts().contains(&tries_left(2)), "{:?}", run.texts());
    assert!(press_targets(&mut run, 8) > 1);
    assert_eq!(run.decided(8), Some(true));
    alone(&mut run);
    held(&mut run, 7, (true, false));
    assert!(
        run.texts().iter().any(|t| t == EN.new_input_press_target),
        "{:?}",
        run.texts()
    );
    assert!(press_targets(&mut run, 7) > 1);
    assert_eq!(run.decided(7), Some(true));
}

/// Invariant: Where a held device's target block is not wholly on show (a name long enough to push it below the window), no target is drawn, no line says which target to press, and presses beside count for nothing; once it is scrolled into view the target is drawn under its lines and lets the device in.
/// Regression: The sheet said "Target 1 of N" with no target drawn, or counted presses beside a target nobody could see.
/// Owner: app
#[test]
fn on_the_small_panel_a_target_out_of_view_is_not_offered() {
    let mut run = Run::start_random(480, 640, 286);
    run.watch_text();
    let name = "Long name ".repeat(60);
    device_fact(
        &mut run,
        F::NewInput {
            id: InputId(8),
            name: faraday_text::Text::of(name.trim_end()),
            keyboard: false,
            pointer: false,
            touch: true,
        },
    );
    device_fact(&mut run, F::Used { id: InputId(8) });
    run.rest();
    assert_eq!(run.sheets(), 1, "the New input sheet is up");
    let step = fill(EN.new_input_target_step, &["1", ""]);
    let says_step = |run: &Run| run.texts().iter().any(|t| t.starts_with(step.trim_end()));
    assert_eq!(run.target_of(8), None);
    assert!(!says_step(&run), "{:?}", run.texts());
    assert!(
        !run.texts().iter().any(|t| t == EN.new_input_tap_target),
        "{:?}",
        run.texts()
    );
    for _ in 0..faraday_devices::TAP_TRIES {
        run.held_press(8, Point { x: 240, y: 320 });
    }
    assert_eq!(run.decided(8), None);
    assert!(!run.texts().contains(&tries_left(2)), "{:?}", run.texts());
    run.scroll_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Devices(
                faraday_devices::Press::Target { id: 8, .. }
            )))
        )
    });
    assert!(
        run.target_of(8).is_some(),
        "scrolled into view, the target is drawn"
    );
    assert!(says_step(&run), "{:?}", run.texts());
    assert!(press_targets(&mut run, 8) > 0);
    assert_eq!(run.decided(8), Some(true));
}

/// Invariant: A held device that presses its own Ignore this device is kept out at once, not counted a try lost.
/// Regression: The held device's Ignore was taken as a press beside, so the device stayed with a try lost, or it was not taken at all.
/// Owner: app
#[test]
fn a_held_press_on_ignore_keeps_it_out() {
    let mut run = Run::start_random(WIDE.0, WIDE.1, WIDE.2);
    alone(&mut run);
    held(&mut run, 7, (true, false));
    let ignore = run
        .centre_of(|p| *p == faraday_devices::Press::Ignore(7))
        .expect("Ignore this device is drawn");
    run.held_press(7, ignore);
    assert_eq!(run.decided(7), Some(false));
    assert_eq!(run.sheets(), 0);
}

/// Invariant: With a trusted pointer, a held pointer pressing its own Use this pointer stays held: only a trusted press lets it in.
/// Regression: The root passed on what a held press landed on, so a pointer let itself in by its own Use.
/// Owner: app
#[test]
fn a_held_pointer_pressing_its_own_use_stays_held() {
    let mut run = Run::start_random(WIDE.0, WIDE.1, WIDE.2);
    device_fact(
        &mut run,
        F::Trust {
            pointer: true,
            keyboard: true,
        },
    );
    held(&mut run, 7, (true, false));
    let use_it = run
        .centre_of(|p| *p == faraday_devices::Press::Use(7))
        .expect("Use this pointer is drawn");
    for _ in 0..faraday_devices::TAP_TRIES {
        run.held_press(7, use_it);
    }
    assert_eq!(run.decided(7), None);
    assert_eq!(run.sheets(), 1);
}

/// Invariant: A trusted press on a held device's target lets it in at once.
/// Regression: The target pressed by a trusted device did nothing, or counted one target of many.
/// Owner: app
#[test]
fn a_trusted_press_on_the_target_lets_the_device_in() {
    let mut run = Run::start_random(WIDE.0, WIDE.1, WIDE.2);
    held(&mut run, 8, (false, true));
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Devices(
                faraday_devices::Press::Target { id: 8, .. }
            )))
        )
    });
    assert_eq!(run.decided(8), Some(true));
    assert_eq!(run.sheets(), 0);
}

/// Invariant: A held device's press on the list of what was plugged in at start, drawn over its sheet, does not close the list (F218) and is a press beside.
/// Regression: The root passed on what a held press landed on, so a held device closed the list a person had not read.
/// Owner: app
#[test]
fn a_held_press_on_the_start_up_lists_x_leaves_it() {
    let mut run = Run::start_random(WIDE.0, WIDE.1, WIDE.2);
    alone(&mut run);
    run.watch_text();
    held(&mut run, 7, (true, false));
    super::boot_told(&mut run);
    assert!(super::boot_list_drawn(&run), "{:?}", run.texts());
    let x = run
        .centre_of(|p| *p == faraday_devices::Press::CloseBootList)
        .expect("the list's × is drawn");
    run.held_press(7, x);
    assert!(super::boot_list_drawn(&run), "{:?}", run.texts());
}

/// Invariant: In the process after an idle lock, a held mouse used while the Locked sheet shows gets its New input sheet on top, its targets let it in, and the Locked sheet is then back.
/// Regression: The held device's sheet came up under the lock notice, so with no trusted pointer nothing could answer either until the power went (main 353f52397).
/// Owner: app
#[test]
fn a_held_pointer_used_under_the_lock_notice_is_let_in_over_it() {
    let mut run = super::key_typed_on(Run::start_random(WIDE.0, WIDE.1, WIDE.2), super::ORDINARY);
    for _ in 0..90 {
        if run.fixtures.kept().is_some() {
            break;
        }
        run.fixtures.advance(60_000);
        run.settle();
    }
    let mut run = super::lock_truth::after_the_lock_at(&run, Some(RANDOM), WIDE);
    run.rest();
    let notice = |run: &Run| run.texts().iter().any(|t| t == EN.locked_locked);
    assert!(notice(&run), "the notice is up: {:?}", run.texts());
    alone(&mut run);
    device_fact(
        &mut run,
        F::NewInput {
            id: InputId(7),
            name: faraday_text::Text::of("Held"),
            keyboard: false,
            pointer: true,
            touch: false,
        },
    );
    device_fact(&mut run, F::Used { id: InputId(7) });
    run.rest();
    assert!(
        press_targets(&mut run, 7) > 0,
        "its targets are drawn on top"
    );
    assert_eq!(run.decided(7), Some(true));
    assert_eq!(run.sheets(), 1);
    assert!(notice(&run), "the notice is back: {:?}", run.texts());
}

/// Invariant: Under the Lock sheet a held device's presses count for nothing; once the Lock sheet goes, a press beside counts.
/// Regression: A held press under another sheet was counted against the device, which could not see its target.
/// Owner: app
#[test]
fn under_the_lock_sheet_a_held_press_counts_nothing() {
    let mut run = Run::start_random(WIDE.0, WIDE.1, WIDE.2);
    alone(&mut run);
    run.watch_text();
    // The rail's Settings, then the Testnet row: a mode change asks with the Lock sheet.
    run.touch(&super::settings_row());
    run.touch(&Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    )));
    assert_eq!(run.sheets(), 1, "the Lock sheet is up");
    device_fact(
        &mut run,
        F::NewInput {
            id: InputId(7),
            name: faraday_text::Text::of("Held"),
            keyboard: false,
            pointer: true,
            touch: false,
        },
    );
    for _ in 0..faraday_devices::TAP_TRIES {
        run.held_press(7, BESIDE);
    }
    assert_eq!(run.decided(7), None);
    run.input(Input::Back);
    run.rest();
    assert_eq!(run.sheets(), 1, "the New input sheet is left");
    assert!(run.target_of(7).is_some());
    assert!(!run.texts().contains(&tries_left(2)), "{:?}", run.texts());
    run.held_press(7, BESIDE);
    assert!(run.texts().contains(&tries_left(2)), "{:?}", run.texts());
}

/// Invariant: A held touchscreen's press on another held device's Ignore this device or target, drawn on that device's sheet, counts for neither: the shown device is not decided, its sheet stays and its run does not move on, and the presser is not decided either.
/// Regression: The root took a press on a held device's control as the presser's own, so one device could ignore itself or another, or press another's target for it.
/// Owner: app
#[test]
fn a_held_press_on_another_devices_controls_counts_for_neither() {
    let mut run = Run::start_random(WIDE.0, WIDE.1, WIDE.2);
    run.watch_text();
    held(&mut run, 8, (false, true));
    device_fact(
        &mut run,
        F::NewInput {
            id: InputId(9),
            name: faraday_text::Text::of("Other"),
            keyboard: false,
            pointer: false,
            touch: true,
        },
    );
    device_fact(&mut run, F::Used { id: InputId(9) });
    run.rest();
    let step = fill(EN.new_input_target_step, &["1", ""]);
    let first = |run: &Run| run.texts().iter().any(|t| t.starts_with(step.trim_end()));
    assert!(first(&run), "{:?}", run.texts());
    let ignore = run
        .centre_of(|p| *p == faraday_devices::Press::Ignore(8))
        .expect("the shown device's Ignore is drawn");
    run.held_press(9, ignore);
    let target = run
        .target_of(8)
        .expect("the shown device's target is drawn");
    run.held_press(9, target);
    assert_eq!(run.decided(8), None);
    assert_eq!(run.decided(9), None);
    assert_eq!(run.sheets(), 1);
    assert!(run.target_of(8).is_some());
    assert!(first(&run), "{:?}", run.texts());
}

/// How long a trusted keyboard is quiet before its Enter lets a lone pointer in.
const QUIET: u64 = faraday_devices::ENTER_QUIET_MS;

impl Run {
    /// `ms` pass with nothing told, the frames drawn.
    fn wait_ms(&mut self, ms: u64) {
        self.fixtures.advance(ms);
        self.settle();
    }

    /// A key on the trusted keyboard.
    fn key(&mut self, key: Key) {
        self.input(Input::Key(key));
    }
}

/// Whether the sheet's line saying Enter lets the pointer in is drawn, wrapped or not.
fn enter_line(run: &Run) -> bool {
    run.texts().join(" ").contains(EN.new_input_enter_also)
}

/// A trusted keyboard and no trusted pointer, and held pointer `id` used, its sheet up at once.
fn typist_and_lone_pointer(run: &mut Run, id: u32) {
    device_fact(
        run,
        F::Trust {
            pointer: false,
            keyboard: true,
        },
    );
    device_fact(
        run,
        F::NewInput {
            id: InputId(id),
            name: faraday_text::Text::of("Held"),
            keyboard: false,
            pointer: true,
            touch: false,
        },
    );
    device_fact(run, F::Used { id: InputId(id) });
    assert_eq!(run.sheets(), 1, "the New input sheet is up");
}

/// Invariant: On the small panel a lone pointer's sheet says Enter lets it in beside its targets, and a quiet Enter does.
/// Regression: The Enter line was drawn only where no target fitted, or not on the small panel, so a lone pointer there had one way in fewer.
/// Owner: app
#[test]
fn on_the_small_panel_a_quiet_enter_lets_a_lone_pointer_in() {
    let mut run = Run::start_random(480, 640, 286);
    run.watch_text();
    typist_and_lone_pointer(&mut run, 7);
    assert!(run.target_of(7).is_some(), "a target is drawn too");
    assert!(enter_line(&run), "{:?}", run.texts());
    run.wait_ms(QUIET);
    run.key(Key::Enter);
    assert_eq!(run.decided(7), Some(true));
}

/// Invariant: With a trusted keyboard and nothing trusted that points, Tab then Enter or Space at once over a new pointer's or a new touchscreen's sheet lets nothing in: no key presses the target.
/// Regression: The target took the keyboard's focus, so Tab then Enter, as a person ends a passphrase, let a device in by keyboard alone with no quiet wait.
/// Owner: app
#[test]
fn tab_then_enter_at_once_lets_no_new_pointer_or_touchscreen_in() {
    for ((pointer, touch), press) in [((true, false), Key::Enter), ((false, true), Key::Char(' '))]
    {
        let mut run = Run::start_random(480, 640, 286);
        device_fact(
            &mut run,
            F::Trust {
                pointer: false,
                keyboard: true,
            },
        );
        // Typing as the device comes, its sheet up over what was typed into.
        run.key(Key::Char('a'));
        device_fact(
            &mut run,
            F::NewInput {
                id: InputId(7),
                name: faraday_text::Text::of("Held"),
                keyboard: false,
                pointer,
                touch,
            },
        );
        device_fact(&mut run, F::Used { id: InputId(7) });
        run.rest();
        let case = (pointer, touch, press);
        assert!(run.target_of(7).is_some(), "a target is drawn: {case:?}");
        run.key(Key::Tab);
        run.key(press);
        // Tab is on Ignore this device, so Enter or Space keeps it out; never let in.
        assert_ne!(run.decided(7), Some(true), "{case:?}");
    }
}

/// The idle warning's Keep working, as drawn.
fn keep_working() -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Away,
    )))
}

/// Time passes, a minute at a time, until the idle warning stands over the `under` sheets.
fn warned_over(run: &mut Run, under: usize) {
    for _ in 0..90 {
        if run.sheets() > under {
            break;
        }
        run.fixtures.advance(60_000);
        run.settle();
    }
    assert_eq!(run.sheets(), under + 1, "the idle warning came up");
}

/// Invariant: On the small panel a key the frame takes over a lone pointer's sheet (Down scrolls it, Escape does nothing to it) restarts the Enter line's wait: an Enter at once after either does nothing, and a quiet one lets the pointer in.
/// Regression: Only keys that reached the root restarted the wait, so Enter right after a scroll or Escape let the pointer in.
/// Owner: app
#[test]
fn a_key_the_frame_takes_restarts_the_enter_wait() {
    let mut run = Run::start_random(480, 640, 286);
    run.watch_text();
    typist_and_lone_pointer(&mut run, 7);
    run.wait_ms(QUIET);
    run.key(Key::Down);
    run.key(Key::Enter);
    assert_eq!(run.decided(7), None, "Enter at once after Down");
    run.wait_ms(QUIET);
    run.key(Key::Escape);
    run.key(Key::Enter);
    assert_eq!(run.decided(7), None, "Enter at once after Escape");
    assert_eq!(run.sheets(), 1);
    run.wait_ms(QUIET);
    run.key(Key::Enter);
    assert_eq!(run.decided(7), Some(true));
}

/// Invariant: The idle warning over a lone pointer's sheet, come by time alone and put away by a press, ends the Enter line's wait: however long the warning stood, an Enter at once after Keep working does nothing.
/// Regression: The wait ran on while the warning covered the sheet, so the first Enter after Keep working let in a pointer whose line nobody had seen for a second.
/// Owner: app
#[test]
fn keep_working_over_the_sheet_starts_the_enter_wait_again() {
    let mut run = super::with_the_key_loaded();
    run.watch_text();
    typist_and_lone_pointer(&mut run, 7);
    assert!(enter_line(&run), "{:?}", run.texts());
    warned_over(&mut run, 1);
    run.wait_ms(QUIET);
    run.touch(&keep_working());
    assert_eq!(run.sheets(), 1, "Keep working put the warning away");
    run.key(Key::Enter);
    assert_eq!(run.decided(7), None, "Enter at once after Keep working");
    run.wait_ms(QUIET);
    run.key(Key::Enter);
    assert_eq!(run.decided(7), Some(true));
}

/// A held keyboard announced and used.
fn held_keyboard(run: &mut Run, id: u32) {
    device_fact(
        run,
        F::NewInput {
            id: InputId(id),
            name: faraday_text::Text::of("Keyboard"),
            keyboard: true,
            pointer: false,
            touch: false,
        },
    );
    device_fact(run, F::Used { id: InputId(id) });
    run.rest();
}

/// Held keyboard `id` types `n` letters that are never in a code.
fn types_wrong(run: &mut Run, id: u32, n: usize) {
    for _ in 0..n {
        device_fact(
            run,
            F::Typed {
                id: InputId(id),
                ch: 'z',
            },
        );
    }
    run.rest();
}

/// Invariant: Wrong letters from keyboards unplugged short of their last try count for the session: once three kept-out keyboards' worth have been typed, the keyboard typing is kept out and a new one is kept out as it arrives, with no code.
/// Regression: A keyboard unplugged before its last try took its wrong letters with it, so new keyboards got fresh codes for ever (main d96707c2f).
/// Owner: app
#[test]
fn wrong_letters_of_keyboards_unplugged_before_their_last_try_still_count() {
    let short = faraday_devices::CODE_LEN * faraday_devices::CODE_TRIES - 1;
    let mut run = Run::start_random(WIDE.0, WIDE.1, WIDE.2);
    let mut typed = 0;
    let mut id = 1;
    while typed + short < faraday_devices::WRONG_LETTERS_LIMIT {
        held_keyboard(&mut run, id);
        types_wrong(&mut run, id, short);
        assert_eq!(run.decided(id), None, "keyboard {id} is held, a try left");
        device_fact(&mut run, F::Gone { id: InputId(id) });
        run.rest();
        typed += short;
        id += 1;
    }
    held_keyboard(&mut run, id);
    types_wrong(&mut run, id, faraday_devices::WRONG_LETTERS_LIMIT - typed);
    assert_eq!(
        run.decided(id),
        Some(false),
        "keyboard {id} is kept out at the session's last wrong letter"
    );
    let next = id + 1;
    held_keyboard(&mut run, next);
    assert_eq!(
        run.decided(next),
        Some(false),
        "a keyboard arriving after is kept out at once"
    );
}

/// Invariant: While a device's sheet is up over a form, a trusted keyboard's keys stay on the sheet: a character, Backspace and Escape reach no field under it and leave the sheet up, and Tab then Enter press the sheet's Ignore.
/// Regression: The keys went into the form under the sheet and acted on it, so the keyboard could not reach Ignore (main 1e283e222)
/// Owner: app
#[test]
fn a_devices_sheet_over_a_form_keeps_the_keys() {
    let mut run = at_seed_type();
    keys_of(&mut run, "ab");
    typist_and_lone_pointer(&mut run, 7);
    for key in [Key::Char('x'), Key::Backspace, Key::Escape] {
        run.key(key);
        run.rest();
        assert_eq!(run.sheets(), 1, "the sheet stays");
    }
    run.key(Key::Tab);
    run.key(Key::Enter);
    run.rest();
    assert_eq!(run.decided(7), Some(false), "Ignore, by the keyboard");
    assert_eq!(run.sheets(), 0);
    assert!(
        shows(&run, "ab") && !run.texts().iter().any(|t| t.contains("abx")),
        "the field as it was: {:?}",
        run.texts()
    );
}
