//! The Starter through the tour root: its model built over the fixtures and its default tour
//! played at the windows a computer gives it.

use super::{parse_from, play};

/// Invariant: The tour root builds the Starter's model and plays its default tour to its end at 1280x800, 1024x600 and 480x640, the screens check run on each of its frames.
/// Regression: `--product starter` ends with the runner's message that the model cannot be built, so no picture of the Starter is rendered and a template change that breaks its pages goes unseen.
/// Owner: root
#[test]
// Slow by design: the Starter's default tour at its three window classes.
fn the_starter_plays_its_default_tour_at_its_window_sizes() {
    let args = [String::from("--product"), String::from("starter")];
    let command = parse_from(&args).expect("the Starter's command line");
    for (size, dpi) in [((1280, 800), 160), ((1024, 600), 170), ((480, 640), 286)] {
        if let Err(e) = play(&command, None, size, dpi, None, false) {
            panic!("the Starter at {}x{}: {e}", size.0, size.1);
        }
    }
}
