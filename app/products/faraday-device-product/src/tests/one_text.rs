//! The words one component or one function gives every screen: the medium's noun on Files and in
//! a rename, and the one search over a tool, the codes and a vault's entries, as a person types.

use std::path::Path;

use faraday_fixture_adapters::Fixtures;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_port::storage::Carry;
use faraday_present::Pressed as _;
use faraday_strings::EN;
use faraday_text::Text;

use super::{AppPress, Contents, Press, Run, contents, go_to, key, open_the_vault};

fn typed(run: &mut Run, text: &str) {
    for c in text.chars() {
        key(run, Key::Char(c));
    }
}

/// The product on Files with two files waiting in the Outbox, started from an SD card or a stick.
fn on_files(card: bool) -> Run {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(1400, 900, 96);
    if card {
        fixtures.boots_from_card();
    }
    fixtures.carrying(Carry {
        inbox: Vec::new(),
        outbox: vec![
            (Text::of("a.txt"), Bytes::new(b"note".to_vec())),
            (Text::of("b.txt"), Bytes::new(b"note".to_vec())),
        ],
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

/// Invariant: Files names the medium the device boots from where it says what waits for it: a card says "For the card or stick" and a stick "For the stick", and the line under a rename that another waiting file's name refuses says "for the card or stick" or "for the stick" with it.
/// Regression: The Outbox's heading and the rename's refusal said "stick" on every medium, while the backups list and the stick's own page said "card or stick" on a card.
/// Owner: app
#[test]
fn files_name_the_medium_the_device_boots_from() {
    use faraday_files_area::FilesPress;
    for (card, heading, medium) in [
        (
            false,
            EN.medium_for_the_stick,
            EN.medium_for_the_stick_inline,
        ),
        (
            true,
            EN.medium_for_the_card_or_stick,
            EN.medium_for_the_card_or_stick_inline,
        ),
    ] {
        let mut run = on_files(card);
        let heads = |run: &Run, word: &str| run.texts().iter().any(|t| t.starts_with(word));
        assert!(heads(&run, heading), "{card}: {:?}", run.texts());
        let other = if card {
            EN.medium_for_the_stick
        } else {
            EN.medium_for_the_card_or_stick
        };
        assert!(!heads(&run, other), "{card}: {:?}", run.texts());
        let another = EN.rename_taken_outbox.split('{').next().unwrap_or_default();
        // A name another waiting file has is refused in the medium's words: whichever file the
        // menu is of, one of the two names is the other's.
        run.touch_where(super::files_press(|f| matches!(f, FilesPress::Menu(_))));
        run.touch_where(super::files_press(|f| matches!(f, FilesPress::Rename(_))));
        run.rest();
        let mut refused = false;
        for stem in ["a", "b"] {
            for _ in 0..5 {
                key(&mut run, Key::Backspace);
            }
            typed(&mut run, stem);
            run.rest();
            // The line wraps under the field: its first part names the medium.
            refused |= run
                .texts()
                .iter()
                .any(|t| t.starts_with(another) && t.contains(medium));
        }
        assert!(refused, "{card}: {:?}", run.texts());
    }
}

/// The product on Home, in the Tools catalog, with `find` typed into its search.
fn find_typed(find: &str) -> Run {
    let mut run = Run::start();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Tools),
    ))));
    typed(&mut run, find);
    run.rest();
    run
}
