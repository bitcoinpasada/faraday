//! The device product run whole: the runtime over the fixture adapters on the small panel, a
//! person's touches and keys in, the page and the sheets the frame shows out.

use std::path::Path;
use std::sync::Arc;

use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_port::event::{Event, Input};
use faraday_port::{Adapters, Waker};
use faraday_present::Pressed as _;
use faraday_runtime::{Phase, Runtime, Workers};

use crate::{AppPress, Device, Page, Press};

struct NoWake;

impl Waker for NoWake {
    fn wake(&self) {}
}

/// The device's runtime on a 480 by 640 display at 286 dpi, which is the small panel: Home is
/// the Pi's menu.
struct Run {
    runtime: Runtime<Device>,
    fixtures: Fixtures,
    last: Vec<u8>,
}

impl Run {
    fn start() -> Run {
        Run::start_at(480, 640, 286)
    }

    fn start_at(width: u16, height: u16, dpi: u16) -> Run {
        Run::start_kit(Path::new(""), width, height, dpi)
    }

    fn start_kit(kit: &Path, width: u16, height: u16, dpi: u16) -> Run {
        let mut fixtures = Fixtures::device(kit);
        fixtures.display_of(width, height, dpi);
        let runtime = Runtime::new(Device, Arc::new(NoWake), Workers::Inline);
        let mut run = Run {
            runtime,
            fixtures,
            last: Vec::new(),
        };
        run.settle();
        run
    }

    fn settle(&mut self) {
        for _ in 0..10_000 {
            let mut moved = false;
            while let Some(event) = self.fixtures.poll() {
                moved = true;
                for effect in self.runtime.event(event) {
                    self.fixtures.carry(effect);
                }
            }
            for effect in self.runtime.woken() {
                moved = true;
                self.fixtures.carry(effect);
            }
            if !moved {
                break;
            }
        }
        // The frame drawn, so its hits are the ones a touch meets.
        if let Some(f) = self.runtime.frame() {
            self.last = f.rgba.to_vec();
        }
    }

    /// Scrolls the page by wheel notches until the control is drawn.
    fn scroll_to(&mut self, press: &Press) {
        for _ in 0..60 {
            if self.runtime.hits().iter().any(|h| h.press == *press) {
                return;
            }
            self.input(Input::Wheel {
                at: faraday_port::values::Point { x: 240, y: 320 },
                dy: 40,
            });
            // The scroll glides over the frames after it.
            for _ in 0..4 {
                self.fixtures.advance(100);
                self.settle();
            }
        }
    }

    /// Touches the control of the top layer that sends `press`.
    fn touch(&mut self, press: &Press) {
        let top = self.runtime.hits().iter().map(|h| h.layer).max();
        let hit = self
            .runtime
            .hits()
            .iter()
            .find(|h| Some(h.layer) == top && h.press == *press)
            .unwrap_or_else(|| {
                let mut kinds: Vec<_> = self
                    .runtime
                    .hits()
                    .iter()
                    .map(|h| (h.layer, h.press.kind()))
                    .collect();
                kinds.dedup();
                panic!("the control is not on the screen: {kinds:?}")
            });
        let at = faraday_port::values::Point {
            x: hit.rect.x + hit.rect.w / 2,
            y: hit.rect.y + hit.rect.h / 2,
        };
        self.fixtures.input(&[Scripted::Touch(at)]);
        self.settle();
    }

    fn input(&mut self, input: Input) {
        for effect in self.runtime.event(Event::Input(input)) {
            self.fixtures.carry(effect);
        }
        self.settle();
    }

    fn page(&self) -> (&'static str, u32) {
        let page = self.runtime.seen().page;
        (page.scope, page.n)
    }

    fn sheets(&self) -> usize {
        self.runtime.seen().sheets.len()
    }
}

fn settings_page() -> (&'static str, u32) {
    let a = faraday_settings::anchor(faraday_settings::Page::Settings);
    (a.scope, a.n)
}

fn set_time_page() -> (&'static str, u32) {
    let a = faraday_settings::anchor(faraday_settings::Page::SetTime);
    (a.scope, a.n)
}

