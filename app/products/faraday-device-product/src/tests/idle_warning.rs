//! The idle warning on the device: the next key, Back or Forward puts it away and does nothing
//! else, as in Faraday Demo (both products ask `faraday_device::frame::warning_keys`).

use faraday_port::event::{Input, Key};

use super::{
    Contents, Press, Run, at_vaults, contents, keys_of, open_the_vault, shows, to_seed_type,
};

/// A vault open with two typed letters on the seed field, left alone until the idle warning
/// comes up.
fn at_the_warning() -> Run {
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
    run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    run.watch_text();
    to_seed_type(&mut run);
    keys_of(&mut run, "ab");
    for _ in 0..90 {
        if run.sheets() == 1 {
            break;
        }
        run.fixtures.advance(60_000);
        run.settle();
    }
    assert_eq!(run.sheets(), 1, "the idle warning came up");
    run
}

/// Invariant: The idle warning takes the next key, Enter, Back or Forward on the device and goes, and what was typed under it is as it was.
/// Regression: Back or Forward reached the page under the warning while it stayed up saying "Locking soon", or a key typed into the words beneath it.
/// Owner: app
#[test]
fn the_idle_warning_takes_a_key_back_or_forward_and_goes() {
    for input in [
        Input::Key(Key::Char('c')),
        Input::Key(Key::Enter),
        Input::Back,
        Input::Forward,
    ] {
        let mut run = at_the_warning();
        run.input(input);
        run.rest();
        assert_eq!(run.sheets(), 0, "{input:?} put the warning away");
        assert!(
            shows(&run, "ab") && !shows(&run, "abc"),
            "{input:?}: {:?}",
            run.texts()
        );
    }
}
