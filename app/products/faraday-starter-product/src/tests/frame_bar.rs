//! The Starter's frame as a person uses it: the rail or the bar, the install action, the ⋮ and the
//! close button on Linux, pressed where they are drawn.

use faraday_port::Text;
use faraday_port::event::{Key, SystemFact};
use faraday_port::system::{Computer, Installed, Os};
use faraday_starter::Page;

use super::Run;
use crate::Press;

fn outside(p: faraday_starter::Press) -> impl Fn(&Press) -> bool {
    move |q| *q == Press::Outside(p.clone())
}

fn appearance_row(p: &Press) -> bool {
    outside(faraday_starter::Press::Home(
        faraday_starter_home::Press::Appearance,
    ))(p)
}

fn open(page: Page) -> impl Fn(&Press) -> bool {
    outside(faraday_starter::Press::Open(page))
}

fn install_action(p: &Press) -> bool {
    outside(faraday_starter::Press::InstallAction)(p)
}

fn menu(p: &Press) -> bool {
    outside(faraday_starter::Press::Menu)(p)
}

fn uninstall_row(p: &Press) -> bool {
    outside(faraday_starter::Press::Uninstall)(p)
}

fn close(p: &Press) -> bool {
    outside(faraday_starter::Press::Close)(p)
}

fn way_back(p: &Press) -> bool {
    outside(faraday_starter::Press::Back)(p)
}

fn tools_card(p: &Press) -> bool {
    outside(faraday_starter::Press::Tool(
        faraday_starter::Tool::Templates,
    ))(p)
}

/// This computer, as the system adapter tells it.
fn computer(os: Os) -> SystemFact {
    SystemFact::Computer(Computer {
        os,
        maker: Text::of("Maker"),
        model: Text::of("Model"),
        family: Text::of("Family"),
        uefi: true,
        arm: false,
        secure_boot: Some(false),
        tpm_unlock: false,
        camera: faraday_port::system::Camera::Usable,
    })
}

/// An installed copy of this `version`.
fn installed(version: &str) -> SystemFact {
    SystemFact::Installed(Some(Installed {
        version: Text::of(version),
        items: Vec::new(),
    }))
}

/// A version no running build is older than, so no update is offered.
const NEWER: &str = "9999.0.0";

/// Invariant: The navigation rail of a wide window reaches Tools, Guide and Home again from any of them, each page showing in turn.
/// Regression: The Starter has no navigation, so a person on Home cannot reach Tools or Guide at all.
/// Owner: app
#[test]
fn the_rail_reaches_tools_guide_and_home() {
    let mut run = Run::start();
    assert!(run.on_screen_where(appearance_row));
    run.touch_where(open(Page::Tools));
    assert!(run.on_screen_where(tools_card));
    assert!(!run.on_screen_where(appearance_row));
    run.touch_where(open(Page::Guide));
    assert!(!run.on_screen_where(tools_card));
    run.touch_where(open(Page::Home));
    assert!(run.on_screen_where(appearance_row));
}

/// Invariant: A compact window has the navigation bar in place of the rail, and it reaches the same pages.
/// Regression: The compact class draws neither the rail nor the bar, so a phone-sized window has no way to Tools.
/// Owner: app
#[test]
fn a_compact_window_reaches_tools_by_its_bar() {
    let mut run = Run::start_at(640, 960, 320);
    assert!(run.on_screen_where(open(Page::Tools)));
    run.touch_where(open(Page::Tools));
    assert!(run.on_screen_where(tools_card));
    run.touch_where(open(Page::Home));
    assert!(run.on_screen_where(appearance_row));
}

/// Invariant: The install action is on a destination's bar while nothing is installed and while the running copy is newer, never when the installed copy is current, and never on a task page; pressing it shows the Install page.
/// Regression: The Starter has no Install or Update action in its top app bar, so a person cannot install from any page but Home's Update card.
/// Owner: app
#[test]
fn the_install_action_is_offered_where_it_applies_and_opens_install() {
    let mut run = Run::start();
    assert!(run.on_screen_where(install_action));
    run.tell(installed(NEWER));
    assert!(!run.on_screen_where(install_action));
    // A copy that reports no version is older than any.
    run.tell(installed(""));
    assert!(run.on_screen_where(install_action));
    run.touch_where(open(Page::Tools));
    assert!(run.on_screen_where(install_action));
    run.touch_where(open(Page::Home));
    run.touch_where(appearance_row);
    assert!(!run.on_screen_where(install_action));
    run.touch_where(way_back);
    run.touch_where(install_action);
    assert!(!run.on_screen_where(appearance_row));
    assert!(run.on_screen_where(way_back));
}