/// Home's Settings tile, then the Settings page.
fn at_settings() -> Run {
    let mut run = Run::start();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Settings),
    ))));
    assert_eq!(run.page(), settings_page());
    run
}

fn open_set_time(run: &mut Run) {
    let open = Press::Settings(faraday_settings::Press::OpenSetTime);
    run.scroll_to(&open);
    run.touch(&open);
    assert_eq!(run.page(), set_time_page());
}

/// Invariant: Home's Vaults place opens the vault owner's list page, drawn from the vault owner's own model, and Back returns to Home.
/// Regression: The vaults' page was a `todo!()` in the frame, so opening Vaults panicked the app.
/// Owner: app
#[test]
fn the_vaults_place_draws_the_vault_list() {
    let mut run = Run::start();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    ))));
    let a = faraday_vaults::ANCHORS[0];
    assert_eq!(run.page(), (a.scope, a.n));
    run.input(Input::Back);
    let home = faraday_home::ANCHORS[0];
    assert_eq!(run.page(), (home.scope, home.n));
}

/// Invariant: With the Power sheet up over Set the time, Back puts the sheet away and the page stays; the next Back goes to Settings.
/// Regression: Back goes to the settings owner at once and leaves the Power sheet up over Settings, or the keys typed with a sheet up go into Set the time's fields.
/// Owner: app
#[test]
fn back_on_set_the_time_puts_a_sheet_away_first() {
    let mut run = at_settings();
    open_set_time(&mut run);
    run.touch(&Press::App(AppPress::More));
    run.touch(&Press::App(AppPress::Power));
    assert_eq!(run.sheets(), 1);
    run.input(Input::Back);
    assert_eq!(run.sheets(), 0);
    assert_eq!(run.page(), set_time_page());
    run.input(Input::Back);
    assert_eq!(run.page(), settings_page());
}

/// Invariant: With the zone list open on Set the time, Tab moves the focus ring, which Enter then presses.
/// Regression: The root takes every Tab on Set the time and the settings owner ignores it with the list open, so Tab moves nothing and the list cannot be reached by keyboard.
/// Owner: app
#[test]
fn tab_with_the_zone_list_open_moves_the_focus() {
    let list = Press::Settings(faraday_settings::Press::ZoneList(true));
    let mut run = at_settings();
    open_set_time(&mut run);
    run.scroll_to(&list);
    run.touch(&list);
    assert!(!run.runtime.hits().iter().any(|h| h.press == list));
    run.input(Input::Key(faraday_port::event::Key::Tab));
    run.input(Input::Key(faraday_port::event::Key::Enter));
    assert!(run.runtime.hits().iter().any(|h| h.press == list));
}

/// Invariant: Settings opened again after leaving Set the time by the bar is Settings, not Set the time with what was typed.
/// Regression: The frame shows Settings while the settings owner keeps Set the time, so the page drawn is the owner's and not the one the navigation names.
/// Owner: app
#[test]
fn settings_opens_on_settings_after_set_the_time_was_left_by_the_bar() {
    let mut run = at_settings();
    open_set_time(&mut run);
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Settings),
    ))));
    assert_eq!(run.page(), settings_page());
}

/// Invariant: A mode change's Lock and use runs the lock to its end: the vaults owner answers the runtime's Close, the carry is kept and the process ends with the lock.
/// Regression: The lock waits for the vaults owner's answer to its Close and never reaches its keep, so the process does not end.
/// Owner: app
#[test]
fn a_mode_change_lock_finishes() {
    let mut run = at_settings();
    run.touch(&Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    )));
    assert_eq!(run.sheets(), 1);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Lock,
    ))));
    assert_eq!(run.runtime.phase(), Phase::Ended);
    assert!(run.fixtures.kept().is_some());
}

/// Invariant: An offline device with nothing held powers itself off once the idle power-off time has passed without input.
/// Regression: The idle timers never run in the product, or the device stays on for good.
/// Owner: app
/// Holds: main `state.rs:2655-2671` (`idle_tick`, the power-off branch).
#[test]
fn an_idle_empty_device_powers_off() {
    let mut run = Run::start();
    run.fixtures.advance(1_000);
    run.settle();
    assert!(!run.fixtures.ended());
    run.fixtures.advance(61 * 60_000);
    run.settle();
    assert!(run.fixtures.ended());
}

