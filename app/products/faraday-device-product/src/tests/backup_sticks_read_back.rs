//! What a backup's sticks hold, read off the sticks (`docs/BACKUP-FLOW.md` §10.2, §15.6): Back up
//! by the presses a person makes, Lock and write, every stick written, then each vault file opened
//! with the test kit's reader and compared with what the plan puts in that vault. What a vault is
//! to hold is written here as the person gave it, never as Faraday's own rule says it.
//!
//! Each walk makes a wallet, a vault and a stick through the whole app, so each takes over a second.

#![cfg(test)]

use faraday_backup::Press as BackUp;
use faraday_backup::board::{BoardPress, Chip, Ready, Thing, Verb, Zone};
use faraday_create::Press as Create;
use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_pass_field::{Press as PassPress, Which};
use faraday_plan::Item;
use faraday_port::event::{Input, Key};
use faraday_port::storage::{Carry, StickId};
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_text::Text;

use super::backup_flow_way_in::{backup_flow_page, kept_by};
use super::backup_vault_save::at_the_plan_from;
use super::create_codex32::HAND_MADE;
use super::electrum_words::SEGWIT;
use super::{Contents, ORDINARY, Run, back_up, back_up_continue, contents, create_flow, has};
use crate::Press;

const WIDE: (u16, u16, u16) = (1366, 768, 96);

/// The passphrase the wallet's key is made with, where a row has one.
pub(super) const PASS: &str = "correct horse";

fn own(p: BackUp) -> Press {
    back_up(FlowPress::Own(p))
}

fn press(run: &mut Run, p: &Press) {
    run.scroll_to(p);
    run.touch(p);
    run.rest();
}

pub(super) fn board(run: &mut Run, p: BoardPress) {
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
    with_a_passphrase(at_the_plan())
}

