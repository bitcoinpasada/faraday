//! The window's side of Faraday Demo's preview of a device's size: the size the app orders is
//! told back in the display, and the window's own size stays the display's size.

use faraday_port::values::Display;
use faraday_port::{Event, Order};

use super::{Look, Shell};
use crate::camera::Camera;
use crate::lens::Lens;

fn window() -> Shell {
    let look = Look {
        title: String::new(),
        panel_title: String::new(),
        icon: None,
    };
    Shell::new(
        (1280, 800),
        None,
        false,
        look,
        Lens::new(Camera::new(None, true)),
    )
}

/// The last display the window queued for the app.
fn told(shell: &mut Shell) -> Option<Display> {
    let mut last = None;
    while let Some(event) = shell.queue.pop_front() {
        if let Event::Display(display) = event {
            last = Some(display);
        }
    }
    last
}

/// Invariant: A size the app orders is told back in the display with the window's own size unchanged, and This window (none) is told back too.
/// Regression: The order was dropped or the display sent the preview's size as the window's, so the app drew at the window's size whatever was chosen.
/// Owner: adapter
#[test]
fn a_size_ordered_is_told_back_beside_the_windows_own() {
    let mut shell = window();
    let first = shell.display();
    assert_eq!(
        first.preview.map(|p| p.chosen),
        Some(None),
        "the window offers a preview from its start"
    );
    shell.order(Order::PreviewSize(Some((359, 479))));
    let display = told(&mut shell).expect("a display follows the order");
    assert_eq!(display.preview.map(|p| p.chosen), Some(Some((359, 479))));
    assert_eq!(
        display.preview.map(|p| p.window),
        Some((display.width, display.height)),
        "the window's own pixels ride with the choice"
    );
    assert_eq!(
        (display.width, display.height),
        (first.width, first.height),
        "the window's size is still the window's"
    );
    shell.order(Order::PreviewSize(None));
    let display = told(&mut shell).expect("a display follows the order");
    assert_eq!(display.preview.map(|p| p.chosen), Some(None));
}
