//! The touch controller: turning its packets into
//! [`faraday_port::event::Input::Touch`].
//!
//! A controller reports multitouch (`ABS_MT_POSITION_X`,
//! `ABS_MT_POSITION_Y`, `ABS_MT_TRACKING_ID`) and single touch (`ABS_X`,
//! `ABS_Y`, `BTN_TOUCH`); both are handled, and only the first contact is
//! used, because nothing in Faraday is a gesture. Which devices are
//! read, and why, is `evdev.rs`.
//!
//! Coordinates: a controller reports in a grid of its own, which need not
//! be the panel's — the Goodix on the 480×640 portrait panel reports in
//! 640×480 — so a raw position is scaled by the panel size over the grid
//! and clamped, exactly as the SeedSigner fork's `touch.py` does. The fork
//! asks the driver for its real ranges with an `EVIOCGABS` ioctl; this
//! crate forbids `unsafe` and has no `libc`. A laptop's touchscreen is a
//! HID device, and its ranges are the ones its report descriptor
//! declares, which `hid.rs` reads from sysfs ([`Parser::with_range`]).
//! The Pi's panel is not HID: its grid is told to the shell by
//! `--touch-grid`, and the name to look for by `--touch-name`, which the
//! image writes from the panel directory's `panel.conf`.
//!
//! Packets end at `EV_SYN`, and a touch is delivered then: a tracking id
//! of zero or more opens a contact (Down) or continues one (Move), and a
//! tracking id of −1, or `BTN_TOUCH` going to zero, closes it (Up).
//!
//! A multitouch screen reports every finger, each in a slot of its own
//! (`ABS_MT_SLOT`). Only slot 0's are read, the finger that touched first
//! while none was down: a second finger neither moves the first nor ends
//! it. Once a device has said it reports multitouch positions, its
//! `ABS_X`/`ABS_Y`, the kernel's copy of whichever finger is oldest, are
//! not read.

use faraday_port::event::TouchPhase;

use crate::evdev::{
    ABS_MT_POSITION_X, ABS_MT_POSITION_Y, ABS_MT_SLOT, ABS_MT_TRACKING_ID, ABS_X, ABS_Y, BTN_TOUCH,
    EV_ABS, EV_KEY, EV_SYN, RawEvent, SYN_REPORT,
};

/// The name to look for when no `--touch-name` is given: the controller
/// on the panel this shell was written for.
// not shown: the stick shell's console, log and timing report; no screen shows it
pub const DEFAULT_TOUCH_NAME: &str = "Goodix";
/// The reporting grid to assume when no `--touch-grid` is given: what
/// that controller reports for the 480×640 panel.
pub const DEFAULT_TOUCH_GRID: (u16, u16) = (640, 480);

/// How a controller's axes lie against the panel's (`docs/ORIENTATION.md`
/// §4.2): `panel.conf`'s `TOUCH_SWAP`, `TOUCH_INVERT_X` and
/// `TOUCH_INVERT_Y`. They describe the hardware and do not change with
/// Rotation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Calibration {
    /// The controller's x runs along the panel's height.
    pub swap: bool,
    /// The controller's x runs the other way: right to left.
    pub invert_x: bool,
    /// The controller's y runs the other way: bottom to top.
    pub invert_y: bool,
}

/// A contact to hand to the core, already in panel pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Touch {
    /// Pixels from the left edge.
    pub x: u16,
    /// Pixels from the top edge.
    pub y: u16,
    /// Down, Move or Up.
    pub phase: TouchPhase,
}

