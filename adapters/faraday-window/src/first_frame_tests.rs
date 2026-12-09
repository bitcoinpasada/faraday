//! The frame the window shows is at the window's size and scale as they are when it is shown,
//! whatever order the window system tells them in (`docs/DESKTOP-HOST.md`).

use std::time::Duration;

use faraday_port::Event;
use faraday_port::values::{Display, Pace};
use winit::dpi::PhysicalSize;

use super::{Frame, Look, Shell};
use crate::camera::Camera;
use crate::lens::Lens;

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

/// The app draws a frame for `display` and the root hands it to the window.
fn drawn_for(shell: &mut Shell, display: &Display) {
    let (w, h) = (usize::from(display.width), usize::from(display.height));
    let rgba = vec![0u8; w * h * 4];
    shell.paint(
        &Frame {
            width: display.width,
            height: display.height,
            rgba: &rgba,
            changed: &[],
            moved: None,
            regions: &[],
            pace: Pace::Rest,
        },
        Duration::ZERO,
    );
}

/// The root takes what the window queued, one event at a time as its loop does: the app draws
/// a frame after each change of display it takes.
fn app_takes(shell: &mut Shell, told: &mut Display) {
    while let Some(event) = shell.queue.pop_front() {
        if let Event::Display(display) = event {
            *told = display;
            drawn_for(shell, told);
        }
    }
}

/// Invariant: On a compositor that paces the frames, the first frame shown is at the window's size and scale even when the scale comes late, after the size and after the window stopped waiting for it: no frame at the opening size or scale is shown.
/// Regression: The first frame was shown as soon as it was drawn, at the scale the window opened with, and a redraw showed that kept frame stretched to the new size, so the window opened blurred until the next frame.
/// Owner: adapter
#[test]
fn the_first_frame_shown_has_the_scale_that_came_late() {
    let mut shell = opened(true);
    let mut told = shell.display();
    // The app's first frame, drawn for the opening display.
    drawn_for(&mut shell, &told);
    assert_eq!(
        shell.presented, None,
        "held until the window's first redraw"
    );
    // The size, then the scale, after the wait.
    shell.resized(PhysicalSize::new(1200, 900));
    shell.scaled(1.5);
    shell.redraw_asked();
    assert_eq!(
        shell.presented, None,
        "the opening frame is not shown at the new size"
    );
    app_takes(&mut shell, &mut told);
    assert_eq!(told.dpi, 240, "the app was told the scale");
    assert_eq!(
        shell.presented, None,
        "the new frame waits for the redraw too"
    );
    shell.redraw_asked();
    assert_eq!(shell.presented, Some((1200, 900)), "shown at the new size");
}

/// Invariant: Where the frames are not paced (X11), a frame is shown at once, and a resize shows no kept frame at the old size: the next frame shown is the app's at the new size.
/// Regression: A redraw after a resize showed the kept frame of the old size stretched over the new one.
/// Owner: adapter
#[test]
fn a_resize_shows_no_frame_of_the_old_size() {
    let mut shell = opened(false);
    let mut told = shell.display();
    drawn_for(&mut shell, &told);
    assert_eq!(shell.presented, Some((800, 600)), "shown at once");
    let shows = shell.shows;
    shell.resized(PhysicalSize::new(1000, 700));
    // A frame the app drew before it took the new size.
    drawn_for(&mut shell, &told);
    shell.redraw_asked();
    assert_eq!(shell.shows, shows, "nothing shown at the old size since");
    app_takes(&mut shell, &mut told);
    assert_eq!(
        shell.presented,
        Some((1000, 700)),
        "the app's frame at the new size"
    );
}
