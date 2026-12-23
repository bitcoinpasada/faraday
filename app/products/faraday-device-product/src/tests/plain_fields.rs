//! The plain typed fields (a name, a find, a note) are one component, the text-field part: a key
//! moves the caret, Delete and Backspace take a character at it, a press places it, run whole by
//! drawn presses and keys.

use std::path::Path;

use faraday_files_area::FilesPress;
use faraday_fixture_adapters::Fixtures;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_port::storage::Carry;
use faraday_stick_visit::Press as Visit;
use faraday_text::Text;

use super::{
    AppPress, Contents, Kit, Press, Run, along, at_vaults, contents, files_press,
    files_press_visit, go_to, key, open_the_vault, press_at, shows,
};

fn typed(run: &mut Run, text: &str) {
    for c in text.chars() {
        key(run, Key::Char(c));
    }
}

/// The name before the extension, cleared: `text` typed in its place.
fn retyped(run: &mut Run, was: usize, text: &str) {
    for _ in 0..was {
        key(run, Key::Backspace);
    }
    typed(run, text);
}

/// The product with a file in the Outbox (waiting for the stick), on Files.
fn on_files_with_outbox(name: &str) -> Run {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(1400, 900, 96);
    fixtures.carrying(Carry {
        inbox: Vec::new(),
        outbox: vec![(Text::of(name), Bytes::new(b"note".to_vec()))],
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, 1400, 900);
    run.watch_text();
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    run
}

/// Invariant: A file waiting for the stick is renamed in its popup like any plain field: Left moves the caret, a character goes in at it, Backspace and Delete take the one before and after it, and Enter renames the file to what the field shows, the extension kept.
/// Regression: The popup pushed every character onto the end of the name and popped from it, so a caret move did nothing and a name could only be fixed from its end.
/// Owner: app
#[test]
fn a_file_waiting_for_the_stick_is_renamed_with_a_caret() {
    let mut run = on_files_with_outbox("note.txt");
    run.touch_where(files_press(|f| matches!(f, FilesPress::Menu(_))));
    run.touch_where(files_press(|f| matches!(f, FilesPress::Rename(_))));
    run.rest();
    retyped(&mut run, 4, "abcd");
    key(&mut run, Key::Left);
    key(&mut run, Key::Left);
    typed(&mut run, "X");
    assert!(shows(&run, "abXcd"), "{:?}", run.texts());
    key(&mut run, Key::Backspace);
    key(&mut run, Key::Delete);
    assert!(shows(&run, "abd"), "{:?}", run.texts());
    key(&mut run, Key::Enter);
    run.rest();
    assert!(
        run.texts().iter().any(|t| t == "abd.txt") && !run.texts().iter().any(|t| t == "note.txt"),
        "the file is renamed at the caret's edits: {:?}",
        run.texts()
    );
}

/// Shift held while the caret key `go` is pressed `times`.
fn with_shift(run: &mut Run, go: Key, times: usize) {
    use faraday_port::event::Input;
    run.input(Input::Shift { held: true });
    for _ in 0..times {
        key(run, go);
    }
    run.input(Input::Shift { held: false });
}

/// Invariant: In a plain field Shift with an arrow or Home selects from where the caret was, a character typed takes the selection's place, and Ctrl+A selects all of the field.
/// Regression: Shift and Ctrl+A reached no field, so a name could be replaced only by erasing it a character at a time.
/// Owner: app
#[test]
fn shift_with_an_arrow_and_ctrl_a_select_in_a_plain_field() {
    let mut run = on_files_with_outbox("note.txt");
    run.touch_where(files_press(|f| matches!(f, FilesPress::Menu(_))));
    run.touch_where(files_press(|f| matches!(f, FilesPress::Rename(_))));
    run.rest();
    retyped(&mut run, 4, "abcdef");
    with_shift(&mut run, Key::Left, 2);
    typed(&mut run, "X");
    assert!(shows(&run, "abcdX"), "{:?}", run.texts());
    key(&mut run, Key::Left);
    with_shift(&mut run, Key::Right, 1);
    typed(&mut run, "Y");
    assert!(shows(&run, "abcdY"), "{:?}", run.texts());
    key(&mut run, Key::Left);
    with_shift(&mut run, Key::Home, 1);
    typed(&mut run, "Z");
    assert!(shows(&run, "ZY"), "{:?}", run.texts());
    key(&mut run, Key::SelectAll);
    typed(&mut run, "new");
    key(&mut run, Key::Enter);
    run.rest();
    assert!(
        run.texts().iter().any(|t| t == "new.txt"),
        "what was typed over it all is the name: {:?}",
        run.texts()
    );
}

/// Invariant: A press in a field with Shift held selects from the caret to where it landed, and a character typed takes the selection's place.
/// Regression: The press moved the caret and let the selection go, or the field's own press put the caret at the end first.
/// Owner: app
#[test]
fn a_press_with_shift_held_selects_to_where_it_landed() {
    use faraday_port::event::Input;
    let mut run = on_files_with_outbox("note.txt");
    run.touch_where(files_press(|f| matches!(f, FilesPress::Menu(_))));
    run.touch_where(files_press(|f| matches!(f, FilesPress::Rename(_))));
    run.rest();
    retyped(&mut run, 4, "abcdef");
    run.rest();
    key(&mut run, Key::Left);
    let (x, y, _, h) = faraday_app_test::ink_text_rect(run.runtime.seen().ink, "abcdef")
        .expect("the name is drawn");
    run.input(Input::Shift { held: true });
    run.fixtures
        .input(&[faraday_fixture_adapters::Scripted::Touch(
            faraday_port::values::Point { x, y: y + h / 2 },
        )]);
    run.settle();
    run.input(Input::Shift { held: false });
    typed(&mut run, "Z");
    assert!(shows(&run, "Zf"), "{:?}", run.texts());
}

/// A kit of one stick, named `stick`, holding `note.txt`; `tag` keeps each test's folder its own.
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
fn stick_kit(tag: &str) -> Kit {
    let dir = std::env::temp_dir().join(format!(
        "device-product-plain-fields-{tag}-{}",
        std::process::id()
    ));
    let at = dir.join("stick");
    std::fs::create_dir_all(&at).expect("the kit folder");
    std::fs::write(at.join("note.txt"), b"note").expect("the file");
    Kit(dir)
}

/// Invariant: A stick file's Rename popup takes the caret too: a press on the name places it between the two characters nearest where it landed, and the next character goes in there.
/// Regression: The stick visit's popup pushed onto the end of the name, so a press on the field only focused it and Left, Right and Delete did nothing.
/// Owner: app
#[test]
fn a_press_on_a_stick_files_name_places_the_caret() {
    let kit = stick_kit("rename-press");
    let mut run = Run::start_kit(&kit.0, 1400, 900, 96);
    run.watch_text();
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    run.touch_where(files_press_visit(
        |p| matches!(p, Visit::Menu(_, _, n) if n.as_str() == "note.txt"),
    ));
    run.touch_where(files_press_visit(|p| matches!(p, Visit::Rename)));
    run.rest();
    retyped(&mut run, 4, "abcd");
    let at = along(&run, "abcd", 2, 4);
    press_at(&mut run, at);
    typed(&mut run, "X");
    assert!(shows(&run, "abXcd"), "{:?}", run.texts());
    key(&mut run, Key::Left);
    key(&mut run, Key::Delete);
    assert!(shows(&run, "abcd"), "{:?}", run.texts());
    key(&mut run, Key::Backspace);
    assert!(shows(&run, "acd"), "{:?}", run.texts());
}

/// Invariant: A new vault's name is a plain field of the text-field part: pressed, it takes the typing, Left and Delete work at the caret, a press on it places the caret, and Tab leaves it for the passphrase.
/// Regression: The name was a string the form pushed characters onto, so the caret keys did nothing, a press only focused it and a typed correction had to be made from the end.
/// Owner: app
#[test]
fn a_new_vaults_name_takes_a_caret_a_press_and_tab() {
    use faraday_present::FlowPress;
    use faraday_vault_list::{Card, CreatePress, Press as ListPress};
    let name = Press::Vaults(faraday_vaults::Press::List(ListPress::Flow(
        FlowPress::Own(CreatePress::Card(Card::Name)),
    )));
    let mut run = Run::at_new_vault(1400, 900, 96);
    run.touch(&name);
    typed(&mut run, "abcd");
    key(&mut run, Key::Left);
    key(&mut run, Key::Left);
    typed(&mut run, "X");
    assert!(shows(&run, "abXcd"), "{:?}", run.texts());
    key(&mut run, Key::Delete);
    assert!(shows(&run, "abXd"), "{:?}", run.texts());
    let at = along(&run, "abXd", 1, 4);
    press_at(&mut run, at);
    typed(&mut run, "Y");
    assert!(shows(&run, "aYbXd"), "{:?}", run.texts());
    key(&mut run, Key::Tab);
    typed(&mut run, "z");
    assert!(
        shows(&run, "aYbXd"),
        "Tab leaves the name for the passphrase: {:?}",
        run.texts()
    );
}

/// Invariant: The codes screen's search is a plain field of the text-field part: pressed, it takes the typing, Left and Delete work at the caret, and a press on its words places the caret.
/// Regression: The search was a string the screen pushed characters onto, so only Backspace edited it and a press on it only focused it.
/// Owner: app
#[test]
fn the_codes_search_takes_a_caret_a_delete_and_a_press() {
    let mut run = super::codes::at_the_codes(480, 640, 286);
    run.watch_text();
    let search = Press::Vaults(faraday_vaults::Press::Totp(faraday_totp::Press::Search));
    run.touch(&search);
    typed(&mut run, "xyz");
    key(&mut run, Key::Left);
    key(&mut run, Key::Delete);
    assert!(shows(&run, "xy"), "{:?}", run.texts());
    let at = along(&run, "xy", 1, 2);
    press_at(&mut run, at);
    typed(&mut run, "Q");
    assert!(shows(&run, "xQy"), "{:?}", run.texts());
}

/// The test vault unlocked, its Load sheet declined and its Entries kind open.
fn on_the_entries() -> Run {
    let mut run = at_vaults();
    open_the_vault(&mut run);
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    if run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))) {
        run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    }
    run.rest();
    run.watch_text();
    run.touch_where(contents(|c| matches!(c, Contents::Kind(2))));
    run.rest();
    run
}

