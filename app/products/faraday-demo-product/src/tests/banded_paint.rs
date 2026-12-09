//! A change of page or of sheets shows the kept frame over the new one in bands of rows across
//! threads, and the pixels are those of the pass run on one thread (05 §2.5 step 4).

use faraday_port::event::Input;

use super::Run;
use crate::Press;

/// Both runs do `what`, then the clock moves on a tenth of a second at a time past a change of
/// page; every frame between is the same in both.
fn both(runs: &mut [Run; 2], what: &dyn Fn(&mut Run), step: &str) {
    for run in runs.iter_mut() {
        what(run);
    }
    assert!(
        runs[0].last == runs[1].last,
        "{step}: the frame as the press left it"
    );
    let mut most = [0, 0];
    for tick in 0..8 {
        for (run, most) in runs.iter_mut().zip(most.iter_mut()) {
            run.fixtures.advance(100);
            run.settle();
            *most = (*most).max(run.runtime.seen().canvas.bands);
        }
        assert!(
            runs[0].last == runs[1].last,
            "{step}: the frame {tick} tenths of a second on"
        );
    }
    assert_eq!(most[0], 1, "{step}: one band where one is asked for");
    assert!(most[1] > 1, "{step}: the blends ran in bands: {most:?}");
}

/// Invariant: In Faraday Demo at 1366 by 768, Settings opened from Home (the change of page part way and at rest), its Testnet sheet over the frosted page, and Back draw every frame the same, pixel for pixel, with the kept frame shown over the new one in bands of rows across threads as on one thread, and the bands are used.
/// Regression: Every step of a change of page blended the whole frame on the root's thread, its other cores idle (slow motion on a large window); a split that left rows out or blended a band from the wrong rows would show seams.
/// Owner: runtime
#[test]
fn a_change_of_page_blended_in_bands_is_the_one_blended_on_one_thread() {
    let mut runs = [Run::start_at(1366, 768, 160), Run::start_at(1366, 768, 160)];
    runs[0].runtime.paint_in_bands(1);
    runs[1].runtime.paint_in_bands(4);
    let settings = Press::App(faraday_online::Press::Open(faraday_online::Page::Settings(
        faraday_settings::Page::Settings,
    )));
    both(&mut runs, &|run| run.touch(&settings), "Settings");
    let ask = Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    ));
    both(&mut runs, &|run| run.touch(&ask), "the Testnet sheet");
    assert!(!runs[1].runtime.seen().sheets.is_empty(), "the sheet is up");
    both(&mut runs, &|run| run.input(Input::Back), "the sheet closed");
}
