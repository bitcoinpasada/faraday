//! The top app bar's menus and the sidebar's lock tag, pressed through the device product's frame
//! over the fixture adapters as a person presses them: the power button's menu (Lock, Restart,
//! Power off; F304), the mode pill and its sheet (`docs/MODES.md` §3), and the tag that says the
//! idle lock is held (`docs/LAYOUT.md` §3).

use faraday_port::event::{Input, Key};
use faraday_strings::EN;

use super::lock_truth::after_the_lock_at;
use super::{AppPress, Press, Run, create_press, has, settings_page, settings_row};

/// The windows that carry the power button: the rail's, the sidebar's and the phone's bar.
const WINDOWS: [(u16, u16, u16); 3] = [(1024, 600, 170), (1920, 1080, 160), (1080, 2400, 420)];
/// The windows with the rail or the sidebar, which carry the navigation's Settings.
const SIDE: [(u16, u16, u16); 2] = [(1024, 600, 170), (1920, 1080, 160)];

fn power_button() -> Press {
    Press::App(AppPress::PowerMenu)
}

fn power_off() -> Press {
    Press::App(AppPress::Power)
}

fn lock() -> Press {
    Press::App(AppPress::Lock)
}

fn mode_pill() -> Press {
    Press::App(AppPress::ModeMenu)
}

fn mode(m: faraday_settings::ModeAsked) -> Press {
    Press::Settings(faraday_settings::Press::ModeAsk(m))
}

/// Make a new wallet begun on a window of `size` with a kind chosen: its keys are kept nowhere, so
/// the idle lock holds off and a Lock would ask first.
fn making_a_wallet(size: (u16, u16, u16)) -> Run {
    use faraday_create::{NewKind, Press as C};
    let mut run = Run::start_at(size.0, size.1, size.2);
    run.watch_text();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    run.rest();
    for p in [
        C::Vault(faraday_present::vault_first::VaultPress::No),
        C::Kind(NewKind::NativeSegwit.index()),
    ] {
        let press = create_press(p);
        run.scroll_to(&press);
        run.touch(&press);
        run.rest();
    }
    run
}

/// A process started in Testnet on a window of `size`: Settings opened from the navigation, the
/// mode asked and the lock it asks for pressed, as a person changes the mode.
fn in_testnet(size: (u16, u16, u16)) -> Run {
    let mut run = Run::start_at(size.0, size.1, size.2);
    // On the phone's bar Settings is the ⋮ menu's row.
    if !has(&run, &settings_row()) {
        run.touch(&Press::App(AppPress::More));
    }
    run.touch(&settings_row());
    run.touch(&mode(faraday_settings::ModeAsked::Testnet));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Lock,
    ))));
    after_the_lock_at(&run, None, size)
}

/// Invariant: On every window with the power button, a press on it opens its menu, which holds Power off and no Lock while nothing is held, and Power off puts the menu away and shows the Power sheet; the menu's rows are not on the bar before the press.
/// Regression: The power button opened the Power sheet at once, so Lock, which the sheet does not offer, was out of reach on a wide window.
/// Owner: app
#[test]
fn the_power_button_opens_a_menu_with_power_off() {
    for size in WINDOWS {
        let mut run = Run::start_at(size.0, size.1, size.2);
        assert!(
            has(&run, &power_button()),
            "the button is drawn at {size:?}"
        );
        assert!(
            !has(&run, &power_off()),
            "its rows are not drawn at {size:?}"
        );
        run.touch(&power_button());
        assert_eq!(run.sheets(), 1, "the menu stands at {size:?}");
        // The menu is a sheet on the small panel and comes up over 600 ms: read it as a person
        // does, once it stands.
        run.after_the_slide();
        assert!(has(&run, &power_off()), "Power off is a row at {size:?}");
        assert!(!has(&run, &lock()), "nothing is held at {size:?}");
        run.touch(&power_off());
        assert_eq!(
            run.sheets(),
            1,
            "the Power sheet replaced the menu at {size:?}"
        );
        run.input(Input::Back);
        assert_eq!(
            run.sheets(),
            0,
            "Back puts the Power sheet away at {size:?}"
        );
    }
}

/// Invariant: While something is held, over a step flow too, the power button's menu on every window with it has Lock, and Lock asks first: the Lock sheet comes up with the menu gone and nothing is locked until it is answered.
/// Regression: A wide window over Make a new wallet had no Lock control at all: the Power sheet offered none and the bar had no ⋮.
/// Owner: app
#[test]
fn lock_is_in_the_power_menu_while_something_is_held() {
    for size in WINDOWS {
        let mut run = making_a_wallet(size);
        run.touch(&power_button());
        run.after_the_slide();
        assert!(has(&run, &lock()), "Lock is a row at {size:?}");
        run.touch(&lock());
        assert_eq!(run.sheets(), 1, "the Lock sheet asks at {size:?}");
        assert!(
            run.fixtures.kept().is_none(),
            "nothing is locked at {size:?}"
        );
        run.input(Input::Back);
        assert_eq!(run.sheets(), 0, "Back puts the Lock sheet away at {size:?}");
    }
}

