//! The words one component or one function gives every screen: the medium's noun on Files and in
//! a rename, and the one search over a tool, the codes and a vault's entries, as a person types.

use std::path::Path;
use std::sync::Arc;

use faraday_fixture_adapters::Fixtures;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_port::storage::Carry;
use faraday_present::Pressed as _;
use faraday_runtime::{Runtime, Workers};
use faraday_strings::EN;
use faraday_text::Text;

use super::{AppPress, Contents, NoWake, Press, Run, contents, go_to, key, open_the_vault, shows};
use crate::Device;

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
    let mut run = Run {
        runtime: Runtime::new(Device, Arc::new(NoWake), Workers::Inline),
        fixtures,
        last: Vec::new(),
        size: (1400, 900),
    };
    run.settle();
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
        assert!(shows(&run, heading), "{card}: {:?}", run.texts());
        let other = if card {
            EN.medium_for_the_stick
        } else {
            EN.medium_for_the_card_or_stick
        };
        assert!(!shows(&run, other), "{card}: {:?}", run.texts());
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
                .any(|t| t.starts_with("Another file") && t.contains(medium));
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

/// Invariant: Home's search finds Child seeds and passwords by "bip85", "BIP-85" and "bip 85" alike.
/// Regression: Three searches folded a typed word three ways, so one spelling of a standard's name found a thing where another did not.
/// Owner: app
#[test]
fn the_tools_search_finds_bip_85_however_it_is_spelled() {
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Session(faraday_present::SessionPress::Search(
            faraday_present::SearchPress::Tool(faraday_kernel::Tool::Bip85),
        )),
    )));
    for spelled in ["bip85", "BIP-85", "bip 85", "Bip_85"] {
        let run = find_typed(spelled);
        assert!(
            run.draws_where(|p| *p == tile),
            "{spelled:?} finds Child seeds"
        );
    }
    let run = find_typed("bip39x");
    assert!(
        !run.draws_where(|p| *p == tile),
        "a word that is not there finds nothing"
    );
}

/// Invariant: The codes screen's search keeps the entries whose title holds what is typed with case, punctuation and a space between letters and digits not counting: "account00" and "Account-01" find "Account 00" and "Account 01" and no other.
/// Regression: The codes search matched the typed text whole in lower case, so "account00" found nothing in "Account 00".
/// Owner: app
#[test]
fn the_codes_search_ignores_the_space_between_letters_and_digits() {
    for typed_text in ["account00", "ACCOUNT-01"] {
        let mut run = super::codes::at_the_codes(480, 640, 286);
        run.watch_text();
        run.touch(&Press::Vaults(faraday_vaults::Press::Totp(
            faraday_totp::Press::Search,
        )));
        typed(&mut run, typed_text);
        run.rest();
        run.scroll_where(|p| {
            matches!(
                p,
                Press::Vaults(faraday_vaults::Press::Totp(faraday_totp::Press::Row(_)))
            )
        });
        let rows = run
            .runtime
            .hits()
            .iter()
            .filter(|h| {
                matches!(
                    &h.press,
                    Press::Vaults(faraday_vaults::Press::Totp(faraday_totp::Press::Row(_)))
                )
            })
            .count();
        assert_eq!(rows, 1, "{typed_text} keeps the one entry it names");
    }
}

/// Invariant: A vault's search lists the entries whose title holds what is typed with case and punctuation not counting: "e-mail" finds the entry "Email".
/// Regression: The vault's search matched the typed text whole, so a hyphen in what was typed found nothing.
/// Owner: app
#[test]
fn a_vaults_search_ignores_punctuation_in_what_is_typed() {
    let mut run = super::at_vaults();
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
    let entries = |run: &Run| {
        run.runtime
            .hits()
            .iter()
            .filter(|h| contents(|c| matches!(c, Contents::Item(_)))(&h.press))
            .count()
    };
    run.scroll_where(contents(|c| matches!(c, Contents::Item(_))));
    assert_eq!(
        entries(&run),
        1,
        "{:?} {:?}",
        run.texts(),
        run.runtime
            .hits()
            .iter()
            .map(|h| h.press.kind())
            .collect::<Vec<_>>()
    );
    run.touch_where(contents(|c| matches!(c, Contents::Search)));
    typed(&mut run, "zzz");
    run.rest();
    assert_eq!(entries(&run), 0, "{:?}", run.texts());
    for _ in 0..3 {
        key(&mut run, Key::Backspace);
    }
    typed(&mut run, "E-MAIL");
    run.rest();
    run.scroll_where(contents(|c| matches!(c, Contents::Item(_))));
    assert_eq!(entries(&run), 1, "{:?}", run.texts());
}
