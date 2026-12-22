//! The Starter product's frame and its mode, run as the window runs it: what a person does on the
//! Starter's own pages and at its Demo card, by drawn presses and keys, and what they then see.

use std::path::Path;
use std::sync::Arc;

use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_organisms::Pressed;
use faraday_port::event::{Event, Input, Key, SystemFact, TouchPhase};
use faraday_port::system::SystemAsk;
use faraday_port::values::Point;
use faraday_port::{Adapters, Ask, Effect, Waker};
use faraday_runtime::{Runtime, Workers};

use crate::{Press, Starter, StarterOptions};

mod bitlocker;
mod check_stick;
mod demo_keys;
mod demo_scope;
mod frame_bar;
mod frame_keys;
mod guides;
mod kept_place;
mod let_through;
// Marked again so the layer lint reads it as test-only: it finds the make flow's Continue.
#[cfg(test)]
mod make_stick;
mod mode;
mod restart_sheet;
mod templates;
mod transfer;

struct NoWake;

impl Waker for NoWake {
    fn wake(&self) {}
}

fn options() -> StarterOptions {
    StarterOptions::plain()
}

/// The Starter's runtime on a 1280 by 800 window at 160 dpi, with the fixture adapters.
struct Run {
    runtime: Runtime<Starter>,
    fixtures: Fixtures,
    /// Each restart the computer was asked for, in order: from the stick, or into its firmware.
    restarts: Vec<&'static str>,
}

impl Run {
    fn start() -> Run {
        Run::start_with(Fixtures::starter(Path::new("")))
    }

    /// Started where the Demo's sticks cannot be prepared.
    fn start_sticks_refused() -> Run {
        let mut fixtures = Fixtures::starter(Path::new(""));
        fixtures.sticks_refused();
        Run::start_with(fixtures)
    }

    /// Started on a window of `width` by `height` pixels at `dpi`.
    fn start_at(width: u16, height: u16, dpi: u16) -> Run {
        let mut fixtures = Fixtures::starter(Path::new(""));
        fixtures.display_of(width, height, dpi);
        let runtime = Runtime::new(Starter::new(options()), Arc::new(NoWake), Workers::Inline);
        let mut run = Run {
            runtime,
            fixtures,
            restarts: Vec::new(),
        };
        run.settle();
        run
    }

    fn start_with(mut fixtures: Fixtures) -> Run {
        fixtures.display_of(1280, 800, 160);
        let runtime = Runtime::new(Starter::new(options()), Arc::new(NoWake), Workers::Inline);
        let mut run = Run {
            runtime,
            fixtures,
            restarts: Vec::new(),
        };
        run.settle();
        run
    }

    /// Hands one effect to the adapters, noting a restart it asks for.
    fn carry(&mut self, effect: Effect) {
        match &effect {
            Effect::Ask(_, Ask::System(SystemAsk::RestartFromStick { .. })) => {
                self.restarts.push("stick");
            }
            Effect::Ask(_, Ask::System(SystemAsk::RestartIntoFirmware)) => {
                self.restarts.push("firmware");
            }
            _ => {}
        }
        self.fixtures.carry(effect);
    }

    fn settle(&mut self) {
        for _ in 0..10_000 {
            let mut moved = false;
            while let Some(event) = self.fixtures.poll() {
                moved = true;
                for effect in self.runtime.event(event) {
                    self.carry(effect);
                }
            }
            for effect in self.runtime.woken() {
                moved = true;
                self.carry(effect);
            }
            if !moved {
                break;
            }
        }
        // The frame drawn, so its hits are the ones a touch meets.
        if let Some(f) = self.runtime.frame() {
            self.fixtures.present(&f);
        }
    }

    /// Whether a control of the top layer sends a press that `is`.
    fn on_screen_where(&self, is: impl Fn(&Press) -> bool) -> bool {
        let top = self.runtime.hits().iter().map(|h| h.layer).max();
        self.runtime
            .hits()
            .iter()
            .any(|h| Some(h.layer) == top && is(&h.press))
    }

    /// Touches the control of the top layer that sends a press that `is`.
    fn touch_where(&mut self, is: impl Fn(&Press) -> bool) {
        let hit = self
            .runtime
            .hits()
            .iter()
            .filter(|h| is(&h.press))
            .max_by_key(|h| h.layer);
        let Some(hit) = hit else {
            let kinds: Vec<_> = self
                .runtime
                .hits()
                .iter()
                .map(|h| (h.layer, h.press.kind()))
                .collect();
            panic!("the control is not on the screen: {kinds:?}")
        };
        let at = Point {
            x: hit.rect.x + hit.rect.w / 2,
            y: hit.rect.y + hit.rect.h / 2,
        };
        self.fixtures.input(&[Scripted::Touch(at)]);
        self.settle();
    }

    /// Holds the control of the top layer that sends a press that `is` down until its hold is
    /// full, then lets go.
    fn hold_where(&mut self, is: impl Fn(&Press) -> bool) {
        let hit = self
            .runtime
            .hits()
            .iter()
            .filter(|h| is(&h.press))
            .max_by_key(|h| h.layer)
            .map(|h| h.rect);
        let Some(rect) = hit else {
            panic!("the hold is not on the screen")
        };
        let at = Point {
            x: rect.x + rect.w / 2,
            y: rect.y + rect.h / 2,
        };
        let touch = |phase| Event::Input(Input::Touch { at, phase });
        for effect in self.runtime.event(touch(TouchPhase::Down)) {
            self.carry(effect);
        }
        for _ in 0..30 {
            self.fixtures.advance(100);
            self.settle();
        }
        for effect in self.runtime.event(touch(TouchPhase::Up)) {
            self.carry(effect);
        }
        self.fixtures.advance(0);
        self.settle();
    }

    /// The Starter's operating system tells a fact, as the system adapter does.
    fn tell(&mut self, fact: SystemFact) {
        self.fixtures.input(&[Scripted::System(fact)]);
        self.settle();
    }

    /// Presses a key of the keyboard.
    fn key(&mut self, key: Key) {
        self.fixtures.input(&[Scripted::Key(key)]);
        self.settle();
    }

    /// The window's close, as its adapter reports it.
    fn close(&mut self) {
        for effect in self.runtime.event(Event::CloseAsked) {
            self.carry(effect);
        }
        self.settle();
    }

    /// The mouse's forward button, as the window's adapter reports it.
    fn forward(&mut self) {
        for effect in self.runtime.event(Event::Input(Input::Forward)) {
            self.carry(effect);
        }
        self.settle();
    }

    /// From here on the frames record what they draw, for [`Run::texts`].
    #[expect(
        clippy::disallowed_methods,
        reason = "a test reads the lines a person reads, which a run does not keep"
    )]
    fn record_ink(&mut self) {
        self.runtime.record_ink(true);
    }

    /// The lines of text the frame on the window draws.
    fn texts(&self) -> Vec<String> {
        faraday_app_test::ink_texts(self.runtime.seen().ink)
    }

    /// Whether the window says `line` filled with `with`, on one line or wrapped.
    fn says(&self, line: &str, with: &str) -> bool {
        let line = faraday_port::Text::fill(line, &[with]);
        self.texts().join(" ").contains(line.as_str())
    }

    /// Whether a page of Faraday Demo is the one shown, which the Starter's own pages are not.
    fn demo_shown(&self) -> bool {
        self.on_screen_where(|p| matches!(p, Press::App(_)))
    }
}
