//! Tab and Escape in a vault page's passphrase box (04 §12.6.7): Escape leaves the box and then
//! the page, and Tab goes on to the box's eye. Where Enter goes on to the next box the focus ring
//! goes with it, so what is typed next is in that box. Run whole by drawn presses and keys.

use faraday_pass_field::{Press as PassPress, Which};
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_vault_list::{Card, CreatePress, Press as ListPress};
use faraday_vault_unlock::Press as Unlock;

use super::vault_rekey::{opened, unlock_page};
use super::{Contents, Run, at_vaults, contents, open_the_vault, vaults_list_page};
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

/// Tab pressed until the focus ring is on the control whose press `is`, as a person walks there.
fn tab_to(run: &mut Run, is: impl Fn(&Press) -> bool) {
    for _ in 0..60 {
        key(run, Key::Tab);
        if run.runtime.focused().is_some_and(&is) {
            return;
        }
    }
    panic!("Tab never reached it: {:?}", run.texts());
}

fn create(p: &Press) -> Option<&CreatePress> {
    match p {
        Press::Vaults(faraday_vaults::Press::List(ListPress::Flow(FlowPress::Own(p)))) => Some(p),
        _ => None,
    }
}

/// Invariant: On Make a new vault, Tab walks past both passphrase boxes and round to the name; from there Enter goes on to the first passphrase box and again to the second, what is typed after each goes into the box it went on to, and Enter there makes the vault.
/// Regression: Tab went from the second box back to the first one's eye, whose press the two eyes share, and never further; and Enter moved the page's focus and not the ring, so typing went back into the box just left.
/// Owner: app
#[test]
fn from_a_ringed_box_enter_takes_typing_on_to_the_next() {
    let mut run = Run::at_new_vault(1366, 768, 96);
    tab_to(&mut run, |p| {
        matches!(create(p), Some(CreatePress::Card(Card::Name)))
    });
    run.typed("x");
    key(&mut run, Key::Enter);
    run.typed("correct horse");
    key(&mut run, Key::Enter);
    run.typed("correct horse");
    key(&mut run, Key::Enter);
    assert!(
        !run.texts().iter().any(
            |t| t.contains(EN.vaults_each_passphrase) || t.contains(EN.vaults_every_passphrase)
        ),
        "{:?}",
        run.texts()
    );
    assert_eq!(run.page(), unlock_page(), "{:?}", run.texts());
}

/// Invariant: With Tab's focus ring on the first box of Change passphrase, Enter goes on to the second, the new passphrase typed there is its repeat, and Enter saves.
/// Regression: Enter moved the dialog's focus and not the ring, so the repeat was typed into the first box and Save was refused.
/// Owner: app
#[test]
fn from_the_ringed_first_box_enter_takes_the_repeat_to_the_second() {
    let mut run = opened(Some([7; 32]));
    run.touch_where(contents(|c| matches!(c, Contents::ChangePassphrase)));
    run.rest();
    tab_to(
        &mut run,
        contents(|c| matches!(c, Contents::RekeyPass(PassPress::Box(Which::First)))),
    );
    run.typed("a new passphrase");
    key(&mut run, Key::Enter);
    run.typed("a new passphrase");
    key(&mut run, Key::Enter);
    assert_eq!(run.page(), unlock_page(), "{:?}", run.texts());
}
