//! Motion is one setting, On or Off, On from a first start on every machine and screen (F352):
//! a change of menu page and a step inside a flow fade, and under Off each is there at once.
//! A settings file written under the old styles still reads as On or Off.

use std::path::Path;

use faraday_fixture_adapters::Fixtures;
use faraday_kernel::settings::Motion;
use faraday_port::event::Input;

use super::{
    AppPress, Kit, Press, Run, after_a_turn, chose_appearance, create_press, first_appearance,
};

/// What a person saw after a press.
#[derive(Debug, PartialEq)]
enum Shown {
    /// The screen was part way between the two 100 ms in, and ended on the new one.
    Fade,
    /// The first frame after the press was the one the screen ends on.
    AtOnce,
}

/// Does `what`, then looks at the screen as the press left it, 100 ms later, and after the change
/// should have ended (800 ms).
fn shown(run: &mut Run, what: &dyn Fn(&mut Run)) -> Shown {
    shown_at(run, what, 100)
}

/// [`shown`], looking `ms` in.
fn shown_at(run: &mut Run, what: &dyn Fn(&mut Run), ms: u64) -> Shown {
    run.paint();
    assert!(!run.runtime.seen().turning, "at rest before the press");
    what(run);
    let first = run.last().to_vec();
    let began = run.runtime.seen().turning;
    run.fixtures.advance(ms);
    run.settle();
    let mid = run.last().to_vec();
    let part_way = run.runtime.seen().turning;
    let end = after_a_turn(run);
    assert!(!run.runtime.seen().turning, "at rest after 800 ms");
    if began && part_way && mid != end {
        Shown::Fade
    } else {
        assert!(
            !began && !part_way,
            "no fade begun and none part way: began {began}, part way {part_way}, mid is end {}",
            mid == end
        );
        assert_eq!(first, end, "the first frame is the end state");
        Shown::AtOnce
    }
}

/// The device on the small panel, the picture going to an external screen or not, with a kit's
/// boot stick when there is one.
fn started(external: bool, kit: Option<&Kit>) -> Run {
    let mut fixtures = Fixtures::device(kit.map_or(Path::new(""), |k| k.0.as_path()));
    fixtures.display_of(480, 640, 286);
    if external {
        fixtures.external_screen();
    }
    Run::start_with(fixtures, 480, 640)
}

/// A kit folder whose boot stick carries a settings file with `lines`.
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
pub(super) fn kit_with(name: &str, lines: &str) -> Kit {
    let dir = std::env::temp_dir().join(format!(
        "device-product-motion-{name}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(dir.join("boot")).expect("the kit folder");
    std::fs::write(
        dir.join("boot").join("faraday-settings.txt"),
        format!("faraday-settings 1\n{lines}"),
    )
    .expect("the settings file");
    Kit(dir)
}

fn to_settings(run: &mut Run) {
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Settings),
    ))));
}

/// Wheels the page on until `text` is drawn, as a person scrolls to a line.
fn see(run: &mut Run, text: &str) {
    for _ in 0..20 {
        if run.texts().iter().any(|t| t == text) {
            return;
        }
        run.input(Input::Wheel {
            at: faraday_port::values::Point { x: 240, y: 320 },
            dx: 0,
            dy: 40,
        });
        run.rest();
    }
    panic!("{text:?} is not drawn: {:?}", run.texts());
}

/// Back until Home stands, and at rest.
fn to_home(run: &mut Run) {
    let home = faraday_home::ANCHORS[0];
    for _ in 0..4 {
        if run.page() == (home.scope, home.n) {
            break;
        }
        run.input(Input::Back);
        after_a_turn(run);
    }
    assert_eq!(run.page(), (home.scope, home.n), "Home");
}

/// Make a new wallet opened from Home, its first step, the Vault question, answered No: on Kind
/// and at rest.
fn on_kind_step(run: &mut Run) {
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    after_a_turn(run);
    run.touch(&create_press(faraday_create::Press::Vault(
        faraday_present::vault_first::VaultPress::No,
    )));
    after_a_turn(run);
}