/// [`PASS`] added to the wallet's key from the plan `run` stands on.
fn with_a_passphrase(mut run: Run) -> Run {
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

/// `thing` moved from place `p`'s paper into the plan's vault, by its chip's menu.
fn move_into_the_vault(run: &mut Run, p: usize, thing: Thing) {
    board(run, BoardPress::Menu(Chip::Placed(Zone::Paper(p), thing)));
    board(run, BoardPress::MenuVerb(Verb::Move));
    board(run, BoardPress::MenuTo(Zone::Vault(0, 0, 0)));
}

/// The passphrase and the wallet sheets taken off the two places' paper: the words alone are left.
fn off_the_paper(run: &mut Run) {
    for (place, thing) in [(1, Thing::Pass(0)), (1, Thing::Whole), (0, Thing::Whole)] {
        board(run, BoardPress::Off(Zone::Paper(place), thing));
    }
}

/// The checklist's item `item` open.
fn open(run: &mut Run, item: Item) {
    let row = own(BackUp::Open(item));
    if has(run, &row) {
        press(run, &row);
    }
}

/// From the plan: on to the checklist, the templates printed and the words typed back.
pub(super) fn words_on_paper_checked(run: &mut Run) {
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
fn sticks_after(run: &mut Run, names: &[&str]) -> Vec<Vec<String>> {
    open(run, Item::Sticks);
    forward(run);
    let (_kit, next) = sticks_put_in(run, names);
    let files = vault_files(&next);
    assert_eq!(
        files.len(),
        names.len(),
        "{:?} {:?}",
        run.texts(),
        next.texts()
    );
    files
}

/// Save into the one open vault, then on to the envelopes, and the envelopes ready; then
/// [`sticks_after`].
fn saved_and_written(run: &mut Run) -> Vec<String> {
    open(run, Item::Vault(0));
    for _ in 0..3 {
        forward(run);
    }
    sticks_after(run, &["stick"]).remove(0)
}

/// The process after the lock `run` made, an empty stick put in at Write and taken for the plan's.
pub(super) fn a_stick_put_in(run: &Run) -> (super::Kit, Run) {
    sticks_put_in(run, &["stick"])
}

/// The names of the files written to each stick of `next`, a stick a line, in the order written.
pub(super) fn written_names(next: &Run) -> Vec<Vec<String>> {
    let mut sticks: Vec<(StickId, Vec<String>)> = Vec::new();
    for (id, name, _) in next.fixtures.written() {
        let on = next.fixtures.on_stick(id, name.as_str());
        assert!(
            on.is_some_and(|b| !b.is_empty()),
            "{name:?} is on the stick"
        );
        let name = name.as_str().to_owned();
        match sticks.iter_mut().find(|(s, _)| s == id) {
            Some((_, names)) => names.push(name),
            None => sticks.push((id.clone(), vec![name])),
        }
    }
    sticks.into_iter().map(|(_, names)| names).collect()
}

/// [`a_stick_put_in`], the empty sticks `names` put in one after another.
pub(super) fn sticks_put_in(run: &Run, names: &[&str]) -> (super::Kit, Run) {
    let (kit, mut next) = with_sticks_out(kept_by(run), names);
    put_in_after_another(&mut next, names);
    (kit, next)
}

/// The process started from `carry`, the empty sticks `names` there and none of them put in.
pub(super) fn with_sticks_out(carry: Carry, names: &[&str]) -> (super::Kit, Run) {
    let kit = super::Kit::with_empty_sticks(names);
    let mut fixtures = Fixtures::device(&kit.0);
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(carry);
    let mut next = Run::start_with(fixtures, 480, 640);
    for name in names {
        next.fixtures.input(&[stick(name, false)]);
        next.settle();
    }
    next.watch_text();
    (kit, next)
}

fn stick(name: &str, attached: bool) -> Scripted {
    Scripted::Stick(StickId(Text::of(name)), attached)
}

/// The backup flow's Write card, from whatever page is up, and the sticks `names` put in one after
/// another.
pub(super) fn put_in_after_another(next: &mut Run, names: &[&str]) {
    // A lock from another page comes back on Home, with the backup's row there, under Unlock for the
    // vault that waits.
    if next.page() != backup_flow_page() {
        let resume = |p: &Press| {
            let going = faraday_kernel::session::Going::Create;
            super::session_press(p) == Some(&faraday_present::SessionPress::Resume(going))
        };
        for _ in 0..4 {
            if next.page() != backup_flow_page() && !next.draws_where(resume) {
                next.input(Input::Back);
                next.rest();
            }
        }
        // Back from a page opened over the flow is the flow itself.
        if next.page() != backup_flow_page() {
            assert!(next.draws_where(resume), "{:?}", next.texts());
            next.touch_where(resume);
            next.rest();
        }
        assert_eq!(next.page(), backup_flow_page(), "{:?}", next.texts());
    }
    for (n, name) in names.iter().enumerate() {
        if let Some(before) = n.checked_sub(1) {
            next.fixtures.input(&[stick(names[before], false)]);
            next.settle();
            next.rest();
        }
        next.fixtures.input(&[stick(name, true)]);
        next.settle();
        next.rest();
        if has(next, &super::backup_flow_make::forward_press()) {
            super::backup_flow_make::forward(next);
        }
        for _ in 0..20 {
            next.settle();
            next.rest();
        }
    }
}

/// Each vault file written to a stick of `next`, as the test kit reads it.
pub(super) fn vault_files(next: &Run) -> Vec<Vec<String>> {
    next.fixtures
        .written()
        .iter()
        .filter(|(_, name, _)| name.as_str().ends_with(".kdbx"))
        .filter_map(|(id, name, _)| next.fixtures.on_stick(id, name.as_str()))
        .map(|file| faraday_testkit::backup_lines(file).expect("the vault opens"))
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
    off_the_paper(&mut run);
    words_on_paper_checked(&mut run);
    let stick = saved_and_written(&mut run);
    assert!(stick.contains(&format!("passphrase {PASS}")), "{stick:?}");
    assert!(!stick.iter().any(|l| l.contains(ORDINARY)), "{stick:?}");
}

/// Invariant: With the words and the passphrase together in a vault, the vault file on the stick holds them as one key.
/// Regression: A save that left the passphrase out read as done, and the words alone on the stick restore another wallet.
/// Owner: app
#[test]
fn words_and_passphrase_together_are_on_the_stick() {
    let mut run = at_the_plan_with_a_passphrase();
    board(&mut run, BoardPress::Plan(Ready::PaperAndVault));
    board(&mut run, BoardPress::Customize);
    add(&mut run, Thing::Pass(0), Zone::Vault(0, 0, 0));
    off_the_paper(&mut run);
    words_on_paper_checked(&mut run);
    let stick = saved_and_written(&mut run);
    let key = format!("words {ORDINARY} + {PASS}");
    assert!(stick.contains(&key), "{stick:?}");
}

/// Invariant: With the passphrase in one vault of two, that vault's stick holds the words with it and the other's the words alone.
/// Regression: What one vault was to hold was asked of the other, so a stick held the passphrase the plan keeps away from it, or lacked it.
/// Owner: app
#[test]
fn two_vaults_that_differ_in_the_passphrase_are_each_on_their_stick() {
    let first = faraday_testkit::empty_vault("Second", 0x42).unwrap_or_default();
    let second = faraday_testkit::empty_vault("Home", 0x31).unwrap_or_default();
    let vaults = vec![("home.kdbx", second), ("second.kdbx", first)];
    let mut run = with_a_passphrase(at_the_plan_from(super::with_vaults_given(
        vaults,
        WIDE,
        Some([7; 32]),
    )));
    board(&mut run, BoardPress::Plan(Ready::TwoVaults));
    board(&mut run, BoardPress::Customize);
    add(&mut run, Thing::Pass(0), Zone::Vault(0, 0, 0));
    for place in 0..2 {
        for thing in [Thing::Pass(0), Thing::Whole] {
            let off = own(BackUp::Board(Box::new(BoardPress::Off(
                Zone::Paper(place),
                thing,
            ))));
            run.scroll_to(&off);
            if has(&run, &off) {
                press(&mut run, &off);
            }
        }
    }
    words_on_paper_checked(&mut run);
    open(&mut run, Item::Vault(0));
    forward(&mut run);
    super::backup_vault_lacks::second_unlocked(&mut run);
    super::backup_vault_lacks::back_at_back_up(&mut run);
    for _ in 0..4 {
        forward(&mut run);
    }
    let sticks = sticks_after(&mut run, &["stick", "stick2"]);
    let (together, alone) = (
        format!("words {ORDINARY} + {PASS}"),
        format!("words {ORDINARY}"),
    );
    let with = |line: &String| sticks.iter().filter(|s| s.contains(line)).count();
    assert_eq!((with(&together), with(&alone)), (1, 1), "{sticks:?}");
}

/// Invariant: With a share of a multisig wallet's description in a vault, the vault file on the stick holds that share.
/// Regression: Save into had no writer for a share of the description, so the item read done and the share was in no backup.
/// Owner: app
#[test]
fn a_share_of_the_description_is_on_the_stick() {
    let [wallet, _] = faraday_testkit::other_order_vaults().unwrap_or_default();
    let run = super::with_vaults_given(vec![("wallet.kdbx", wallet)], WIDE, None);
    let mut run = super::coins_moved::on_testnet_at(run, Some([7; 32]), WIDE);
    super::coins_moved::the_card_from_the_vault(&mut run);
    let begin = super::electrum_copy::backs_up;
    run.wheel_until(&begin, 40);
    run.touch_where(begin);
    run.rest();
    board(&mut run, BoardPress::Plan(Ready::PaperAndVault));
    board(&mut run, BoardPress::Customize);
    board(&mut run, BoardPress::Partials);
    let keep = own(BackUp::Board(Box::new(BoardPress::PartialsKeep)));
    if has(&run, &keep) {
        press(&mut run, &keep);
    }
    move_into_the_vault(&mut run, 0, Thing::Share(1));
    for (place, thing) in [
        (0, Thing::Whole),
        (1, Thing::Whole),
        (2, Thing::Whole),
        (1, Thing::Share(0)),
        (2, Thing::Share(2)),
    ] {
        board(&mut run, BoardPress::Off(Zone::Paper(place), thing));
    }
    forward(&mut run);
    super::backup_other_order::templates_and_copy(&mut run);
    let stick = saved_and_written(&mut run);
    let shares: Vec<_> = stick.iter().filter(|l| l.starts_with("share ")).collect();
    // The second of three shares, each short of one key, holds the wallet's second and third.
    let keys = ["CF2E083D: ", "5D388376: ", "9A6A2580: "];
    let held: Vec<_> = shares.iter().map(|s| keys.map(|k| s.contains(k))).collect();
    assert_eq!(held, [[false, true, true]], "{stick:?}");
    // The plan beside it is the one the board shows: that share in the vault, whose one stick is
    // at the first place.
    let plan = stick.iter().find(|l| l.starts_with("plan "));
    let says = |t: &str| plan.is_some_and(|p| p.split("; ").any(|l| l == t));
    assert!(says("spot vault0 seed2 wallet share1"), "{stick:?}");
    assert!(says("spot stick0.0 stick0"), "{stick:?}");
}

/// Invariant: With a codex32 string in a vault, the vault file on the stick holds that string.
/// Regression: Save into had no writer for a codex32 string, so the item read done and the string was in no backup.
/// Owner: app
#[test]
fn a_codex32_string_is_on_the_stick() {
    let vault = faraday_testkit::empty_vault("Home", 0x31).unwrap_or_default();
    let given = super::with_a_vault_given(vault, WIDE, Some([7; 32]));
    let mut run = string_a_for_the_vault(given);
    let stick = saved_and_written(&mut run);
    let string = format!("string {}", HAND_MADE[0]);
    assert!(stick.contains(&string), "{stick:?}");
}

/// The page of the one string that vault tab `from` keeps under Bitcoin keys, from the vaults.
fn on_the_string(run: &mut Run, from: usize) {
    run.touch(&Press::App(crate::AppPress::Open(super::Page::Vaults(
        faraday_vaults::Page::Vaults,
    ))));
    run.rest();
    // The list first, where no vault's page is shown: its rows follow the files' order.
    let tab = contents(move |c| *c == Contents::Tab(from));
    if !run.draws_where(&tab) {
        let mut rows: Vec<Press> = Vec::new();
        for hit in run.runtime.hits() {
            let row = matches!(
                hit.press,
                Press::Vaults(faraday_vaults::Press::List(
                    faraday_vault_list::Press::Open(_)
                ))
            );
            if row && !rows.contains(&hit.press) {
                rows.push(hit.press.clone());
            }
        }
        run.touch(&rows[from]);
        run.rest();
    }
    run.touch_where(&tab);
    run.rest();
    run.touch_where(contents(|c| *c == Contents::Kind(0)));
    run.rest();
    // Brought into view and pressed.
    run.bring_where(contents(|c| matches!(c, Contents::Item(_))));
    run.rest();
}

/// Presses of the string's page, one after another.
fn on_its_page<const N: usize>(run: &mut Run, presses: [Contents; N]) {
    for press in presses {
        run.touch_where(contents(move |c| *c == press));
        run.rest();
    }
}

/// Invariant: A codex32 string the plan keeps in a vault, found in another open vault, is brought to it by Move to on the string's own page: the vault's item, which waited for it, is done again with nothing typed and no Save into.
/// Regression: Save into asks for the string to be typed, so with its paper lost there would be no way on.
/// Owner: app
#[test]
fn move_to_brings_the_plans_string_to_its_vault() {
    let vault = |name, id| faraday_testkit::empty_vault(name, id).unwrap_or_default();
    let vaults = vec![
        ("home.kdbx", vault("Home", 0x31)),
        ("second.kdbx", vault("Second", 0x42)),
    ];
    let given = super::with_vaults_given(vaults, WIDE, Some([7; 32]));
    let mut run = string_a_for_the_vault(given);
    open(&mut run, Item::Vault(0));
    for _ in 0..3 {
        forward(&mut run);
    }
    // Write to sticks, the last item, is open or can be opened once every item before it is done.
    let all_done = |run: &Run| {
        has(run, &own(BackUp::Open(Item::Sticks))) || run.shows_text(EN.backup_flow_lock_and_write)
    };
    assert!(all_done(&run), "{:?}", run.texts());
    super::backup_vault_lacks::second_unlocked(&mut run);
    // In the other vault alone: copied there, and deleted from the plan's.
    on_the_string(&mut run, 0);
    on_its_page(&mut run, [Contents::CopyTo, Contents::CopyPick(0)]);
    on_the_string(&mut run, 0);
    let delete = Press::Vaults(faraday_vaults::Press::Contents(Contents::HoldDelete));
    run.hold(&delete);
    run.rest();
    super::backup_vault_lacks::back_at_back_up(&mut run);
    assert!(!all_done(&run), "the vault waits: {:?}", run.texts());
    on_the_string(&mut run, 1);
    on_its_page(
        &mut run,
        [Contents::MoveTo, Contents::CopyPick(0), Contents::CopyGo],
    );
    super::backup_vault_lacks::back_at_back_up(&mut run);
    assert!(all_done(&run), "it is there: {:?}", run.texts());
}

/// The single key of [`HAND_MADE`] at its checklist, the vault of `given` open, string A for the
/// plan's vault and everything before its item done.
fn string_a_for_the_vault(given: Run) -> Run {
    let run = super::backup_vault_save::vault_unlocked(given);
    let run = super::create_codex32::on_keys_from(at_home(run));
    let mut run = super::create_codex32::on_the_way_from(run, "hand", 2);
    let part = Press::App(crate::AppPress::Device(faraday_device::Press::Keys(
        super::KeysPress::AddKey(faraday_add_key::Press::Part),
    )));
    super::create_codex32::typing(&mut run, HAND_MADE[0]);
    press(&mut run, &part);
    super::create_codex32::typing(&mut run, HAND_MADE[1]);
    run.input(Input::Key(Key::Enter));
    run.rest();
    // The codex32 cards make the rest of the set, and what they lock in fills the slot.
    super::create_codex32::rest_made(&mut run);
    press(
        &mut run,
        &super::create_codex32::sheet(faraday_codex_shares::Press::Next),
    );
    let plan = own(BackUp::Board(Box::new(BoardPress::Plan(
        Ready::PaperAndVault,
    ))));
    for _ in 0..4 {
        let on = create_flow(FlowPress::continue_hit());
        if !has(&run, &plan) && has(&run, &on) {
            press(&mut run, &on);
        }
    }
    board(&mut run, BoardPress::Customize);
    board(&mut run, BoardPress::AddVault);
    // The vault's stick at place 1.
    board(&mut run, BoardPress::Chip(Chip::List(Thing::Vault(0))));
    board(&mut run, BoardPress::Zone(Zone::NewStick(0)));
    move_into_the_vault(&mut run, 0, Thing::String(0, 29));
    for place in 0..3 {
        board(&mut run, BoardPress::Off(Zone::Paper(place), Thing::Whole));
    }
    forward(&mut run);
    open(&mut run, Item::Templates);
    forward(&mut run);
    open(&mut run, Item::Codex32(0));
    // Shares C and D are on paper: their checks are skipped, D's page following C's.
    press(&mut run, &own(BackUp::OpenString(24)));
    for _ in 0..4 {
        let skip = own(BackUp::StringSkip);
        if has(&run, &skip) {
            press(&mut run, &skip);
        }
    }
    forward(&mut run);
    run
}

/// `run` on Home.
fn at_home(mut run: Run) -> Run {
    run.touch(&Press::App(crate::AppPress::Open(super::Page::Device(
        faraday_device::Page::Home,
    ))));
    run.rest();
    run
}

/// Back up's plan of an Electrum key of [`SEGWIT`]'s words and the extension [`PASS`], a vault open.
fn at_the_plan_of_electrum() -> Run {
    let vault = faraday_testkit::empty_vault("Home", 0x31).unwrap_or_default();
    let run = super::backup_vault_save::vault_unlocked(super::with_a_vault_given(
        vault,
        WIDE,
        Some([7; 32]),
    ));
    let mut run = super::electrum_words::on_the_electrum_form(run);
    super::electrum_words::add(&mut run, SEGWIT, PASS);
    let is = super::electrum_copy::is;
    run.touch_where(is(|s| matches!(s, faraday_present::SessionPress::Key(_))));
    run.rest();
    run.touch_where(is(|s| {
        matches!(s, faraday_present::SessionPress::ElectrumWallet(_))
    }));
    run.rest();
    assert!(super::electrum_copy::seek(
        &mut run,
        &super::electrum_copy::backs_up
    ));
    run.touch_where(super::electrum_copy::backs_up);
    run.rest();
    board(&mut run, BoardPress::Plan(Ready::PaperAndVault));
    board(&mut run, BoardPress::Customize);
    run
}

/// Invariant: With an Electrum seed's words and its extension together in a vault, the vault file on the stick holds them as one key.
/// Regression: The extension was left out of the record the item read done by, and the words alone restore another wallet.
/// Owner: app
#[test]
fn electrum_words_and_extension_together_are_on_the_stick() {
    let mut run = at_the_plan_of_electrum();
    add(&mut run, Thing::Pass(0), Zone::Vault(0, 0, 0));
    off_the_paper(&mut run);
    electrum_words_checked(&mut run);
    let stick = saved_and_written(&mut run);
    let key = format!("words {SEGWIT} + {PASS}");
    assert!(stick.contains(&key), "{stick:?}");
}

/// Invariant: With an Electrum seed's extension kept alone in a vault, the vault file on the stick holds the extension and no words.
/// Regression: The extension kept alone was written nowhere, and the item read done.
/// Owner: app
#[test]
fn an_electrum_extension_kept_alone_is_on_the_stick() {
    let mut run = at_the_plan_of_electrum();
    let vault = Zone::Vault(0, 0, 0);
    board(&mut run, BoardPress::Off(vault, Thing::Seed(0)));
    add(&mut run, Thing::Pass(0), vault);
    off_the_paper(&mut run);
    electrum_words_checked(&mut run);
    let stick = saved_and_written(&mut run);
    assert!(stick.contains(&format!("passphrase {PASS}")), "{stick:?}");
    assert!(!stick.iter().any(|l| l.contains(SEGWIT)), "{stick:?}");
}

/// From the plan of [`at_the_plan_of_electrum`]: on to the checklist, and its words typed back.
fn electrum_words_checked(run: &mut Run) {
    forward(run);
    open(run, Item::Copy(0));
    forward(run);
    run.typed(SEGWIT);
    run.input(Input::Key(Key::Enter));
    run.rest();
    forward(run);
}

/// Invariant: With another string A of a set of the same name in the vault, Save into asks before it is replaced: Keep leaves the item to do, Replace puts the plan's string there, and the stick holds it and not the old one.
/// Regression: The old string passed for the new one by its name, so the stick held a string that does not go together with the ones on paper.
/// Owner: app
#[test]
fn an_old_string_is_replaced_at_the_question() {
    let old = another_a();
    let fp = {
        let view = faraday_app_test::TestView::device().with_codex32_key(&HAND_MADE);
        let cx = view.ctx();
        let key = cx.view.session.keys().info(0);
        key.expect("the key").fingerprint
    };
    // The vault with the old string is unlocked once the key is made and planned.
    let home = faraday_testkit::empty_vault("Home", 0x31).unwrap_or_default();
    let second = faraday_testkit::string_vault("Second", 0x42, &old, fp.0).unwrap_or_default();
    let vaults = vec![("home.kdbx", home), ("second.kdbx", second)];
    let given = super::with_vaults_given(vaults, WIDE, Some([7; 32]));
    let mut run = string_a_for_the_vault(given);
    super::backup_vault_lacks::second_unlocked(&mut run);
    super::backup_vault_lacks::back_at_back_up(&mut run);
    let yes = own(BackUp::Replace(true));
    for answer in [false, true] {
        open(&mut run, Item::Vault(0));
        forward(&mut run);
        assert!(has(&run, &yes), "the question is drawn: {:?}", run.texts());
        run.touch(&own(BackUp::Replace(answer)));
        run.rest();
        assert!(!has(&run, &yes));
    }
    forward(&mut run);
    forward(&mut run);
    let stick = sticks_after(&mut run, &["stick"]).remove(0);
    let holds = |s: &str| stick.contains(&format!("string {s}"));
    assert_eq!(
        (holds(HAND_MADE[0]), holds(&old)),
        (true, false),
        "{stick:?}"
    );
}

/// String A of another set of [`HAND_MADE`]'s threshold and name.
#[expect(
    clippy::disallowed_methods,
    reason = "a mint: another set under the name of the test's"
)]
fn another_a() -> String {
    use faraday_bip::codex32::{Codex32, symbols_for};
    let secret = Codex32::from_seed(2, *b"hand", &[0x5a; 16]).expect("a secret");
    let made = secret.split(2, 3, &vec![9; symbols_for(16)]);
    let made = made.expect("a split");
    let mut strings = made.iter().map(|s| s.encode().as_str().to_lowercase());
    let named = |s: &String| s.starts_with("ms12handa");
    strings.find(named).expect("string A")
}

