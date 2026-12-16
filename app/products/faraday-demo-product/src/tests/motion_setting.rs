//! Motion is one setting, On or Off, On from a first start (F352): in Faraday Demo a change of
//! menu page and a step inside a flow fade, and under Off each is there at once.

use faraday_kernel::settings::{Appearance, Choice, Contrast, Motion, TextSize, ThemeId};
use faraday_port::event::Input;
use faraday_present::FlowPress;

use super::Run;
use crate::Press;

/// What a person saw after a press.
#[derive(Debug, PartialEq)]
enum Shown {
    /// The screen was part way between the two 100 ms in, and ended on the new one.
    Fade,
    /// The first frame after the press was the one the screen ends on.
    AtOnce,
}

/// The clock moved on 800 ms, a frame each tenth of a second: past the longest change of page.
fn after_a_turn(run: &mut Run) {
    for _ in 0..8 {
        run.fixtures.advance(100);
        run.settle();
    }
}

/// Does `what`, then looks at the screen as the press left it, 100 ms later, and after the change
/// should have ended.
fn shown(run: &mut Run, what: &dyn Fn(&mut Run)) -> Shown {
    assert!(!run.runtime.seen().turning, "at rest before the press");
    what(run);
    let first = run.last.clone();
    let began = run.runtime.seen().turning;
    run.fixtures.advance(100);
    run.settle();
    let mid = run.last.clone();
    let part_way = run.runtime.seen().turning;
    after_a_turn(run);
    let end = run.last.clone();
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

fn settings_way(p: &Press) -> bool {
    matches!(
        p,
        Press::App(faraday_online::Press::Open(faraday_online::Page::Settings(
            _
        )))
    )
}

fn make(p: &Press) -> bool {
    *p == Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    )))
}

/// Make a new wallet, from Home's Start menu: this window's bar has no room for the ways' buttons.
fn to_make(run: &mut Run) {
    run.touch(&Press::App(faraday_online::Press::StartMenu));
    run.touch_where(&make);
}

/// Make a new wallet's first answer, No to the Vault question: a step inside the flow.
fn no_vault(p: &Press) -> bool {
    matches!(
        p,
        Press::App(faraday_online::Press::Device(
            faraday_device::Press::Wallets(faraday_wallets_area::Press::Create(FlowPress::Own(
                faraday_create::Press::Vault(faraday_present::vault_first::VaultPress::No)
            )))
        ))
    )
}

fn to_settings(run: &mut Run) {
    run.touch_where(&settings_way);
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

fn appearance(motion: Motion) -> Appearance {
    Appearance {
        theme: ThemeId(0),
        dark: false,
        contrast: Contrast::Standard,
        text: TextSize::Standard,
        motion,
    }
}

/// Invariant: From a first start in Faraday Demo, a change of menu page and a step inside a flow each show a frame part way and end on the new screen.
/// Regression: The first start's Motion was Smooth motion on a window and showed no fade between pages or steps until Crossfade was chosen.
/// Owner: app
#[test]
fn from_a_first_start_pages_and_steps_fade() {
    let mut run = Run::start();
    after_a_turn(&mut run);
    assert_eq!(shown(&mut run, &to_settings), Shown::Fade, "page");
    to_home(&mut run);
    to_make(&mut run);
    after_a_turn(&mut run);
    assert_eq!(
        shown(&mut run, &|run| run.touch_where(&no_vault)),
        Shown::Fade,
        "step"
    );
}

/// Invariant: Off chosen in Settings, on the Motion row's segment, shows the next change of page and the next step at once, and On chosen again fades them.
/// Regression: Off is read nowhere in the Demo (a fade still runs), or On does not fade again.
/// Owner: app
#[test]
fn off_chosen_in_the_demos_settings_changes_pages_and_steps_at_once() {
    let mut run = Run::start();
    to_settings(&mut run);
    after_a_turn(&mut run);
    let choose = |motion| {
        Press::Settings(faraday_settings::Press::Choose(Choice::Appearance(
            appearance(motion),
        )))
    };
    super::wheel_to(&mut run, &|p| *p == choose(Motion::Off));
    run.touch(&choose(Motion::Off));
    after_a_turn(&mut run);
    to_home(&mut run);
    assert_eq!(shown(&mut run, &to_settings), Shown::AtOnce, "page");
    to_home(&mut run);
    to_make(&mut run);
    after_a_turn(&mut run);
    assert_eq!(
        shown(&mut run, &|run| run.touch_where(&no_vault)),
        Shown::AtOnce,
        "step"
    );

    let mut run = Run::start();
    to_settings(&mut run);
    after_a_turn(&mut run);
    super::wheel_to(&mut run, &|p| *p == choose(Motion::Off));
    run.touch(&choose(Motion::Off));
    after_a_turn(&mut run);
    super::wheel_to(&mut run, &|p| *p == choose(Motion::On));
    run.touch(&choose(Motion::On));
    after_a_turn(&mut run);
    to_home(&mut run);
    assert_eq!(shown(&mut run, &to_settings), Shown::Fade, "On again");
}

/// Where the guide's close button stands, from its hit: it stands in the pane, which slides; none
/// while the pane is wholly off the window.
fn close_x(run: &Run) -> Option<i32> {
    let closes = super::guide(|p| matches!(p, faraday_guide_sheet::Press::Close));
    run.runtime
        .hits()
        .iter()
        .find(|h| closes(&h.press))
        .map(|h| h.rect.x)
}

/// Invariant: In Faraday Demo the guide's pane comes in from the window's edge over 600 ms under On, nothing of it on the window in the first frame and its close button further right 300 ms in than at rest, and stands where it ends in the first frame under Off.
/// Regression: The Demo drew the pane at rest at once (the slide built for the device app alone), or slid under Off.
/// Owner: app
#[test]
fn the_demos_guide_pane_slides_in_under_on_and_stands_at_once_under_off() {
    let opens = super::guide(|p| matches!(p, faraday_guide_sheet::Press::Open(_)));
    let looks = |run: &mut Run| {
        after_a_turn(run);
        run.touch_where(&opens);
        let first = close_x(run);
        let first_moving = run.runtime.seen().sliding;
        run.fixtures.advance(300);
        run.settle();
        let mid = close_x(run);
        run.fixtures.advance(400);
        run.settle();
        (
            first,
            mid,
            close_x(run),
            first_moving,
            run.runtime.seen().sliding,
        )
    };
    let mut run = Run::start_at(1920, 1080, 160);
    let (first, mid, end, moving, still_moving) = looks(&mut run);
    let (mid, end) = (mid.expect("part way in"), end.expect("in"));
    assert!(first.is_none(), "off the window at the first frame");
    assert!(mid > end, "{mid} {end}");
    assert!(
        moving && !still_moving,
        "frames asked until the slide is over"
    );

    let mut run = Run::start_at(1920, 1080, 160);
    to_settings(&mut run);
    after_a_turn(&mut run);
    let off = Press::Settings(faraday_settings::Press::Choose(Choice::Appearance(
        appearance(Motion::Off),
    )));
    super::wheel_to(&mut run, &|p| *p == off);
    run.touch(&off);
    after_a_turn(&mut run);
    let (first, mid, end, moving, _) = looks(&mut run);
    assert!(end.is_some(), "the pane stands");
    assert!(first == end && mid == end, "{first:?} {mid:?} {end:?}");
    assert!(!moving, "no frame asked under Off");
}