/// The packet state machine: raw events in, one touch per `EV_SYN` out.
#[derive(Debug)]
pub struct Parser {
    width: u16,
    height: u16,
    /// Where the controller's x and y start: zero on a grid.
    origin: (i64, i64),
    /// The controller's reporting grid, which a position is scaled from.
    grid_width: i64,
    /// The reporting grid's other axis.
    grid_height: i64,
    /// How the controller's axes lie against the panel's.
    calibration: Calibration,
    /// How the frame is turned onto the panel: a touch is mapped back
    /// through it to the frame's pixels.
    turn: crate::orient::Shared,
    /// The drawn panel is a window of a larger touch surface: the
    /// screen's size and the window's top-left corner on it.
    window: Option<crate::evdev::Window>,
    /// The slot the multitouch events that follow belong to.
    slot: i32,
    /// The device has reported a multitouch position: its single-touch
    /// axes are the kernel's copy and are not read.
    multitouch: bool,
    x: i64,
    y: i64,
    /// A position has been reported at least once, so the coordinates mean
    /// something.
    positioned: bool,
    /// A contact is open.
    down: bool,
    /// This packet opened or continued a contact.
    saw_contact: bool,
    /// This packet ended a contact.
    saw_release: bool,
    /// Where the last delivered touch was, so a packet that repeats a
    /// position is not a Move.
    last: Option<(u16, u16)>,
}

impl Parser {
    /// A parser for a panel `width × height` pixels whose controller
    /// reports in a `grid` of its own. A grid axis of zero would be a
    /// division by zero, so it is read as one.
    pub fn new(width: u16, height: u16, grid: (u16, u16)) -> Parser {
        Parser {
            width,
            height,
            origin: (0, 0),
            grid_width: i64::from(grid.0.max(1)),
            grid_height: i64::from(grid.1.max(1)),
            calibration: Calibration::default(),
            turn: crate::orient::Shared::default(),
            window: None,
            slot: 0,
            multitouch: false,
            x: 0,
            y: 0,
            positioned: false,
            down: false,
            saw_contact: false,
            saw_release: false,
            last: None,
        }
    }

    /// A parser for a panel `width × height` pixels whose controller
    /// reports in the ranges a HID descriptor declares, both ends
    /// inclusive.
    pub fn with_range(width: u16, height: u16, range: crate::hid::Range) -> Parser {
        let span = |(lo, hi): crate::hid::Axis| (i64::from(hi) - i64::from(lo) + 1).max(1);
        Parser {
            origin: (i64::from(range.x.0), i64::from(range.y.0)),
            grid_width: span(range.x),
            grid_height: span(range.y),
            ..Parser::new(width, height, (1, 1))
        }
    }

    /// The same parser with the controller's axes put to the panel's.
    pub fn calibrated(self, calibration: Calibration) -> Parser {
        Parser {
            calibration,
            ..self
        }
    }

    /// The same parser with its touches mapped through `turn`, which the
    /// main loop sets when the person chooses a rotation.
    pub fn turned(self, turn: crate::orient::Shared) -> Parser {
        Parser { turn, ..self }
    }

    /// The same parser for a panel that is a window of the screen the
    /// controller covers: a touch is placed on the screen and then in the
    /// window, and one in the border is no touch.
    pub fn windowed(self, window: Option<crate::evdev::Window>) -> Parser {
        Parser { window, ..self }
    }

    /// Raw grid position → the frame's pixel: reversed and swapped as
    /// the calibration says, scaled and clamped to the panel, then
    /// mapped through the turn (`docs/ORIENTATION.md` §4).
    fn transform(&self) -> ((u16, u16), bool) {
        let c = self.calibration;
        let mut a = self.x - self.origin.0;
        let mut b = self.y - self.origin.1;
        if c.invert_x {
            a = self.grid_width - 1 - a;
        }
        if c.invert_y {
            b = self.grid_height - 1 - b;
        }
        let (w, h) = (i64::from(self.width), i64::from(self.height));
        // The controller spans the screen, which is the window when
        // there is none.
        let (sw, sh, ox, oy) = match self.window {
            Some(win) => (
                i64::from(win.screen.0),
                i64::from(win.screen.1),
                i64::from(win.at.0),
                i64::from(win.at.1),
            ),
            None => (w, h, 0, 0),
        };
        let (x, y) = if c.swap {
            (b * sw / self.grid_height, a * sh / self.grid_width)
        } else {
            (a * sw / self.grid_width, b * sh / self.grid_height)
        };
        let (x, y) = (x.clamp(0, sw - 1) - ox, y.clamp(0, sh - 1) - oy);
        let inside = (0..w).contains(&x) && (0..h).contains(&y);
        let panel = (x.clamp(0, w - 1) as u16, y.clamp(0, h - 1) as u16);
        (
            self.turn.get().to_frame((self.width, self.height), panel),
            inside,
        )
    }

