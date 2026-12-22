//! What a backup's sticks hold, read off the sticks (`docs/BACKUP-FLOW.md` §10.2, §15.6): Back up
//! by the presses a person makes, Lock and write, every stick written, then each vault file opened
//! with the test kit's reader and compared with what the plan puts in that vault. What a vault is
//! to hold is written here as the person gave it, never as Faraday's own rule says it.

#![cfg(test)]

use faraday_backup::Press as BackUp;
use faraday_backup::board::{BoardPress, Chip, Ready, Thing, Zone};
use faraday_create::Press as Create;
use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_plan::Item;
use faraday_port::event::{Input, Key};
use faraday_port::storage::StickId;
use faraday_present::FlowPress;
use faraday_pass_field::{Press as PassPress, Which};
use faraday_text::Text;

use super::backup_flow_way_in::{backup_flow_page, kept_by};
use super::backup_vault_save::at_the_plan_from;
use super::{
    ORDINARY, Run, back_up, back_up_continue, create_flow, has,
};
use crate::Press;

const WIDE: (u16, u16, u16) = (1366, 768, 96);

/// The passphrase the wallet's key is made with, where a row has one.
const PASS: &str = "correct horse";

fn own(p: BackUp) -> Press {
    back_up(FlowPress::Own(p))
}

fn press(run: &mut Run, p: &Press) {
    run.scroll_to(p);
    run.touch(p);
    run.rest();
}

fn board(run: &mut Run, p: BoardPress) {
    press(run, &own(BackUp::Board(Box::new(p))));
}

fn forward(run: &mut Run) {
    press(run, &back_up_continue());
}

/// An empty vault open, a key typed in, a wallet made on it, and Back up's plan reached.
fn at_the_plan() -> Run {
    let vault = faraday_testkit::empty_vault("Home", 0x31).unwrap_or_default();
    at_the_plan_from(super::with_a_vault_given(vault, WIDE, Some([7; 32])))
}

/// [`at_the_plan`], [`PASS`] added to the wallet's key from the plan.
fn at_the_plan_with_a_passphrase() -> Run {
    let mut run = at_the_plan();
    press(&mut run, &own(BackUp::AddPassphrase));
    let pass = |p| create_flow(FlowPress::Own(Create::SlotPass(p)));
    for which in [Which::First, Which::Again] {
        run.touch(&pass(PassPress::Box(which)));
        run.typed(PASS);
    }
    // Typed on a hardware keyboard, the passphrase is shown once before it is used.
    run.touch(&pass(PassPress::Eye));
    run.rest();
    press(&mut run, &create_flow(FlowPress::Own(Create::SlotPassAdd)));
    for _ in 0..3 {
        press(&mut run, &create_flow(FlowPress::continue_hit()));
    }
    run
}

/// `thing` of the list added to `zone` from its menu.
fn add(run: &mut Run, thing: Thing, zone: Zone) {
    board(run, BoardPress::Menu(Chip::List(thing)));
    board(run, BoardPress::MenuTo(zone));
}

/// The checklist's item `item` open.
fn open(run: &mut Run, item: Item) {
    let row = own(BackUp::Open(item));
    if has(run, &row) {
        press(run, &row);
    }
}

/// From the plan: on to the checklist, the templates printed and the words typed back.
fn words_on_paper_checked(run: &mut Run) {
    forward(run);
    open(run, Item::Templates);
    forward(run);
    forward(run);
    run.typed(ORDINARY);
    run.input(Input::Key(Key::Enter));
    run.rest();
    forward(run);
}

/// Lock and write pressed, then each vault file written to an empty stick put in at Write, as the
/// test kit reads it.
fn sticks_after(run: &mut Run) -> Vec<Vec<String>> {
    open(run, Item::Sticks);
    forward(run);
    let (_kit, next) = a_stick_put_in(run);
    vault_files(&next)
}

/// The process after the lock `run` made, an empty stick put in at Write and taken for the plan's.
pub(super) fn a_stick_put_in(run: &Run) -> (super::Kit, Run) {
    let kit = super::Kit::with_an_empty_stick();
    let mut fixtures = Fixtures::device(&kit.0);
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(kept_by(run));
    let mut next = Run::start_with(fixtures, 480, 640);
    let stick = || StickId(Text::of("stick"));
    next.fixtures.input(&[Scripted::Stick(stick(), false)]);
    next.settle();
    next.watch_text();
    // A lock from another page comes back on Home, with the backup's row there, under Unlock for the
    // vault that waits.
    if next.page() != backup_flow_page() {
        let resume = |p: &Press| {
            let going = faraday_kernel::session::Going::Create;
            super::session_press(p) == Some(&faraday_present::SessionPress::Resume(going))
        };
        for _ in 0..4 {
            if !next.draws_where(resume) {
                next.input(Input::Back);
                next.rest();
            }
        }
        assert!(next.draws_where(resume), "{:?}", next.texts());
        next.touch_where(resume);
        next.rest();
        assert_eq!(next.page(), backup_flow_page(), "{:?}", next.texts());
    }
    next.fixtures.input(&[Scripted::Stick(stick(), true)]);
    next.settle();
    next.rest();
    if has(&next, &super::backup_flow_make::forward_press()) {
        super::backup_flow_make::forward(&mut next);
    }
    for _ in 0..20 {
        next.settle();
        next.rest();
    }
    (kit, next)
}

/// Each vault file written to a stick of `next`, as the test kit reads it.
pub(super) fn vault_files(next: &Run) -> Vec<Vec<String>> {
    next.fixtures
        .written()
        .iter()
        .filter(|(_, name, _)| name.as_str().ends_with(".kdbx"))
        .filter_map(|(id, name, _)| next.fixtures.on_stick(id, name.as_str()))
        .map(|file| faraday_testkit::backup_lines(file).unwrap_or_default())
        .collect()
}

/// Invariant: With the words on paper and the passphrase alone in a vault, the vault file on the stick holds the passphrase and no words.
/// Regression: Save into had no writer for a passphrase kept alone, so the item read done, the stick was written, and the passphrase was in no backup.
/// Owner: app
#[test]
fn a_passphrase_kept_alone_is_on_the_stick() {
    let mut run = at_the_plan_with_a_passphrase();
    board(&mut run, BoardPress::Plan(Ready::PaperAndVault));
    board(&mut run, BoardPress::Customize);
    let vault = Zone::Vault(0, 0, 0);
    board(&mut run, BoardPress::Off(vault, Thing::Seed(0)));
    add(&mut run, Thing::Pass(0), vault);
    for (place, thing) in [
        (1, Thing::Pass(0)),
        (1, Thing::Whole),
        (0, Thing::Whole),
    ] {
        board(&mut run, BoardPress::Off(Zone::Paper(place), thing));
    }
    words_on_paper_checked(&mut run);
    open(&mut run, Item::Vault(0));
    // Save into, on to the envelopes, the envelopes ready.
    for _ in 0..3 {
        forward(&mut run);
    }
    let sticks = sticks_after(&mut run);
    assert_eq!(sticks.len(), 1, "one stick: {:?}", run.texts());
    assert!(
        sticks[0].contains(&format!("passphrase {PASS}")),
        "{:?}",
        sticks[0]
    );
    assert!(
        !sticks[0].iter().any(|l| l.contains(ORDINARY)),
        "{:?}",
        sticks[0]
    );
}
