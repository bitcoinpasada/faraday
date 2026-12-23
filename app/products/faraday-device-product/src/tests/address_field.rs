//! Check an address's field drawn as an address is: in groups of four, wrapped onto the lines it
//! needs, a press counting the characters typed and not the spaces drawn.

use super::*;

/// Opens Check an address on the device through Tools' search and waits for the ink record.
fn check_an_address() -> Run {
    let mut run = Run::start();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Tools),
    ))));
    for c in "check address".chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Session(faraday_present::SessionPress::Search(
            faraday_present::SearchPress::Tool(faraday_kernel::Tool::CheckAddress),
        )),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.watch_text();
    run
}

/// The rows the field drew: lines of only a's and spaces.
fn rows(run: &Run) -> Vec<String> {
    run.texts()
        .into_iter()
        .filter(|t| t.len() >= 4 && t.chars().all(|c| c == 'a' || c == 'z' || c == ' '))
        .collect()
}

/// Invariant: A typed address is drawn in groups of four, wrapped between groups onto as many lines as it needs, and a press on a line places the caret by the characters typed, so the next character typed goes in there.
/// Regression: The field drew the typed text as one clipped line, or counted the drawn spaces as characters, so a long address was cut off and a press put the caret in the wrong place (main 4967b2d3e).
/// Owner: app
#[test]
fn a_typed_address_is_grouped_wrapped_and_pressed_by_typed_characters() {
    let mut run = check_an_address();
    for _ in 0..6 {
        run.input(Input::Key(Key::Char('a')));
    }
    run.rest();
    assert!(
        rows(&run).contains(&"aaaa aa".to_owned()),
        "{:?}",
        run.texts()
    );
    for _ in 0..42 {
        run.input(Input::Key(Key::Char('a')));
    }
    run.rest();
    let drawn = rows(&run);
    assert!(drawn.len() >= 2, "a long address wraps: {drawn:?}");
    assert!(drawn.iter().all(|r| r.split(' ').all(|g| g.len() <= 4)));
    let chars: usize = drawn.iter().map(|r| r.replace(' ', "").len()).sum();
    assert_eq!(chars, 48, "every character typed is drawn: {drawn:?}");
    // A press before the last line's first character puts the caret there.
    let last = drawn.last().unwrap().clone();
    let (x, y, _, h) = faraday_app_test::ink_text_rect(run.runtime.seen().ink, &last)
        .expect("the last line is drawn");
    run.fixtures
        .input(&[Scripted::Touch(faraday_port::values::Point {
            x: x - 6,
            y: y + h / 2,
        })]);
    run.settle();
    run.input(Input::Key(Key::Char('z')));
    run.rest();
    let after = rows(&run);
    assert!(
        after
            .iter()
            .any(|r| r.starts_with("zaaa") || r.starts_with("zaa")),
        "{after:?}"
    );
    assert_eq!(
        after.iter().map(|r| r.matches('z').count()).sum::<usize>(),
        1
    );
}

/// Invariant: In a field of several lines Up and Down move the caret a line, so the next character goes in on that line, and with Shift held they select what they pass.
/// Regression: The field was never told where its lines were drawn, so Up and Down did nothing and an address was corrected a character at a time from its end.
/// Owner: app
#[test]
fn up_and_down_move_the_caret_a_line_in_a_wrapped_address() {
    let mut run = check_an_address();
    for _ in 0..48 {
        run.input(Input::Key(Key::Char('a')));
    }
    run.rest();
    let lines = rows(&run).len();
    assert!(lines >= 2, "the address wraps: {:?}", rows(&run));
    let line_of_z = |run: &Run| rows(run).iter().position(|r| r.contains('z'));
    run.input(Input::Key(Key::Up));
    run.input(Input::Key(Key::Char('z')));
    run.rest();
    assert_eq!(line_of_z(&run), Some(lines - 2), "{:?}", rows(&run));
    run.input(Input::Key(Key::Backspace));
    run.input(Input::Key(Key::Down));
    run.input(Input::Key(Key::Char('z')));
    run.rest();
    assert_eq!(line_of_z(&run), Some(lines - 1), "{:?}", rows(&run));
    // From after the z, up a line with Shift: all between is selected, and one key takes it out.
    run.input(Input::Shift { held: true });
    run.input(Input::Key(Key::Up));
    run.input(Input::Shift { held: false });
    run.input(Input::Key(Key::Backspace));
    run.rest();
    let left: usize = rows(&run).iter().map(|r| r.replace(' ', "").len()).sum();
    assert!(left < 48 && line_of_z(&run).is_none(), "{:?}", rows(&run));
}