    /// Feeds one raw event; returns a touch when the packet it closed
    /// carries one.
    pub fn feed(&mut self, ev: RawEvent) -> Option<Touch> {
        match ev.kind {
            EV_ABS => {
                match ev.code {
                    ABS_MT_SLOT => self.slot = ev.value,
                    // Another finger's.
                    ABS_MT_POSITION_X | ABS_MT_POSITION_Y | ABS_MT_TRACKING_ID
                        if self.slot != 0 => {}
                    ABS_X | ABS_Y if self.multitouch => {}
                    ABS_MT_POSITION_X | ABS_X => {
                        self.multitouch |= ev.code == ABS_MT_POSITION_X;
                        self.x = i64::from(ev.value);
                        self.positioned = true;
                    }
                    ABS_MT_POSITION_Y | ABS_Y => {
                        self.multitouch |= ev.code == ABS_MT_POSITION_Y;
                        self.y = i64::from(ev.value);
                        self.positioned = true;
                    }
                    ABS_MT_TRACKING_ID => {
                        if ev.value >= 0 {
                            self.saw_contact = true;
                        } else {
                            self.saw_release = true;
                        }
                    }
                    _ => {}
                }
                None
            }
            EV_KEY if ev.code == BTN_TOUCH => {
                if ev.value == 0 {
                    self.saw_release = true;
                } else {
                    self.saw_contact = true;
                }
                None
            }
            EV_SYN if ev.code == SYN_REPORT => self.sync(),
            _ => None,
        }
    }