fn has(run: &Run, press: &Press) -> bool {
    run.runtime.hits().iter().any(|h| h.press == *press)
}

fn settings_row() -> Press {
    Press::App(AppPress::Open(Page::Settings(
        faraday_settings::Page::Settings,
    )))
}

/// Invariant: On a phone-size window, where the navigation bar is drawn, Settings is reached from Home through the top bar's menu, and the menu is gone once the page shows.
/// Regression: Nothing but the small panel's Home reaches Settings, so the mode change, Set the time and the rest are out of reach on a phone.
/// Owner: app
#[test]
fn settings_is_reached_from_the_menu_on_a_phone() {
    let mut run = Run::start_at(540, 1200, 210);
    assert!(!has(&run, &settings_row()));
    run.touch(&Press::App(AppPress::More));
    assert_eq!(run.sheets(), 1);
    run.touch(&settings_row());
    assert_eq!(run.page(), settings_page());
    assert_eq!(run.sheets(), 0);
}

/// Invariant: Back with the menu open puts the menu away and leaves the page.
/// Regression: Back goes to the page before while the menu stays up, or leaves the menu over the page it was opened on.
/// Owner: app
#[test]
fn back_puts_only_the_menu_away() {
    let mut run = Run::start_at(540, 1200, 210);
    run.touch(&Press::App(AppPress::More));
    run.input(Input::Back);
    assert_eq!(run.sheets(), 0);
    run.touch(&Press::App(AppPress::More));
    run.touch(&settings_row());
    run.touch(&Press::App(AppPress::More));
    run.input(Input::Back);
    assert_eq!(run.sheets(), 0);
    assert_eq!(run.page(), settings_page());
}

/// Invariant: On the small panel off Home the bar has no power button, and the menu's last row is Power off, which puts the menu away and shows the Power sheet.
/// Regression: The power button stays on the small panel's bar, or the menu's press leaves the menu up under the Power sheet.
/// Owner: app
#[test]
fn the_small_panels_menu_ends_with_power_off() {
    let mut run = at_settings();
    let power = Press::App(AppPress::Power);
    assert!(!has(&run, &power));
    run.touch(&Press::App(AppPress::More));
    assert!(has(&run, &power));
    assert!(!has(&run, &settings_row()));
    run.touch(&power);
    assert_eq!(run.sheets(), 1);
}

fn vaults_list_page() -> (&'static str, u32) {
    let a = faraday_vaults::ANCHORS[0];
    (a.scope, a.n)
}

fn at_create() -> Run {
    let mut run = Run::start();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    ))));
    run.touch(&Press::Vaults(faraday_vaults::Press::List(
        faraday_vault_list::Press::Create,
    )));
    run
}

fn create_is_up(run: &Run) -> bool {
    let create = Press::Vaults(faraday_vaults::Press::List(
        faraday_vault_list::Press::Create,
    ));
    !run.runtime.hits().iter().any(|h| h.press == create)
}

/// Invariant: Characters typed on a vault page reach the vault owner: a character typed on the vault list's Create form changes what is drawn.
/// Regression: Typed keys reached no vault page, so no passphrase or field of a vault page could be typed on the device.
/// Owner: app
#[test]
fn typed_characters_reach_the_vault_pages() {
    let mut run = at_create();
    let before = run.last.clone();
    run.input(Input::Key(faraday_port::event::Key::Char('a')));
    assert_ne!(run.last, before);
}

/// Invariant: Leaving the vault pages by Back tells the vault owner, so Create's form is gone when Vaults is opened again.
/// Regression: The frame never sent the vault owner Notice::Left, so a vault page's secrets and codes stayed held and came back on screen with no new device check.
/// Owner: app
#[test]
fn back_from_a_vault_page_tells_the_vault_owner() {
    let mut run = at_create();
    assert!(create_is_up(&run));
    run.input(Input::Back);
    let home = faraday_home::ANCHORS[0];
    assert_eq!(run.page(), (home.scope, home.n));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    ))));
    assert_eq!(run.page(), vaults_list_page());
    assert!(!create_is_up(&run));
}
