//! Settings' Remove every key, driven as a person drives it: the button on Settings' Lock and
//! power card, the sheet it opens while a key is kept nowhere else, and the sheet's hold.

use faraday_port::event::{Input, Key, TouchPhase};
use faraday_strings::{EN, fill};

use super::{Page, Run, has, settings_page, with_the_key_loaded};
use crate::{AppPress, Press};

fn remove_every() -> Press {
    Press::Settings(faraday_settings::Press::RemoveEvery)
}

/// Settings' line of how many keys are loaded, for `n` keys.
fn loaded(n: usize) -> String {
    let noun = if n == 1 {
        EN.settings_key
    } else {
        EN.settings_keys
    };
    fill(EN.settings_loaded, &[&n.to_string(), noun])
}

fn power(press: faraday_power::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Power(press)))
}

/// A key typed in on Add key, kept nowhere else, and Settings open.
fn at_settings_with_a_key() -> Run {
    let mut run = with_the_key_loaded();
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Settings),
    ))));
    assert_eq!(run.page(), settings_page());
    run.watch_text();
    run
}

impl Run {
    /// Holds the top layer's drawn control that sends `press` down until its hold is full, then
    /// lets go.
    fn hold(&mut self, press: &Press) {
        self.scroll_to(press);
        let top = self.runtime.hits().iter().map(|h| h.layer).max();
        let rect = self
            .runtime
            .hits()
            .iter()
            .find(|h| Some(h.layer) == top && h.press == *press)
            .map(|h| h.rect)
            .unwrap_or_else(|| panic!("the hold is not on the screen"));
        let at = faraday_port::values::Point {
            x: rect.x + rect.w / 2,
            y: rect.y + rect.h / 2,
        };
        self.input(Input::Touch {
            at,
            phase: TouchPhase::Down,
        });
        for _ in 0..30 {
            self.fixtures.advance(100);
            self.settle();
        }
        self.input(Input::Touch {
            at,
            phase: TouchPhase::Up,
        });
        self.rest();
    }
}

/// Invariant: Remove every key, with a key kept nowhere else, opens a sheet that names the key as kept nowhere else; Cancel and Escape put it away with the key still loaded, and only its hold held to the end removes every key.
/// Regression: Remove every key was not drawn on Settings, or removed a key kept nowhere else at one press, or a way out of its sheet removed the key.
/// Owner: app
#[test]
fn remove_every_key_asks_for_a_key_kept_nowhere_else_and_its_hold_removes_them() {
    let mut run = at_settings_with_a_key();
    let hold = power(faraday_power::Press::RemoveKeys);

    // Cancel keeps the key.
    run.touch(&remove_every());
    assert_eq!(run.sheets(), 1);
    assert!(has(&run, &hold));
    let texts = run.texts();
    assert!(texts.iter().any(|t| t == EN.settings_remove_every_line));
    assert!(
        texts
            .iter()
            .any(|t| t.ends_with(EN.vaults_nowhere_else) && t.contains(" \u{b7} ")),
        "the key is named as kept nowhere else: {texts:?}"
    );
    run.touch(&power(faraday_power::Press::Away));
    assert_eq!(run.sheets(), 0);
    assert!(has(&run, &remove_every()));

    // Escape keeps the key.
    run.touch(&remove_every());
    assert_eq!(run.sheets(), 1);
    run.input(Input::Key(Key::Escape));
    assert_eq!(run.sheets(), 0);
    assert!(has(&run, &remove_every()));
    assert!(run.texts().contains(&loaded(1)));

    // The hold removes every key: Settings draws neither Remove every key nor Lock.
    run.touch(&remove_every());
    run.hold(&hold);
    assert_eq!(run.sheets(), 0);
    assert!(run.texts().contains(&loaded(0)), "{:?}", run.texts());
    assert!(!has(&run, &remove_every()));
    assert!(!has(&run, &Press::Settings(faraday_settings::Press::Lock)));
}