/// Invariant: A vault entry's title is a plain field of the text-field part: pressed, it takes the typing, Left and Delete work at the caret, and a press on its words places the caret.
/// Regression: The form's title and username were strings the form pushed characters onto, so only Backspace edited them and a press on a field only focused it.
/// Owner: app
#[test]
fn an_entrys_title_takes_a_caret_a_delete_and_a_press() {
    let mut run = on_the_entries();
    run.touch_where(contents(|c| matches!(c, Contents::Add)));
    run.rest();
    run.touch_where(contents(|c| matches!(c, Contents::FormFocus(0))));
    typed(&mut run, "abcd");
    key(&mut run, Key::Left);
    key(&mut run, Key::Left);
    typed(&mut run, "X");
    key(&mut run, Key::Delete);
    assert!(shows(&run, "abXd"), "{:?}", run.texts());
    let at = along(&run, "abXd", 1, 4);
    press_at(&mut run, at);
    typed(&mut run, "Y");
    assert!(shows(&run, "aYbXd"), "{:?}", run.texts());
}

/// Invariant: The vault page's search is a plain field of the text-field part: pressed, it takes the typing, Left and Delete work at the caret, and a press on its words places the caret.
/// Regression: The search was a string the page pushed characters onto, so only Backspace edited it.
/// Owner: app
#[test]
fn the_vault_pages_search_takes_a_caret_a_delete_and_a_press() {
    let mut run = on_the_entries();
    run.touch_where(contents(|c| matches!(c, Contents::Search)));
    typed(&mut run, "xyz");
    key(&mut run, Key::Left);
    key(&mut run, Key::Delete);
    assert!(shows(&run, "xy"), "{:?}", run.texts());
    let at = along(&run, "xy", 1, 2);
    press_at(&mut run, at);
    typed(&mut run, "Q");
    assert!(shows(&run, "xQy"), "{:?}", run.texts());
}

/// Invariant: Home's find over the Tools catalog is the text-field part's field: typed to from the page with no press, Left and Delete work at the caret, and a press on its words places the caret.
/// Regression: Home forwarded only characters and Backspace to the search, so a caret key or Delete did nothing.
/// Owner: app
#[test]
fn homes_find_takes_a_caret_a_delete_and_a_press() {
    let mut run = Run::start();
    run.watch_text();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Tools),
    ))));
    typed(&mut run, "qzx");
    key(&mut run, Key::Left);
    key(&mut run, Key::Delete);
    assert!(shows(&run, "qz"), "{:?}", run.texts());
    let at = along(&run, "qz", 1, 2);
    press_at(&mut run, at);
    typed(&mut run, "Q");
    assert!(shows(&run, "qQz"), "{:?}", run.texts());
}
