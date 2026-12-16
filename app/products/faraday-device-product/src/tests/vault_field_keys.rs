//! Tab and Escape in a vault page's passphrase box (04 §12.6.7): Escape leaves the box and then
//! the page, and Tab goes on to the box's eye. Run whole by drawn presses and keys.

use faraday_pass_field::{Press as PassPress, Which};
use faraday_port::event::{Input, Key};
use faraday_vault_unlock::Press as Unlock;

use super::{Run, at_vaults, open_the_vault, vaults_list_page};
use crate::Press;

fn on_unlock(p: Unlock) -> Press {
    Press::Vaults(faraday_vaults::Press::Unlock(p))
}

fn key(run: &mut Run, key: Key) {
    run.input(Input::Key(key));
    run.rest();
}

/// Invariant: On Unlock, Escape in the passphrase's box leaves the box and not the page: what was typed stays and keys typed then go nowhere; pressed again, the box takes the rest and the passphrase opens the vault. With the box left, a second Escape goes back to the list. Tab from the box reaches its eye.
/// Regression: Escape in the box left Unlock at once, as the box declared no route for its keys.
/// Owner: app
#[test]
fn escape_on_unlock_leaves_the_box_then_the_page_and_tab_reaches_the_eye() {
    let mut run = at_vaults();
    open_the_vault(&mut run);
    run.watch_text();
    let unlock = run.page();
    run.typed("test va");
    key(&mut run, Key::Escape);
    assert_eq!(run.page(), unlock, "the box is left, not the page");
    run.typed("zzz");
    key(&mut run, Key::Escape);
    assert_eq!(run.page(), vaults_list_page(), "the second Escape leaves");

    open_the_vault(&mut run);
    run.typed("test va");
    key(&mut run, Key::Tab);
    key(&mut run, Key::Enter);
    assert!(
        run.texts().iter().any(|t| t == "test va"),
        "Tab, then Enter, opens the eye: {:?}",
        run.texts()
    );
    // The first Escape puts away the tooltip Tab raised on the eye, the second leaves the box.
    key(&mut run, Key::Escape);
    key(&mut run, Key::Escape);
    run.typed("zzz");
    run.touch(&on_unlock(Unlock::Pass(PassPress::Box(Which::First))));
    run.rest();
    key(&mut run, Key::End);
    run.typed("ult");
    run.touch(&on_unlock(Unlock::Unlock));
    run.rest();
    let contents = faraday_vaults::ANCHORS[2];
    assert_eq!(
        run.page(),
        (contents.scope, contents.n),
        "{:?}",
        run.texts()
    );
}
