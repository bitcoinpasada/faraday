//! New key's codex32 worksheet over the dice sheet's tracks (Tools, New key, Make codex32
//! shares): the cards are a sheet over the page, and the tracks are a view of their own inside
//! them, so a wheel has three regions to pass between.

use faraday_codex_shares::Press as Sheet;
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;

use super::{
    KeysPress, ORDINARY, Run, codex_press, has, key_typed_on, keys_press, open_keys_page,
    sheet_step,
};

/// The wide display and the Pi's panel.
const SIZES: [(u16, u16, u16); 2] = [(1280, 800, 160), (480, 640, 286)];

/// New key's codex32 cards on the Entropy card, the dice way chosen, on a run of `size`.
fn on_the_dice_way(size: (u16, u16, u16)) -> Run {
    use faraday_keygen::Press as P;
    let mut run = key_typed_on(Run::start_at(size.0, size.1, size.2), ORDINARY);
    open_keys_page(&mut run, faraday_kernel::Tool::NewKey);
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::KeyGen(FlowPress::Own(P::Start(i)))
            if *i == faraday_keygen::Start::Make(faraday_forms::Form::Codex32).index())
    }));
    run.rest();
    sheet_step(&mut run, Sheet::Next);
    for c in "name".chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    sheet_step(&mut run, Sheet::Next);
    sheet_step(&mut run, Sheet::Way(0));
    sheet_step(&mut run, Sheet::Next);
    run.watch_text();
    run
}

/// Invariant: On New key's Entropy card, with the dice sheet's tracks open over the page, a person scrolls past the tracks to the dice faces and rolls with them, at a wide window and on the Pi's panel.
/// Regression: The wheel goes to the page under the cards, or to the tracks' own view at its end, so the cards stop scrolling once none of their controls is on screen and the dice pad is never reached.
/// Owner: app
#[test]
fn the_dice_faces_are_reached_past_the_dice_sheets_tracks() {
    for size in SIZES {
        let mut run = on_the_dice_way(size);
        run.touch(&codex_press(Sheet::DiceSheet));
        run.rest();
        let face = codex_press(Sheet::Face(1));
        run.scroll_to(&face);
        assert!(has(&run, &face), "{size:?}: the faces are reached");
        let before = run.texts();
        for f in [1, 2, 1, 2, 1, 2, 1, 2, 1, 2] {
            run.touch(&codex_press(Sheet::Face(f)));
        }
        run.rest();
        assert_ne!(run.texts(), before, "{size:?}: the faces count");
        // And back up the way it came: the wheel the other way reaches the toggle again.
        let toggle = codex_press(Sheet::DiceSheet);
        run.scroll_where(|p| *p == toggle);
        for _ in 0..40 {
            if has(&run, &toggle) {
                break;
            }
            run.input(Input::Wheel {
                at: run.over_the_page(240, 320),
                dx: 0,
                dy: -40,
            });
            run.rest();
        }
        assert!(has(&run, &toggle), "{size:?}: back to the toggle");
    }
}