fn pick_kind(run: &mut Run) {
    run.touch(&create_press(faraday_create::Press::Kind(
        faraday_create::NewKind::NativeSegwit.index(),
    )));
}

/// Invariant: From a first start, with the picture going to the device's own panel or to an external screen, a change of menu page and a step inside a flow each show a frame part way and end on the new screen.
/// Regression: The first start's Motion was Smooth motion on a panel and Off on an external screen (F222), so a person on a Pi's HDMI screen, or on a laptop whose own panel reports an EDID, saw no fade between pages or steps until they chose Crossfade.
/// Owner: app
#[test]
fn from_a_first_start_pages_and_steps_fade_on_every_screen() {
    for external in [false, true] {
        let mut run = started(external, None);
        run.rest();
        assert_eq!(
            shown(&mut run, &to_settings),
            Shown::Fade,
            "page, external {external}"
        );
        let mut run = started(external, None);
        on_kind_step(&mut run);
        assert_eq!(
            shown(&mut run, &pick_kind),
            Shown::Fade,
            "step, external {external}"
        );
    }
}

/// Invariant: Off chosen in Settings' Appearance, on the Motion row's segment, shows the next change of page and the next step at once, and the row's line says everything changes at once; choosing On again fades them.
/// Regression: Off is read nowhere (a fade still runs), or the row offers more than On and Off, or the line shows the other setting's words.
/// Owner: app
#[test]
fn off_chosen_in_settings_changes_pages_and_steps_at_once() {
    let mut run = super::at_settings();
    run.watch_text();
    let on_line = faraday_strings::EN.settings_motion_on_line;
    let off_line = faraday_strings::EN.settings_motion_off_line;
    let mut off = first_appearance();
    off.motion = Motion::Off;
    run.scroll_to(&Press::Settings(faraday_settings::Press::Choose(
        faraday_kernel::settings::Choice::Appearance(off),
    )));
    run.rest();
    see(&mut run, on_line);
    for old in ["Speed", "Smooth motion", "Crossfade"] {
        assert!(
            !run.texts().iter().any(|t| t == old),
            "{old} is gone: {:?}",
            run.texts()
        );
    }
    chose_appearance(&mut run, off);
    run.rest();
    see(&mut run, off_line);
    to_home(&mut run);
    assert_eq!(shown(&mut run, &to_settings), Shown::AtOnce, "page");
    to_home(&mut run);
    on_kind_step(&mut run);
    assert_eq!(shown(&mut run, &pick_kind), Shown::AtOnce, "step");

    let mut run = super::at_settings();
    chose_appearance(&mut run, off);
    run.rest();
    chose_appearance(&mut run, first_appearance());
    run.rest();
    to_home(&mut run);
    assert_eq!(shown(&mut run, &to_settings), Shown::Fade, "On again");
}

/// Invariant: A settings file that holds `motion=smooth`, `crossfade`, `full` or `on` fades a change of page, one that holds `reduced` or `off` shows it at once, and a kept `speed=quick` changes neither: the fade is still running 400 ms in (Quick's 250 ms would be over).
/// Regression: A kept style or speed is read as it was (Crossfade or Quick's 250 ms), or `reduced` is lost, or an unknown word turns motion off.
/// Owner: app
#[test]
fn a_kept_motion_word_reads_as_on_or_off_and_a_kept_speed_is_ignored() {
    for (lines, fades) in [
        ("motion=smooth\nspeed=quick\n", true),
        ("motion=crossfade\nspeed=quick\n", true),
        ("motion=full\n", true),
        ("motion=on\n", true),
        ("motion=wobbly\n", true),
        ("speed=quick\n", true),
        ("motion=reduced\n", false),
        ("motion=off\nspeed=quick\n", false),
    ] {
        let kit = kit_with(&lines.replace(['=', '\n'], "-"), lines);
        let mut run = started(false, Some(&kit));
        run.rest();
        let want = if fades { Shown::Fade } else { Shown::AtOnce };
        assert_eq!(shown_at(&mut run, &to_settings, 400), want, "{lines:?}");
    }
}
