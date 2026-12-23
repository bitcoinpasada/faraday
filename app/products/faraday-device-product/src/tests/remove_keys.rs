//! Settings' Remove every key, driven as a person drives it: the button on Settings' Lock and
//! power card, the sheet it opens while a key is kept nowhere else, and the sheet's hold.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press.

use faraday_port::event::{Input, Key, TouchPhase};
use faraday_strings::{EN, fill};

use super::{Page, Run, has, settings_page, with_the_key_loaded};
use crate::{AppPress, Press};

pub(super) fn remove_every() -> Press {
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

pub(super) fn power(press: faraday_power::Press) -> Press {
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
    pub(super) fn hold(&mut self, press: &Press) {
        self.scroll_to(press);
        // A sheet taller than a wide window scrolls inside, under the wheel turned over it.
        for _ in 0..40 {
            if self.runtime.hits().iter().any(|h| h.press == *press) {
                break;
            }
            self.input(Input::Wheel {
                at: faraday_port::values::Point {
                    x: i32::from(self.size.0) / 2,
                    y: i32::from(self.size.1) / 2,
                },
                dx: 0,
                dy: 40,
            });
            for _ in 0..4 {
                self.fixtures.advance(100);
                self.settle();
            }
        }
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
    run.after_the_slide();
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

    // A tap on the hold keeps the key and the sheet.
    run.touch(&remove_every());
    run.touch(&hold);
    assert_eq!(run.sheets(), 1, "a tap leaves the sheet up");
    assert!(has(&run, &hold));
    run.touch(&power(faraday_power::Press::Away));
    assert!(run.texts().contains(&loaded(1)), "{:?}", run.texts());

    // The hold removes every key: Settings draws neither Remove every key nor Lock.
    run.touch(&remove_every());
    run.hold(&hold);
    assert_eq!(run.sheets(), 0);
    assert!(run.texts().contains(&loaded(0)), "{:?}", run.texts());
    assert!(!has(&run, &remove_every()));
    assert!(!has(&run, &Press::Settings(faraday_settings::Press::Lock)));
}

/// Time passes until the idle warning stands over the Remove every key sheet: a sheet is up and
/// the sheet's hold is not drawn.
fn warned(run: &mut Run, hold: &Press) {
    for _ in 0..90 {
        if run.sheets() > 0 && !has(run, hold) {
            break;
        }
        run.fixtures.advance(60_000);
        run.settle();
    }
    assert!(
        run.sheets() > 0 && !has(run, hold),
        "the idle warning came over the sheet"
    );
}

/// Invariant: The idle warning comes over the Remove every key sheet, takes the next key, or Back, and puts itself away with the sheet back under it, and Cancel then leaves no sheet and the key loaded.
/// Regression: The sheet stood in the Lock sheet's place above the idle warning, so the warning over it took no key and Back took the wrong sheet away.
/// Owner: app
#[test]
fn the_idle_warning_over_remove_every_key_takes_a_key_and_gives_the_sheet_back() {
    let mut run = at_settings_with_a_key();
    let hold = power(faraday_power::Press::RemoveKeys);
    run.touch(&remove_every());
    assert_eq!(run.sheets(), 1);
    warned(&mut run, &hold);
    run.input(Input::Key(Key::Char('a')));
    run.rest();
    assert_eq!(run.sheets(), 1, "the warning took the key and went");
    assert!(has(&run, &hold), "the Remove every key sheet is back");

    // Back puts the warning away the same way.
    run.fixtures.advance(1_000);
    run.settle();
    warned(&mut run, &hold);
    run.input(Input::Back);
    run.rest();
    assert_eq!(run.sheets(), 1, "Back took the warning away");
    assert!(has(&run, &hold), "the Remove every key sheet is back");

    run.touch(&power(faraday_power::Press::Away));
    assert_eq!(run.sheets(), 0);
    assert!(run.texts().contains(&loaded(1)), "{:?}", run.texts());
}
