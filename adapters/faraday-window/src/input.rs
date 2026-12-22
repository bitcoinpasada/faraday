//! The window's input as the port's input events: the mouse as a finger,
//! a touchscreen's first finger, the wheel and two-finger scrolling, the
//! keyboard, and the mouse's back and forward buttons.
//!
//! A finger on a touchscreen is one press, as on the device's panel.
//! Some systems also move the pointer with it and make mouse presses of
//! it (Windows makes a left press and release of a touch, X11 moves the
//! pointer to the first finger), which would press a second time: while
//! a finger is down, and for [`FINGER_ECHO`] after it lifts, the left
//! button and the pointer's moves are the finger's echo and make nothing.

use std::time::{Duration, Instant};

use faraday_port::event::{Input, Key, TouchPhase};
use faraday_port::values::Point;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{Key as WinitKey, NamedKey};

/// The pointer and keyboard state between window events.
#[derive(Debug, Default)]
pub struct Pointer {
    /// Where the pointer is, in the window's pixels.
    pub cursor: (u16, u16),
    /// The left button, or a finger, is down.
    pub pressed: bool,
    /// The finger pressing, on a touchscreen.
    finger: Option<u64>,
    /// When the last finger lifted: the mouse presses the system makes
    /// of it come up to [`FINGER_ECHO`] later.
    finger_up: Option<Instant>,
    /// Scrolling not yet sent: less than a pixel.
    wheel: f32,
    /// The same across.
    wheel_x: f32,
    /// Shift is held.
    shift: bool,
    /// Ctrl is held: Ctrl+A is [`Key::SelectAll`], as Shift+Tab is
    /// [`Key::BackTab`].
    ctrl: bool,
    /// Ctrl is held, or Command on macOS: with V it is [`Key::Paste`].
    command: bool,
}

/// How long after a finger lifts a left press is the system's copy of
/// the touch rather than the mouse's.
pub const FINGER_ECHO: Duration = Duration::from_millis(500);

impl Pointer {
    /// A pointer at the window's corner, nothing pressed.
    pub fn new() -> Pointer {
        Pointer::default()
    }

    /// Whether the left button and the pointer's moves at `now` are a
    /// finger's echo: a finger is down, or lifted less than
    /// [`FINGER_ECHO`] ago. A lookup.
    pub fn finger_echo(&self, now: Instant) -> bool {
        self.finger.is_some()
            || self
                .finger_up
                .is_some_and(|t| now.saturating_duration_since(t) < FINGER_ECHO)
    }

    /// Whether `event` is a mouse event the system made of a finger
    /// ([`Pointer::finger_echo`]), which the window does not act on
    /// either (a press on the top strip's room). A lookup.
    pub fn is_echo(&self, event: &WindowEvent) -> bool {
        matches!(
            event,
            WindowEvent::CursorMoved { .. }
                | WindowEvent::MouseInput {
                    button: MouseButton::Left,
                    ..
                }
        ) && self.finger_echo(Instant::now())
    }

    /// Finger `id` on a touchscreen at `p`, in the window's pixels, at
    /// `now`: the first finger down is the press and its moves and lift
    /// follow; other fingers make nothing, as on the device's panel.
    pub fn finger(
        &mut self,
        id: u64,
        phase: TouchPhase,
        p: (u16, u16),
        now: Instant,
    ) -> Vec<Input> {
        let ours = self.finger == Some(id);
        match phase {
            TouchPhase::Down if self.finger.is_none() => {
                self.finger = Some(id);
                self.pressed = true;
            }
            TouchPhase::Move if ours && p != self.cursor => {}
            TouchPhase::Up if ours => {
                self.finger = None;
                self.finger_up = Some(now);
                self.pressed = false;
            }
            _ => return Vec::new(),
        }
        self.cursor = p;
        vec![touch(p, phase)]
    }

    /// The wheel turned, or two fingers moved, by `delta`; `ended` when
    /// the fingers lifted. What is less than a pixel is kept for the next.
    fn scroll(&mut self, delta: &MouseScrollDelta, ended: bool) -> Vec<Input> {
        let mut out = Vec::new();
        // The port's scroll is pixels the content moves up;
        // winit's positive is a wheel turned away or two fingers
        // moved up, which move the content down. A wheel notch
        // is 48 pixels, as on the stick, and glides; two fingers
        // move the content with them and coast when they lift.
        let at = point(self.cursor);
        let (dx, dy, notched) = match delta {
            MouseScrollDelta::LineDelta(x, lines) => (-x * 48.0, -lines * 48.0, true),
            MouseScrollDelta::PixelDelta(p) => (-(p.x as f32), -(p.y as f32), false),
        };
        // Shift with a wheel turns it across (a trackpad has a sideways of its own).
        let (dx, dy) = if self.shift && notched && dx == 0.0 {
            (dy, 0.0)
        } else {
            (dx, dy)
        };
        self.wheel += dy;
        self.wheel_x += dx;
        let whole = self.wheel.round();
        self.wheel -= whole;
        let whole_x = self.wheel_x.round();
        self.wheel_x -= whole_x;
        if whole != 0.0 || whole_x != 0.0 {
            let dx = whole_x.clamp(-32768.0, 32767.0) as i16;
            let dy = whole.clamp(-32768.0, 32767.0) as i16;
            out.push(if notched {
                Input::Wheel { at, dx, dy }
            } else {
                Input::Scroll { at, dx, dy }
            });
        }
        if !notched && ended {
            self.wheel = 0.0;
            self.wheel_x = 0.0;
            out.push(Input::ScrollEnd { at });
        }
        out
    }