/// Invariant: Back and Escape put the power button's menu away and leave the page where it was; the press that opened it does not open it twice.
/// Regression: The menu stood over the page with no way out but a row.
/// Owner: app
#[test]
fn escape_and_back_put_the_power_menu_away() {
    for leave in [Input::Back, Input::Key(Key::Escape)] {
        let mut run = Run::start_at(1024, 600, 170);
        let page = run.page();
        run.touch(&power_button());
        assert_eq!(run.sheets(), 1);
        run.input(leave);
        assert_eq!(run.sheets(), 0, "{leave:?} puts the menu away");
        assert_eq!(run.page(), page, "the page stays");
    }
}

/// Invariant: A press on a destination with the power button's menu open puts the menu away and opens the destination.
/// Regression: The menu stayed up under the page it was opened over.
/// Owner: app
#[test]
fn the_menu_goes_when_a_destination_is_pressed() {
    let mut run = Run::start_at(1024, 600, 170);
    run.touch(&power_button());
    // Only the menu's layer takes presses while it stands: Back first, then the destination.
    run.input(Input::Back);
    run.touch(&settings_row());
    assert_eq!(run.sheets(), 0);
    assert_eq!(run.page(), settings_page());
}

/// Invariant: Make a new wallet with its keys kept nowhere puts the tag "Auto-lock off until backed up" at the sidebar's foot, and nothing else does: it is gone before the wallet is begun, and the rail, which has no tag, draws none.
/// Regression: The sidebar's lock tag was never filled, so a held idle lock told the person nothing.
/// Owner: app
#[test]
fn the_sidebar_tags_a_held_idle_lock() {
    let mut run = Run::start_at(1920, 1080, 160);
    run.watch_text();
    assert!(
        !run.texts().iter().any(|t| t == EN.lock_held_pill),
        "none before"
    );
    let run = making_a_wallet((1920, 1080, 160));
    assert!(
        run.texts().iter().any(|t| t == EN.lock_held_pill),
        "the tag stands while the keys are kept nowhere: {:?}",
        run.texts()
    );
    let rail = making_a_wallet((1024, 600, 170));
    assert!(
        !rail.texts().iter().any(|t| t == EN.lock_held_pill),
        "the rail has no tag"
    );
}

/// Invariant: Off mainnet the bar draws the mode pill, which opens the mode sheet: a row for each mode the app offers, the one in use ticked and the others pressable, and Not now putting the sheet away; on mainnet no pill is drawn.
/// Regression: The bar's pill had no hit target and the mode sheet was not built, so the mode could be changed only from Settings.
/// Owner: app
#[test]
fn the_mode_pill_opens_the_mode_sheet() {
    for size in WINDOWS {
        let mainnet = Run::start_at(size.0, size.1, size.2);
        assert!(
            !has(&mainnet, &mode_pill()),
            "no pill on mainnet at {size:?}"
        );
        let mut run = in_testnet(size);
        assert!(has(&run, &mode_pill()), "the pill is drawn at {size:?}");
        run.touch(&mode_pill());
        assert_eq!(run.sheets(), 1, "the sheet stands at {size:?}");
        run.after_the_slide();
        assert!(
            has(&run, &mode(faraday_settings::ModeAsked::Mainnet)),
            "Mainnet is a row at {size:?}"
        );
        // Not now puts it away.
        run.touch(&Press::App(AppPress::Back));
        assert_eq!(run.sheets(), 0, "Not now at {size:?}");
        // A row asks: the Lock sheet comes up, since a change of mode locks.
        run.touch(&mode_pill());
        run.touch(&mode(faraday_settings::ModeAsked::Mainnet));
        assert_eq!(run.sheets(), 1, "the Lock sheet asks at {size:?}");
        assert!(
            run.fixtures.kept().is_none(),
            "nothing is locked at {size:?}"
        );
    }
}

/// Invariant: Over the mode sheet the rail's and the sidebar's destinations take no press, and the pill's press with the sheet up does not open it twice.
/// Regression: A second press on the pill stacked a second sheet.
/// Owner: app
#[test]
fn the_mode_sheet_stands_alone() {
    for size in SIDE {
        let mut run = in_testnet(size);
        run.touch(&mode_pill());
        assert_eq!(run.sheets(), 1);
        assert!(
            !has(&run, &settings_row()),
            "the navigation is under the sheet at {size:?}"
        );
    }
}
