//! The Power sheet on a PC stick started with Secure Boot not on: the line to turn it back on
//! before Windows starts, the computer's usual BIOS key where its maker has a guide page, and the
//! guide's code (`docs/STARTER.md` §7.5).

use std::path::Path;

use faraday_fixture_adapters::Fixtures;
use faraday_port::event::SecureBootAtStart;
use faraday_strings::EN;

use super::{Run, press_power_off};

/// The device on Home, started as `secure_boot` says on a Framework laptop, from a card where
/// `card`, and the Power sheet asked for.
fn power_sheet(secure_boot: SecureBootAtStart, card: bool) -> Run {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(1400, 900, 96);
    fixtures.started_as(secure_boot, "Framework", "Laptop", "Laptop 13");
    if card {
        fixtures.boots_from_card();
    }
    let mut run = Run::start_with(fixtures, 1400, 900);
    run.watch_text();
    press_power_off(&mut run);
    run.watch_text();
    run
}

/// Whether the sheet draws `t`, wrapped onto as many lines as it took.
fn shows(run: &Run, t: &str) -> bool {
    let bare = |s: &str| s.split_whitespace().collect::<String>();
    bare(&run.texts().concat()).contains(&bare(t))
}

/// Invariant: On a PC stick started with Secure Boot off, the Power sheet says to turn it back on before Windows starts, names the computer's usual BIOS key from its maker's guide page, and shows the guide's address; started with Secure Boot on, or from the Pi's card, it says none of it.
/// Regression: The Power sheet never read how the computer started, so a person who turned Secure Boot off to start Faraday powered off with no word that Windows would not start with it off.
/// Owner: app
#[test]
fn the_power_sheet_reminds_to_turn_secure_boot_back_on() {
    let framework = faraday_guide::maker("Framework", "Laptop", "Laptop 13").expect("a maker page");
    let address = faraday_guide::guide_address(framework.id);

    let run = power_sheet(SecureBootAtStart::Off, false);
    assert_eq!(run.sheets(), 1, "the Power sheet is up");
    assert!(shows(&run, EN.power_secure_boot_off), "{:?}", run.texts());
    assert!(shows(&run, EN.power_bios_key), "{:?}", run.texts());
    assert!(shows(&run, framework.bios_key), "{:?}", run.texts());
    assert!(shows(&run, &address), "{:?}", run.texts());

    for (secure_boot, card) in [
        (SecureBootAtStart::On, false),
        (SecureBootAtStart::Off, true),
    ] {
        let run = power_sheet(secure_boot, card);
        assert!(
            !shows(&run, EN.power_secure_boot_off),
            "{secure_boot:?} card {card}"
        );
        assert!(
            !shows(&run, EN.power_bios_key),
            "{secure_boot:?} card {card}"
        );
        assert!(!shows(&run, &address), "{secure_boot:?} card {card}");
    }
}