    /// The input events `event` makes, in the order they are sent. Events the
    /// window itself handles (closing, resizing, redrawing, a drop) make
    /// none.
    pub fn translate(&mut self, event: &WindowEvent) -> Vec<Input> {
        let mut out = Vec::new();
        match event {
            // The pointer and the left button the system works with a
            // finger: the finger's own events say what it does.
            WindowEvent::CursorMoved { .. }
            | WindowEvent::MouseInput {
                button: MouseButton::Left,
                ..
            } if self.finger_echo(Instant::now()) => {}
            WindowEvent::CursorMoved { position, .. } => {
                let p = (
                    position.x.clamp(0.0, 65535.0) as u16,
                    position.y.clamp(0.0, 65535.0) as u16,
                );
                let moved = p != self.cursor;
                self.cursor = p;
                if self.pressed && moved {
                    out.push(touch(p, TouchPhase::Move));
                } else if moved {
                    out.push(Input::Hover(Some(point(p))));
                }
            }
            WindowEvent::CursorLeft { .. } => {
                if !self.pressed {
                    out.push(Input::Hover(None));
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => match state {
                ElementState::Pressed => {
                    self.pressed = true;
                    out.push(touch(self.cursor, TouchPhase::Down));
                }
                ElementState::Released => {
                    if self.pressed {
                        self.pressed = false;
                        out.push(touch(self.cursor, TouchPhase::Up));
                    }
                }
            },
            WindowEvent::Focused(false) => {
                if self.pressed {
                    self.pressed = false;
                    out.push(touch(self.cursor, TouchPhase::Up));
                }
                // A finger down is lifted with it: its own lift, later,
                // makes nothing more.
                if self.finger.take().is_some() {
                    self.finger_up = Some(Instant::now());
                }
                out.push(Input::Focus(false));
            }
            WindowEvent::Focused(true) => out.push(Input::Focus(true)),
            // A finger on a touchscreen presses as on the device's panel.
            WindowEvent::Touch(t) => {
                use winit::event::TouchPhase as T;
                let p = (
                    t.location.x.clamp(0.0, 65535.0) as u16,
                    t.location.y.clamp(0.0, 65535.0) as u16,
                );
                let phase = match t.phase {
                    T::Started => TouchPhase::Down,
                    T::Moved => TouchPhase::Move,
                    T::Ended | T::Cancelled => TouchPhase::Up,
                };
                return self.finger(t.id, phase, p, Instant::now());
            }
            WindowEvent::MouseWheel { delta, phase, .. } => {
                return self.scroll(delta, *phase == winit::event::TouchPhase::Ended);
            }
            WindowEvent::ModifiersChanged(m) => {
                let shift = m.state().shift_key();
                if shift != self.shift {
                    self.shift = shift;
                    out.push(Input::Shift { held: shift });
                }
                self.ctrl = m.state().control_key();
                self.command = self.ctrl || (cfg!(target_os = "macos") && m.state().super_key());
            }
            // The mouse's back and forward buttons.
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Back,
                ..
            } => out.push(Input::Back),
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Forward,
                ..
            } => out.push(Input::Forward),
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state != ElementState::Pressed {
                    return out;
                }
                let Some(key) = map_key(&event.logical_key) else {
                    return out;
                };
                let key = if key == Key::Tab && self.shift {
                    Key::BackTab
                } else if self.ctrl && matches!(key, Key::Char('a' | 'A')) {
                    Key::SelectAll
                } else if self.command && matches!(key, Key::Char('v' | 'V')) {
                    Key::Paste
                } else {
                    key
                };
                out.push(Input::Key(key));
            }
            _ => {}
        }
        out
    }
}

