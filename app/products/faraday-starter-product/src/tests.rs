//! The Starter product's frame and its mode, run as the window runs it: what a person does on the
//! Starter's own pages and at its Demo card, by drawn presses and keys, and what they then see.

use std::path::Path;
use std::sync::Arc;

use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_port::event::{Event, Key};
use faraday_port::values::Point;
use faraday_port::{Adapters, Waker};
use faraday_runtime::{Runtime, Workers};

use crate::{Press, Starter, StarterOptions};

mod demo_scope;
mod frame_keys;
mod mode;

struct NoWake;

impl Waker for NoWake {
    fn wake(&self) {}
}

fn options() -> StarterOptions {
    StarterOptions {
        uninstall: false,
        image: None,
    }
}

/// The Starter's runtime on a 1280 by 800 window at 160 dpi, with the fixture adapters.
struct Run {
    runtime: Runtime<Starter>,
    fixtures: Fixtures,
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

    fn start_with(mut fixtures: Fixtures) -> Run {
        fixtures.display_of(1280, 800, 160);
        let runtime = Runtime::new(Starter::new(options()), Arc::new(NoWake), Workers::Inline);
        let mut run = Run { runtime, fixtures };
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
            panic!("the control is not on the screen")
        };
        let at = Point {
            x: hit.rect.x + hit.rect.w / 2,
            y: hit.rect.y + hit.rect.h / 2,
        };
        self.fixtures.input(&[Scripted::Touch(at)]);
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
            self.fixtures.carry(effect);
        }
        self.settle();
    }

    /// Whether a page of Faraday Demo is the one shown, which the Starter's own pages are not.
    fn demo_shown(&self) -> bool {
        self.on_screen_where(|p| matches!(p, Press::App(_)))
    }
}