    /// End of packet: decide what, if anything, the packet said.
    fn sync(&mut self) -> Option<Touch> {
        let (contact, release) = (self.saw_contact, self.saw_release);
        self.saw_contact = false;
        self.saw_release = false;

        if release {
            if !self.down {
                return None;
            }
            self.down = false;
            // A release reports no new position; it happens where the
            // contact last was.
            let (x, y) = self.last.unwrap_or_else(|| self.transform().0);
            self.last = None;
            return Some(Touch {
                x,
                y,
                phase: TouchPhase::Up,
            });
        }

        if !self.positioned {
            return None;
        }
        let ((x, y), inside) = self.transform();

        if contact && !self.down {
            // A press in the border goes nowhere; a finger dragged out
            // of the window is held at its edge.
            if !inside {
                return None;
            }
            self.down = true;
            self.last = Some((x, y));
            return Some(Touch {
                x,
                y,
                phase: TouchPhase::Down,
            });
        }

        if self.down && self.last != Some((x, y)) {
            self.last = Some((x, y));
            return Some(Touch {
                x,
                y,
                phase: TouchPhase::Move,
            });
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::evdev::{EVENT_SIZE_32, EVENT_SIZE_64, decode};

    /// One `struct input_event` of `size` bytes with a zero timestamp.
    fn event(size: usize, kind: u16, code: u16, value: i32) -> Vec<u8> {
        let mut bytes = vec![0u8; size - 8];
        bytes.extend_from_slice(&kind.to_le_bytes());
        bytes.extend_from_slice(&code.to_le_bytes());
        bytes.extend_from_slice(&value.to_le_bytes());
        bytes
    }

    /// A whole Goodix tap: press, two moves, release.
    fn tap_bytes(size: usize) -> Vec<u8> {
        let mut out = Vec::new();
        for e in [
            // press at raw (320, 240): the middle of the reporting grid
            event(size, EV_ABS, ABS_MT_TRACKING_ID, 0),
            event(size, EV_ABS, ABS_MT_POSITION_X, 320),
            event(size, EV_ABS, ABS_MT_POSITION_Y, 240),
            event(size, EV_SYN, SYN_REPORT, 0),
            // the same position again: not a move
            event(size, EV_ABS, ABS_MT_TRACKING_ID, 0),
            event(size, EV_SYN, SYN_REPORT, 0),
            // a real move
            event(size, EV_ABS, ABS_MT_POSITION_X, 640),
            event(size, EV_SYN, SYN_REPORT, 0),
            // release
            event(size, EV_ABS, ABS_MT_TRACKING_ID, -1),
            event(size, EV_SYN, SYN_REPORT, 0),
        ] {
            out.extend_from_slice(&e);
        }
        out
    }

    fn run(bytes: &[u8], size: usize) -> Vec<Touch> {
        let mut parser = Parser::new(480, 640, DEFAULT_TOUCH_GRID);
        bytes
            .chunks_exact(size)
            .filter_map(|c| decode(c, size))
            .filter_map(|e| parser.feed(e))
            .collect()
    }

    /// Invariant: A tap is a press, a move only when the finger moved, and a lift where it last was, in the panel's pixels and never past its edge.
    /// Regression: A packet that repeats a position is told as a move, or the lift is told at a place of its own, so a tap reads as a drag.
    /// Owner: adapter
    #[test]
    fn a_tap_is_a_press_a_move_and_a_lift_where_it_was() {
        let size = EVENT_SIZE_64;
        assert_eq!(
            run(&tap_bytes(size), size),
            vec![
                // 320 × 480 / 640 = 240; 240 × 640 / 480 = 320
                Touch {
                    x: 240,
                    y: 320,
                    phase: TouchPhase::Down
                },
                // 640 is off the right edge of the grid: clamped
                Touch {
                    x: 479,
                    y: 320,
                    phase: TouchPhase::Move
                },
                Touch {
                    x: 479,
                    y: 320,
                    phase: TouchPhase::Up
                },
            ]
        );
    }

    /// Invariant: A touchscreen that reports a single contact presses and lifts as a multitouch one does.
    /// Regression: Only the multitouch events are read, so a single-touch panel does nothing.
    /// Owner: adapter
    #[test]
    fn single_touch_devices_work_too() {
        let size = EVENT_SIZE_32;
        let mut bytes = Vec::new();
        for e in [
            event(size, EV_KEY, BTN_TOUCH, 1),
            event(size, EV_ABS, ABS_X, 0),
            event(size, EV_ABS, ABS_Y, 0),
            event(size, EV_SYN, SYN_REPORT, 0),
            event(size, EV_KEY, BTN_TOUCH, 0),
            event(size, EV_SYN, SYN_REPORT, 0),
        ] {
            bytes.extend_from_slice(&e);
        }
        assert_eq!(
            run(&bytes, size),
            vec![
                Touch {
                    x: 0,
                    y: 0,
                    phase: TouchPhase::Down
                },
                Touch {
                    x: 0,
                    y: 0,
                    phase: TouchPhase::Up
                },
            ]
        );
    }

    /// Invariant: A finger whose place has not been told yet is no press.
    /// Regression: The press is told at the panel's corner, where Back is.
    /// Owner: adapter
    #[test]
    fn a_contact_with_no_position_yet_is_not_a_touch() {
        let size = EVENT_SIZE_32;
        let mut bytes = Vec::new();
        for e in [
            event(size, EV_ABS, ABS_MT_TRACKING_ID, 0),
            event(size, EV_SYN, SYN_REPORT, 0),
        ] {
            bytes.extend_from_slice(&e);
        }
        assert_eq!(run(&bytes, size), vec![]);
    }

    /// Events of one size, from (type, code, value) triples.
    fn packets(size: usize, events: &[(u16, u16, i32)]) -> Vec<u8> {
        events
            .iter()
            .flat_map(|&(k, c, v)| event(size, k, c, v))
            .collect()
    }

    fn run_with(parser: &mut Parser, bytes: &[u8], size: usize) -> Vec<Touch> {
        bytes
            .chunks_exact(size)
            .filter_map(|c| decode(c, size))
            .filter_map(|e| parser.feed(e))
            .collect()
    }

    /// Invariant: A touchscreen with a declared range is scaled by it, its far corner the panel's last pixel, and the kernel's single-touch copy of the same finger is not read again.
    /// Regression: The range is taken as ending before its maximum, so the far edge is past the panel.
    /// Owner: adapter
    #[test]
    fn a_laptop_touchscreen_is_scaled_by_its_descriptors_range() {
        // A 1920 × 1080 panel whose controller reports 0..=3200 by
        // 0..=1800, the kernel's single-touch copy riding along.
        let range = crate::hid::Range {
            x: (0, 3200),
            y: (0, 1800),
        };
        let mut parser = Parser::with_range(1920, 1080, range);
        let size = EVENT_SIZE_64;
        let bytes = packets(
            size,
            &[
                (EV_ABS, ABS_MT_SLOT, 0),
                (EV_ABS, ABS_MT_TRACKING_ID, 7),
                (EV_ABS, ABS_MT_POSITION_X, 1600),
                (EV_ABS, ABS_MT_POSITION_Y, 900),
                (EV_KEY, BTN_TOUCH, 1),
                (EV_ABS, ABS_X, 1600),
                (EV_ABS, ABS_Y, 900),
                (EV_SYN, SYN_REPORT, 0),
                (EV_ABS, ABS_MT_POSITION_X, 3200),
                (EV_ABS, ABS_MT_POSITION_Y, 1800),
                (EV_ABS, ABS_X, 3200),
                (EV_ABS, ABS_Y, 1800),
                (EV_SYN, SYN_REPORT, 0),
            ],
        );
        assert_eq!(
            run_with(&mut parser, &bytes, size),
            vec![
                // 1600 × 1920 / 3201 and 900 × 1080 / 1801: the middle.
                Touch {
                    x: 959,
                    y: 539,
                    phase: TouchPhase::Down
                },
                // The far corner is the last pixel, not past it.
                Touch {
                    x: 1919,
                    y: 1079,
                    phase: TouchPhase::Move
                },
            ]
        );
    }

    /// Invariant: A controller mounted turned or reversed against its panel is put to it, so a touch lands where the finger is.
    /// Regression: The axes are swapped before they are reversed, so a touch lands at the opposite edge.
    /// Owner: adapter
    #[test]
    fn a_controller_turned_against_its_panel_is_put_to_it() {
        // A 800 × 1280 panel whose controller reports 1280 × 800 with its
        // x along the panel's height, running bottom to top.
        let touch = |x: i32, y: i32, c: Calibration| {
            let mut parser = Parser::new(800, 1280, (1280, 800)).calibrated(c);
            let size = EVENT_SIZE_64;
            let bytes = packets(
                size,
                &[
                    (EV_KEY, BTN_TOUCH, 1),
                    (EV_ABS, ABS_X, x),
                    (EV_ABS, ABS_Y, y),
                    (EV_SYN, SYN_REPORT, 0),
                ],
            );
            let t = run_with(&mut parser, &bytes, size)[0];
            (t.x, t.y)
        };
        let c = Calibration {
            swap: true,
            invert_x: true,
            invert_y: false,
        };
        // The controller's origin is the panel's bottom-left corner.
        assert_eq!(touch(0, 0, c), (0, 1279));
        // Its far x is the panel's top; its far y the panel's right.
        assert_eq!(touch(1279, 799, c), (799, 0));
        assert_eq!(touch(640, 400, c), (400, 639));
        // Reversed alone, the same grid on a landscape panel.
        let c = Calibration {
            swap: false,
            invert_x: true,
            invert_y: true,
        };
        let mut parser = Parser::new(1280, 800, (1280, 800)).calibrated(c);
        let size = EVENT_SIZE_64;
        let bytes = packets(
            size,
            &[
                (EV_KEY, BTN_TOUCH, 1),
                (EV_ABS, ABS_X, 0),
                (EV_ABS, ABS_Y, 0),
                (EV_SYN, SYN_REPORT, 0),
            ],
        );
        let t = run_with(&mut parser, &bytes, size)[0];
        assert_eq!((t.x, t.y), (1279, 799));
    }

    /// Invariant: A range that starts above or below zero puts its start at the panel's corner.
    /// Regression: Only the range's length is used, so every touch is off by its start.
    /// Owner: adapter
    #[test]
    fn a_range_that_does_not_start_at_zero_is_moved_to_the_corner() {
        let range = crate::hid::Range {
            x: (100, 1099),
            y: (-50, 949),
        };
        let mut parser = Parser::with_range(1000, 1000, range);
        let size = EVENT_SIZE_64;
        let bytes = packets(
            size,
            &[
                (EV_KEY, BTN_TOUCH, 1),
                (EV_ABS, ABS_X, 100),
                (EV_ABS, ABS_Y, -50),
                (EV_SYN, SYN_REPORT, 0),
            ],
        );
        assert_eq!(
            run_with(&mut parser, &bytes, size),
            vec![Touch {
                x: 0,
                y: 0,
                phase: TouchPhase::Down
            }]
        );
    }

    /// Invariant: A second finger neither moves the first nor ends it.
    /// Regression: The slot of an event is ignored, so a palm on the screen moves or lifts the finger that presses.
    /// Owner: adapter
    #[test]
    fn a_second_finger_neither_moves_nor_ends_the_first() {
        let mut parser = Parser::new(480, 640, DEFAULT_TOUCH_GRID);
        let size = EVENT_SIZE_64;
        let bytes = packets(
            size,
            &[
                // First finger, slot 0.
                (EV_ABS, ABS_MT_SLOT, 0),
                (EV_ABS, ABS_MT_TRACKING_ID, 1),
                (EV_ABS, ABS_MT_POSITION_X, 320),
                (EV_ABS, ABS_MT_POSITION_Y, 240),
                (EV_KEY, BTN_TOUCH, 1),
                (EV_ABS, ABS_X, 320),
                (EV_ABS, ABS_Y, 240),
                (EV_SYN, SYN_REPORT, 0),
                // Second finger, slot 1, far away.
                (EV_ABS, ABS_MT_SLOT, 1),
                (EV_ABS, ABS_MT_TRACKING_ID, 2),
                (EV_ABS, ABS_MT_POSITION_X, 10),
                (EV_ABS, ABS_MT_POSITION_Y, 10),
                (EV_SYN, SYN_REPORT, 0),
                // It lifts.
                (EV_ABS, ABS_MT_TRACKING_ID, -1),
                (EV_SYN, SYN_REPORT, 0),
                // The first moves, its slot named again.
                (EV_ABS, ABS_MT_SLOT, 0),
                (EV_ABS, ABS_MT_POSITION_X, 0),
                (EV_ABS, ABS_X, 0),
                (EV_SYN, SYN_REPORT, 0),
                // And lifts.
                (EV_ABS, ABS_MT_TRACKING_ID, -1),
                (EV_KEY, BTN_TOUCH, 0),
                (EV_SYN, SYN_REPORT, 0),
            ],
        );
        assert_eq!(
            run_with(&mut parser, &bytes, size),
            vec![
                Touch {
                    x: 240,
                    y: 320,
                    phase: TouchPhase::Down
                },
                Touch {
                    x: 0,
                    y: 320,
                    phase: TouchPhase::Move
                },
                Touch {
                    x: 0,
                    y: 320,
                    phase: TouchPhase::Up
                },
            ]
        );
    }

    /// Invariant: Where the picture is a window of a larger screen, a press lands on the picture's own pixel, one in the border is no press, and a finger dragged out of it stays at its edge.
    /// Regression: A press in the border is moved to the nearest edge, so it presses what is drawn there.
    /// Owner: adapter
    #[test]
    fn a_press_in_the_border_is_no_press_and_a_drag_out_stays_at_the_edge() {
        let mut parser = Parser::new(480, 640, (1000, 1000)).windowed(Some(crate::evdev::Window {
            screen: (1000, 1000),
            at: (260, 180),
        }));
        let size = EVENT_SIZE_64;
        let mut at = |down: i32, x: i32, y: i32| {
            let bytes = packets(
                size,
                &[
                    (EV_KEY, BTN_TOUCH, down),
                    (EV_ABS, ABS_X, x),
                    (EV_ABS, ABS_Y, y),
                    (EV_SYN, SYN_REPORT, 0),
                ],
            );
            run_with(&mut parser, &bytes, size)
                .first()
                .map(|t| (t.phase, t.x, t.y))
        };
        assert_eq!(at(1, 259, 300), None);
        assert_eq!(at(0, 259, 300), None);
        assert_eq!(at(1, 260, 180), Some((TouchPhase::Down, 0, 0)));
        assert_eq!(at(1, 900, 190), Some((TouchPhase::Move, 479, 10)));
    }
}
