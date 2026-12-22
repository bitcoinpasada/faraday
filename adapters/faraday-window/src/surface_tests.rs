//! What the window's surface shows is the runtime's last frame, though each frame hands the
//! surface only the rows it changed: a frame the window did not show (made before a change of
//! scale reached the app, or held for the first redraw) leaves nothing behind
//! (`docs/FRAMES.md` §1 step 4).
//!
//! Each test takes about a tenth of a second: it copies whole pictures of a window's real size.

use std::time::Duration;

use faraday_port::Event;
use faraday_port::frame::Rect;
use faraday_port::values::{Display, Pace};

use super::{Frame, Look, Shell};
use crate::camera::Camera;
use crate::lens::Lens;
use crate::view::Shown;

/// A window of 800 by 600 at scale 1, as it opens; `paced` on a compositor that paces the
/// frames (Wayland).
fn opened(paced: bool) -> Shell {
    let look = Look {
        title: String::new(),
        panel_title: String::new(),
        icon: None,
    };
    let mut shell = Shell::new(
        (800, 600),
        None,
        false,
        look,
        Lens::new(Camera::new(None, true)),
    );
    shell.pace.paced = paced;
    shell
}

/// The runtime's frames for one display, each changing a few rows of the one before and saying
/// those rows, as the runtime does.
struct App {
    display: Display,
    picture: Vec<u8>,
    first: bool,
}

impl App {
    fn new(display: Display) -> App {
        let len = usize::from(display.width) * usize::from(display.height) * 4;
        App {
            display,
            picture: (0..len).map(|i| (i % 241) as u8).collect(),
            first: true,
        }
    }

    /// Draws a frame that changes rows `rows` and hands it to the window, saying those rows
    /// (the whole display for the first).
    fn draws(&mut self, shell: &mut Shell, rows: std::ops::Range<usize>, shade: u8) {
        let (w, h) = (self.display.width, self.display.height);
        let stride = usize::from(w) * 4;
        for y in rows.clone() {
            self.picture[y * stride..(y + 1) * stride].fill(shade);
        }
        let said = if std::mem::take(&mut self.first) {
            vec![Rect {
                x: 0,
                y: 0,
                w: i32::from(w),
                h: i32::from(h),
            }]
        } else {
            vec![Rect {
                x: 0,
                y: i32::try_from(rows.start).unwrap(),
                w: i32::from(w),
                h: i32::try_from(rows.len()).unwrap(),
            }]
        };
        shell.paint(
            &Frame {
                width: w,
                height: h,
                rgba: &self.picture,
                changed: &said,
                moved: None,
                regions: &[],
                pace: Pace::Rest,
            },
            Duration::ZERO,
        );
    }

    /// The root takes what the window queued: the app is told each change of display.
    fn takes(&mut self, shell: &mut Shell) {
        while let Some(event) = shell.queue.pop_front() {
            if let Event::Display(display) = event {
                self.display = display;
            }
        }
    }
}

/// The surface of an 800 by 600 window after every frame the shell handed it, each into the
/// buffer that holds the frame before (softbuffer's age 1 after the first).
fn surface(shell: &Shell) -> Vec<u32> {
    let mut shown = Shown::default();
    let mut buffer = vec![0u32; 800 * 600];
    for (i, (w, h, rgba, changed)) in shell.handed.iter().enumerate() {
        let frame = Frame {
            width: *w,
            height: *h,
            rgba,
            changed,
            moved: None,
            regions: &[],
            pace: Pace::Rest,
        };
        let age = if i == 0 { 0 } else { 1 };
        let _ = shown.copy(&frame, &mut buffer, 800, age);
    }
    buffer
}

/// The surface showing `picture` whole.
fn whole(picture: &[u8]) -> Vec<u32> {
    let mut buffer = vec![0u32; 800 * 600];
    let frame = Frame {
        width: 800,
        height: 600,
        rgba: picture,
        changed: &[],
        moved: None,
        regions: &[],
        pace: Pace::Rest,
    };
    let _ = Shown::default().copy(&frame, &mut buffer, 800, 0);
    buffer
}

/// Invariant: A window whose scale changes without its size changing shows the app's last frame whole: a frame the app drew before it was told the new scale is not shown, and the next frame, which says only the rows it changed since that one, leaves none of its rows behind.
/// Regression: The frame not shown was forgotten by the surface, and the next frame handed only its own rows, so the rows the frame not shown had changed stayed as they were on the window until something redrew them.
/// Owner: adapter
#[test]
fn a_frame_not_shown_leaves_no_row_behind_on_the_window() {
    let mut shell = opened(false);
    let mut app = App::new(shell.display());
    app.draws(&mut shell, 0..600, 10);
    app.draws(&mut shell, 40..60, 20);
    assert_eq!(surface(&shell), whole(&app.picture), "two frames shown");
    // The scale changes; the size does not. The app draws once before it is told.
    shell.scaled(1.5);
    app.draws(&mut shell, 300..320, 30);
    app.takes(&mut shell);
    assert_eq!(app.display.dpi, 240, "the app was told the scale");
    app.draws(&mut shell, 100..110, 40);
    app.draws(&mut shell, 500..505, 50);
    assert_eq!(
        surface(&shell),
        whole(&app.picture),
        "the window shows the last frame, the rows of the one not shown included"
    );
}

/// Invariant: On a compositor that paces the frames, the frames drawn before the window's first redraw are held, the redraw shows the last of them whole, and the frames after, each saying only its own rows, leave the window equal to the app's last frame.
/// Regression: Frames held for the first redraw were not handed to the surface, and a frame handed after them with only its own rows would leave the held frames' rows missing.
/// Owner: adapter
#[test]
fn the_frames_held_for_the_first_redraw_leave_no_row_behind() {
    let mut shell = opened(true);
    let mut app = App::new(shell.display());
    app.draws(&mut shell, 0..600, 10);
    app.draws(&mut shell, 200..240, 20);
    assert_eq!(shell.presented, None, "held until the first redraw");
    assert!(shell.handed.is_empty(), "nothing handed to the surface yet");
    shell.redraw_asked();
    app.draws(&mut shell, 0..8, 30);
    app.draws(&mut shell, 590..600, 40);
    assert_eq!(surface(&shell), whole(&app.picture), "the app's last frame");
}