/// Invariant: A plan with the passphrase as a file on a stick, on a stick of its own or beside the vault, makes no checklist: Continue is refused on the plan with the file's name, nothing is locked, and with the file taken off the plan goes on.
/// Regression: The plan was locked, the stick was written empty and read written, and the key was let go: the passphrase was in no backup.
/// Owner: app
#[test]
fn a_file_no_stick_would_get_stops_the_plan() {
    a_passphrase_file_stops_the_plan(false);
}

/// Invariant: A passphrase as a file on the stick that keeps the vault makes no checklist either, and the vault's own file does not stand for it.
/// Regression: The stick was not empty, so it read written with the vault alone and the passphrase's file was on none.
/// Owner: app
#[test]
fn a_file_beside_a_vault_that_no_stick_would_get_stops_the_plan() {
    a_passphrase_file_stops_the_plan(true);
}

/// The passphrase put as a file on the vault's stick (`beside`) or on one of its own: Continue makes no
/// checklist and says why, nothing is locked, and with the file off its stick the plan goes on.
fn a_passphrase_file_stops_the_plan(beside: bool) {
    let mut run = at_the_plan_with_a_passphrase();
    run.watch_text();
    board(&mut run, BoardPress::Plan(Ready::PaperAndVault));
    board(&mut run, BoardPress::Customize);
    let vaults_place = (0..2).find(|&p| {
        let vault = own(BackUp::Board(Box::new(BoardPress::Zone(Zone::Files(p, 0)))));
        run.scroll_to(&vault);
        has(&run, &vault)
    });
    let vaults_place = vaults_place.expect("the vault's stick takes files");
    let zone = if beside {
        Zone::Files(vaults_place, 0)
    } else {
        Zone::NewStick(0)
    };
    add(&mut run, Thing::Pass(0), zone);
    forward(&mut run);
    let why = EN.backup_file_not_written.replace("{}", "");
    let lines = run.page_lines();
    assert!(lines.iter().any(|l| l.contains(why.trim())), "{lines:?}");
    assert!(!has(&run, &own(BackUp::Open(Item::Templates))), "{lines:?}");
    assert!(run.fixtures.kept().is_none(), "nothing is locked");
    // The rest of the plan stands: the file off its stick is all it takes.
    let zones = [zone, Zone::Files(0, 0), Zone::Files(0, 1)];
    let off = |z| own(BackUp::Board(Box::new(BoardPress::Off(z, Thing::Pass(0)))));
    let on = zones.into_iter().find(|&z| {
        run.scroll_to(&off(z));
        has(&run, &off(z))
    });
    press(&mut run, &off(on.expect("the file is still on its stick")));
    forward(&mut run);
    assert!(has(&run, &own(BackUp::Open(Item::Templates))));
}