/// Invariant: The ⋮ holds Uninstall while a copy is installed; pressing a row puts the menu away and shows the Install page, and Back closes the menu without acting. With nothing to hold there is no ⋮.
/// Regression: The Starter's bar has no ⋮, or a row leaves the menu up over the page it opened.
/// Owner: app
#[test]
fn the_menu_holds_uninstall_and_closes_with_its_row_and_with_back() {
    let mut run = Run::start();
    assert!(!run.on_screen_where(menu));
    run.tell(installed(NEWER));
    assert!(run.on_screen_where(menu));
    assert!(!run.on_screen_where(uninstall_row));
    run.touch_where(menu);
    assert!(run.on_screen_where(uninstall_row));
    run.key(Key::Escape);
    assert!(!run.on_screen_where(uninstall_row));
    assert!(run.on_screen_where(appearance_row));
    run.touch_where(menu);
    run.touch_where(uninstall_row);
    assert!(!run.on_screen_where(uninstall_row));
    assert!(!run.on_screen_where(appearance_row));
    assert!(run.on_screen_where(way_back));
}

/// Invariant: The ⋮ holds Remove the boot entry while one is found, and its row runs the removal and shows the Install page, where the answer is.
/// Regression: The entry can be removed only from Home's card, which is not on the bar of another destination.
/// Owner: app
#[test]
fn the_menu_removes_the_boot_entry_while_one_is_found() {
    let mut run = Run::start();
    run.tell(SystemFact::BootEntry(true));
    run.touch_where(open(Page::Tools));
    run.touch_where(menu);
    run.touch_where(outside(faraday_starter::Press::RemoveEntry));
    assert!(run.on_screen_where(way_back));
    assert!(!run.on_screen_where(tools_card));
}

/// Invariant: On Linux the top app bar has its own close button, which stays pressable over the open ⋮ menu and ends the Starter; on Windows, and before the computer is read, there is none.
/// Regression: The Linux Starter draws no close button, so on a tiling desktop it can be closed only by the compositor's key, or the close sits under the menu's scrim.
/// Owner: app
#[test]
fn the_linux_starter_draws_a_close_that_ends_it_even_over_the_menu() {
    let mut run = Run::start();
    assert!(!run.on_screen_where(close));
    run.tell(computer(Os::Windows));
    assert!(!run.on_screen_where(close));
    run.tell(computer(Os::Linux));
    assert!(run.on_screen_where(close));
    run.tell(installed(NEWER));
    run.touch_where(menu);
    assert!(run.on_screen_where(close));
    run.touch_where(close);
    assert!(run.fixtures.ended());
}

/// Invariant: A compact Linux window carries the close too, on a task page beside the way back.
/// Regression: The close is drawn only on the wide layout, so a small window has none.
/// Owner: app
#[test]
fn a_compact_linux_window_closes_from_a_task_page() {
    let mut run = Run::start_at(640, 960, 320);
    run.tell(computer(Os::Linux));
    run.touch_where(open(Page::Tools));
    run.touch_where(tools_card);
    assert!(run.on_screen_where(way_back));
    assert!(run.on_screen_where(close));
    run.touch_where(close);
    assert!(run.fixtures.ended());
}

/// Invariant: On Linux the Demo's bar has the Starter's close, and pressing it ends the Demo and shows the Starter's Home again.
/// Regression: The Demo's bar has no close, so a tiling-desktop person who opened the Demo has only the Back key out of it.
/// Owner: app
#[test]
fn the_demos_bar_has_the_close_on_linux() {
    let demo_card = |p: &Press| {
        *p == Press::Outside(faraday_starter::Press::Home(
            faraday_starter_home::Press::Demo,
        ))
    };
    let power = |p: &Press| *p == Press::App(faraday_online::Press::Power);
    let mut run = Run::start_at(1920, 2400, 160);
    run.tell(computer(Os::Linux));
    run.touch_where(demo_card);
    assert!(run.demo_shown());
    assert!(run.on_screen_where(power));
    run.touch_where(power);
    assert!(!run.demo_shown());
    assert!(run.on_screen_where(demo_card));
}