/// The port's key for a key winit names, when it has one.
pub fn map_key(key: &WinitKey) -> Option<Key> {
    match key {
        WinitKey::Named(NamedKey::Backspace) => Some(Key::Backspace),
        WinitKey::Named(NamedKey::Delete) => Some(Key::Delete),
        WinitKey::Named(NamedKey::Enter) => Some(Key::Enter),
        WinitKey::Named(NamedKey::Escape) => Some(Key::Escape),
        WinitKey::Named(NamedKey::ArrowUp) => Some(Key::Up),
        WinitKey::Named(NamedKey::ArrowDown) => Some(Key::Down),
        WinitKey::Named(NamedKey::ArrowLeft) => Some(Key::Left),
        WinitKey::Named(NamedKey::ArrowRight) => Some(Key::Right),
        WinitKey::Named(NamedKey::Home) => Some(Key::Home),
        WinitKey::Named(NamedKey::End) => Some(Key::End),
        WinitKey::Named(NamedKey::Tab) => Some(Key::Tab),
        WinitKey::Named(NamedKey::F1) => Some(Key::Help),
        WinitKey::Named(NamedKey::Space) => Some(Key::Char(' ')),
        WinitKey::Character(s) => {
            let mut chars = s.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if !c.is_control() => Some(Key::Char(c)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The window's pixel `p` as the port's point.
fn point(p: (u16, u16)) -> Point {
    Point {
        x: i32::from(p.0),
        y: i32::from(p.1),
    }
}

/// A press, move or lift at the window's pixel `p`.
fn touch(p: (u16, u16), phase: TouchPhase) -> Input {
    Input::Touch {
        at: point(p),
        phase,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::dpi::PhysicalPosition;

    fn at(x: u16, y: u16, phase: TouchPhase) -> Vec<Input> {
        vec![touch((x, y), phase)]
    }

    /// Invariant: A finger on a touchscreen presses once as the device's panel does, and a second finger makes nothing.
    /// Regression: Every finger presses, so two fingers on the glass press twice and the page jumps (main cafdf37c7)
    /// Owner: adapter
    #[test]
    fn a_finger_presses_once_and_a_second_finger_makes_nothing() {
        let mut p = Pointer::new();
        let t0 = Instant::now();
        assert_eq!(
            p.finger(7, TouchPhase::Down, (10, 20), t0),
            at(10, 20, TouchPhase::Down)
        );
        assert!(p.finger(8, TouchPhase::Down, (90, 90), t0).is_empty());
        assert!(p.finger(8, TouchPhase::Move, (95, 90), t0).is_empty());
        assert_eq!(
            p.finger(7, TouchPhase::Move, (10, 40), t0),
            at(10, 40, TouchPhase::Move)
        );
        // The same place again is no move.
        assert!(p.finger(7, TouchPhase::Move, (10, 40), t0).is_empty());
        assert!(p.finger(8, TouchPhase::Up, (95, 90), t0).is_empty());
        assert_eq!(
            p.finger(7, TouchPhase::Up, (10, 40), t0),
            at(10, 40, TouchPhase::Up)
        );
        assert!(!p.pressed);
    }

    /// Invariant: The mouse press a system makes of a touch presses nothing more, and the mouse is the mouse again a moment later.
    /// Regression: A tap on Windows presses twice, once from the finger and once from its echo as a left click (main cafdf37c7)
    /// Owner: adapter
    #[test]
    fn the_mouse_press_the_system_makes_of_a_touch_presses_nothing_more() {
        let mut p = Pointer::new();
        let t0 = Instant::now();
        assert!(!p.finger_echo(t0));
        p.finger(1, TouchPhase::Down, (5, 5), t0);
        assert!(p.finger_echo(t0));
        p.finger(1, TouchPhase::Up, (5, 5), t0);
        // Windows' left press and release of the tap come just after it.
        assert!(p.finger_echo(t0 + Duration::from_millis(100)));
        // The mouse, a while later, is the mouse again.
        assert!(!p.finger_echo(t0 + FINGER_ECHO));
    }
    /// Invariant: A press under way when the window loses the keyboard is lifted there, once: the finger's own lift, later, makes nothing more.
    /// Regression: The finger is still taken as down after the window lost the keyboard, so its lift is a second one, or the control under it stays pressed.
    /// Owner: adapter
    #[test]
    fn a_press_is_lifted_once_when_the_window_loses_the_keyboard() {
        let mut p = Pointer::new();
        let t0 = Instant::now();
        p.finger(3, TouchPhase::Down, (30, 40), t0);
        let mut lifted = at(30, 40, TouchPhase::Up);
        lifted.push(Input::Focus(false));
        assert_eq!(p.translate(&WindowEvent::Focused(false)), lifted);
        assert!(p.finger(3, TouchPhase::Up, (30, 40), t0).is_empty());
        // Nothing is down now, so there is nothing to lift.
        assert_eq!(
            p.translate(&WindowEvent::Focused(false)),
            [Input::Focus(false)]
        );
    }

    /// Invariant: Two fingers moving slowly scroll the page as far as they moved: what is less than a pixel is kept for the next move, and dropped when the fingers lift.
    /// Regression: Each move is rounded alone, so a slow scroll goes nowhere, or the part of a pixel left moves the next scroll.
    /// Owner: adapter
    #[test]
    fn a_slow_scroll_moves_the_page_as_far_as_the_fingers() {
        let up = |y: f64| MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, -y));
        let at = point((0, 0));
        let mut p = Pointer::new();
        let mut moved = 0;
        for _ in 0..40 {
            for input in p.scroll(&up(0.25), false) {
                match input {
                    Input::Scroll { dx: 0, dy, .. } => moved += i32::from(dy),
                    other => panic!("{other:?}"),
                }
            }
        }
        assert_eq!(moved, 10);
        // Under half a pixel, then the lift: nothing of it is left.
        assert_eq!(p.scroll(&up(0.4), true), [Input::ScrollEnd { at }]);
        assert!(p.scroll(&up(0.4), false).is_empty());
    }
}
