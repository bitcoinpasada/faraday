//! Generate with dice in the Krux codes tool, by presses and keys alone.

use faraday_krux::{Press as KruxPress, Slot};
use faraday_pass_field::{Press as PassPress, Which};
use faraday_port::event::{Input, Key};
use faraday_present::{FlowPress, Pressed as _};
use faraday_randomness::Pad;

use super::krux_reads::krux;
use super::{KeysPress, Run, open_keys_page};
use crate::{AppPress, Press};

fn own(p: KruxPress) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::Krux(FlowPress::Own(p)),
    )))
}

fn onward(run: &mut Run) {
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
}

/// Invariant: On the Krux tool's passphrase step Generate with dice opens the pad, a face pressed and digits typed are its rolls, the word they make opens the word list, and Enter makes the words the passphrase the code is sealed under.
/// Regression: The page gives the entry no keys, or Enter goes to the focused control, so a passphrase cannot be rolled there.
/// Owner: app
#[test]
fn a_krux_passphrase_is_rolled_with_dice() {
    let mut run = Run::start_cameras(480, 640, 286, &[]);
    run.watch_text();
    open_keys_page(&mut run, faraday_kernel::Tool::KruxCode);
    onward(&mut run);
    run.touch_where(krux(|k| {
        matches!(k, KruxPress::Pass(Slot::Text, PassPress::Box(Which::First)))
    }));
    run.typed("a note to keep");
    onward(&mut run);
    run.touch(&own(KruxPress::Dice));
    run.rest();
    run.touch(&own(KruxPress::Pad(Pad::Face(1))));
    run.typed("1111");
    run.rest();
    assert!(run.page_lines().iter().any(|t| t == "abacus"));
    run.touch_where(krux(|k| matches!(k, KruxPress::Pad(Pad::Word(..)))));
    run.rest();
    assert_eq!(run.sheets(), 1, "the word list");
    run.input(Input::Key(Key::Escape));
    run.rest();
    assert_eq!(run.sheets(), 0);
    run.typed(&"1".repeat(25));
    run.input(Input::Key(Key::Enter));
    run.rest();
    assert!(
        !run.draws_where(krux(|k| matches!(k, KruxPress::Pad(_)))),
        "the entry is put away: {:?}",
        run.texts()
    );
    run.fixtures.randomness([7; 32]);
    onward(&mut run);
    for _ in 0..40 {
        if run.draws_where(krux(|k| *k == KruxPress::Check)) {
            break;
        }
        run.rest();
    }
    run.touch_where(krux(|k| *k == KruxPress::Check));
    run.touch_where(krux(|k| {
        matches!(
            k,
            KruxPress::Pass(Slot::Check, PassPress::Box(Which::First))
        )
    }));
    run.typed(&"abacus".repeat(6));
    onward(&mut run);
    let checked = |run: &Run| {
        run.texts()
            .iter()
            .any(|t| t == faraday_strings::EN.kef_checked)
    };
    for _ in 0..40 {
        if checked(&run) {
            break;
        }
        run.rest();
    }
    assert!(checked(&run), "{:?}", run.texts());
}
