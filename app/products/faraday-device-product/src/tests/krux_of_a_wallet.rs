//! The Krux codes tool making a code of a loaded wallet, by presses alone.

use faraday_krux::{Press as KruxPress, Slot, Source};
use faraday_pass_field::{Press as PassPress, Which};
use faraday_port::event::{Input, Key};
use faraday_present::Pressed as _;
use faraday_strings::EN;

use super::krux_reads::krux;
use super::{Run, open_keys_page};
use crate::{AppPress, Press};

const PASSPHRASE: &str = "krux test";

fn typed_into(run: &mut Run, slot: Slot, which: Which) {
    run.touch_where(krux(
        |k| matches!(k, KruxPress::Pass(s, PassPress::Box(w)) if *s == slot && *w == which),
    ));
    for c in PASSPHRASE.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
}

fn onward(run: &mut Run) {
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
}

/// Invariant: A wallet the device holds is a row of the Krux tool's Contents, and the code made of it under a passphrase opens again under that passphrase to the same wallet.
/// Regression: Contents lists the keys alone, so a wallet's descriptor reaches a Krux device only by typing it.
/// Owner: app
#[test]
fn a_loaded_wallet_is_made_a_code_that_checks() {
    let mut run = Run::start_cameras(480, 640, 286, &["Camera"]);
    run.watch_text();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Scan,
    ))));
    run.rest();
    run.fixtures
        .camera_sees_qr(super::restore_load_wallet::DESCRIPTION.as_bytes());
    run.rest();
    run.hold(&Press::App(AppPress::Device(faraday_device::Press::Files(
        faraday_files_area::Press::Files(faraday_files_area::FilesPress::WalletHold),
    ))));
    run.rest();
    open_keys_page(&mut run, faraday_kernel::Tool::KruxCode);
    onward(&mut run);
    run.touch_where(krux(|k| {
        matches!(k, KruxPress::Source(Source::Wallet(_)))
    }));
    run.rest();
    onward(&mut run);
    typed_into(&mut run, Slot::Make, Which::First);
    typed_into(&mut run, Slot::Make, Which::Again);
    run.fixtures.randomness([7; 32]);
    onward(&mut run);
    let until = |run: &mut Run, done: &dyn Fn(&Run) -> bool| {
        for _ in 0..40 {
            if done(run) {
                return;
            }
            run.rest();
        }
    };
    until(&mut run, &|run| {
        run.draws_where(krux(|k| *k == KruxPress::Check))
    });
    run.touch_where(krux(|k| *k == KruxPress::Check));
    typed_into(&mut run, Slot::Check, Which::First);
    onward(&mut run);
    let checked = |run: &Run| run.texts().iter().any(|t| t == EN.kef_checked);
    until(&mut run, &checked);
    assert!(checked(&run), "{:?}", run.texts());
}
