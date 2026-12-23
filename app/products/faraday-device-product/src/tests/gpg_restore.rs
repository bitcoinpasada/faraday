//! A GPG key restored from its paperkey, by drawn presses alone: Restore from a paperkey under the
//! vault's GPG keys, the public key picked on the sheet (the sheet organism's, over the contents),
//! then the backup flow's cards: the paperkey typed back and the key kept in every vault of the
//! plan.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press; one that opens a vault works out its key too.

use std::path::Path;

use faraday_backup_flow::test_support::kept_gpg_restore_at_vaults;
use faraday_backup_flow::{Press as B, Step};
use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::backup_flow_made::keys_listed;
use super::backup_flow_make::{flow, forward, is_own, two_vault_files, unlock};
use super::backup_flow_way_in::{backup_flow_page, drawn};
use super::{Contents, Run, contents, gpg, open_the_vault};
use crate::{AppPress, Press};

/// A public key GnuPG made with no subkey, which Faraday does not restore.
pub(super) const NOT_RESTORED: &str =
    include_str!("../../../../../tools/vectors/paperkey/gpg-no-subkey.asc");

/// The product with the GPG test vault (one key, not `cert`'s) and `cert` in Files, the vault
/// unlocked on the small panel, its Load sheet declined and its GPG keys shown.
pub(super) fn at_the_gpg_keys(cert: Vec<u8>) -> Run {
    at_the_gpg_keys_with("restored.asc", cert)
}

/// The same, with the Inbox's one file named `name` and holding `bytes`.
pub(super) fn at_the_gpg_keys_with(name: &str, cert: Vec<u8>) -> Run {
    at_the_gpg_keys_with_files(vec![(name, cert)])
}

/// The same, with the Inbox holding each of `files`, by name and bytes.
pub(super) fn at_the_gpg_keys_with_files(files: Vec<(&str, Vec<u8>)>) -> Run {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: files
            .into_iter()
            .map(|(name, bytes)| {
                (
                    faraday_text::Text::of(name),
                    faraday_port::bytes::Bytes::new(bytes),
                )
            })
            .collect(),
        outbox: vec![(
            faraday_text::Text::of("test.kdbx"),
            faraday_port::bytes::Bytes::new(faraday_testkit::gpg_vault().unwrap_or_default()),
        )],
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, 480, 640);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    ))));
    open_the_vault(&mut run);
    run.typed(faraday_testkit::VAULT_PASSPHRASE);
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.touch_drawn(&contents(|c| matches!(c, Contents::LoadNotNow)));
    run.touch_where(contents(|c| matches!(c, Contents::Kind(4))));
    // The keys stand under the vault's head (Rename, Change passphrase, Memory): down to them.
    run.scroll_where(contents(|c| matches!(c, Contents::Item(_))));
    run
}

/// Restore from a paperkey pressed and the one public key of the sheet picked.
fn restore_begun(run: &mut Run) {
    run.touch_where(contents(|c| matches!(c, Contents::RestoreGpg)));
    run.touch(&gpg(faraday_gpg::Press::Pick(0)));
}

/// The records of the vault's GPG keys drawn now, by their place in the vault.
pub(super) fn key_rows(run: &Run) -> Vec<usize> {
    run.runtime
        .hits()
        .iter()
        .filter_map(|h| match h.press {
            Press::Vaults(faraday_vaults::Press::Contents(Contents::Item(i))) => Some(i),
            _ => None,
        })
        .collect()
}

/// A key of the kit's restored: the flow its public key `cert` began, brought back by a lock on
/// its Vaults card, its `vaults` vaults unlocked (the first test.kdbx, the next gpg.kdbx) and its
/// Make card shown. The sticks of the folder `kit` are pulled first.
pub(super) fn typing_back_on(kit: &Path, cert: &[u8], vaults: usize) -> Run {
    let mut fixtures = Fixtures::device(kit);
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(two_vault_files(kept_gpg_restore_at_vaults(cert, vaults)));
    let mut run = Run::start_with(fixtures, 480, 640);
    run.watch_text();
    if !kit.as_os_str().is_empty() {
        super::backup_kef_paper::plug(&mut run, false);
    }
    assert_eq!(run.page(), backup_flow_page(), "the kept restore opens");
    for v in 0..vaults {
        unlock(&mut run, v, v);
    }
    forward(&mut run);
    run
}

/// The same with no stick about.
pub(super) fn typing_back(cert: &[u8], vaults: usize) -> Run {
    typing_back_on(Path::new(""), cert, vaults)
}

/// Every line of `paperkey` typed on the Make card, each ended by Enter.
pub(super) fn type_back(run: &mut Run, paperkey: &str) {
    for line in paperkey.lines() {
        run.typed(line);
        run.input(Input::Key(Key::Enter));
    }
    run.rest();
}

/// "Restored into Vault {n}", as the Make card says it.
pub(super) fn restored_into(n: usize) -> String {
    EN.gpg_restore_into
        .replace("{}", &EN.backup_flow_vault_n.replace("{}", &n.to_string()))
}

/// Restore the key pressed: the flow goes on to its Lock card, and Back of it is the Make card,
/// which says of each of the plan's `N` vaults that the key was restored into it. Each vault,
/// opened, lists the key beside those it had.
pub(super) fn restored<const N: usize>(run: &mut Run) {
    forward(run);
    assert!(drawn(run, EN.backup_flow_card_lock), "{:?}", run.texts());
    run.input(Input::Back);
    run.rest();
    let lines = run.page_lines();
    for n in 1..=N {
        let said = restored_into(n);
        assert!(lines.contains(&said), "{said}: {lines:?}");
    }
    assert!(!run.draws_where(is_own(|b| matches!(b, B::NextLine | B::LineAgain(_)))));
    // The second vault, gpg.kdbx, holds a GPG key of its own.
    assert_eq!(keys_listed::<N>(run, 4), core::array::from_fn(|v| 1 + v));
}

/// Invariant: A GPG key's paperkey typed back line by line on its restore's Make card, then Restore the key, keeps the key in every vault of the plan and goes on to the lock: each vault lists it among its GPG keys, and the card, shown again by Back, says so of each and leaves no line to type.
/// Regression: The restore began on the GPG keys' page and kept its key in the one vault shown, so it was lost with that vault's stick, though its public key's plan had more.
/// Owner: app
#[test]
fn a_paperkey_typed_back_keeps_its_key_in_every_vault_of_the_plan() {
    let (cert, paperkey) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let mut run = typing_back(&cert, 2);
    assert!(
        line_shown(&run, 1),
        "line 1 is asked for: {:?}",
        run.texts()
    );
    type_back(&mut run, &paperkey);
    restored::<2>(&mut run);
}

/// The lines the restore page draws that name the paperkey's line being typed ("Line 1 of 24").
fn line_shown(run: &Run, n: u32) -> bool {
    let at = format!("Line {n} ");
    let alone = format!("Line {n}");
    run.texts()
        .iter()
        .any(|t| t.starts_with(&at) || *t == alone)
}

/// Invariant: Back from a restore's Make card shows its Vaults card and keeps the lines checked: the Make card shown again asks for the next one.
/// Regression: Back forgot every line typed, so a look at another card cost the person the whole paperkey.
/// Owner: app
#[test]
fn back_keeps_the_lines_checked() {
    let (cert, paperkey) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let mut run = typing_back(&cert, 1);
    // Line 1 typed whole ends by itself at its last digit.
    run.typed(paperkey.lines().next().unwrap_or_default());
    run.rest();
    assert!(line_shown(&run, 2), "line 1 is checked: {:?}", run.texts());
    run.input(Input::Back);
    run.rest();
    assert!(!line_shown(&run, 2), "another card: {:?}", run.texts());
    run.touch(&flow(FlowPress::ChoicesOpen));
    run.rest();
    run.touch(&flow(FlowPress::Open(Step::Make)));
    run.rest();
    assert!(line_shown(&run, 2), "line 1 stays: {:?}", run.texts());
}

/// Invariant: Restore from a paperkey under a vault's GPG keys opens Restore a GPG key as a sheet, and a public key's row on it opens the backup flow that restores its key, whose plan card starts with that key and line 1 of its paperkey.
/// Regression: A row of the sheet began nothing, or the flow began with no public key.
/// Owner: app
#[test]
fn a_row_of_the_restore_sheet_opens_the_flow_of_its_key() {
    let (cert, _) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let mut run = at_the_gpg_keys(cert);
    run.watch_text();
    restore_begun(&mut run);
    run.rest();
    assert_eq!(run.sheets(), 0);
    assert_eq!(run.page(), backup_flow_page(), "the flow is shown");
    let lines = run.page_lines();
    for text in [EN.gpg_restore_title, EN.gpg_restore_line_one] {
        assert!(lines.iter().any(|l| l.contains(text)), "{text}: {lines:?}");
    }
}

/// Invariant: A stick put in while a paperkey's line is being typed empties that line and keeps the lines checked: with the stick out again the restore still asks for line 2, and line 2 typed whole is taken.
/// Regression: The line being typed was kept through a stick's visit, a part of a private key held with a stick in.
/// Owner: app
#[test]
fn a_stick_put_in_empties_the_paperkeys_line_and_keeps_the_lines_checked() {
    let (cert, paperkey) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let kit = super::Kit::with_an_empty_stick();
    let mut run = typing_back_on(&kit.0, &cert, 1);
    let mut lines = paperkey.lines();
    run.typed(lines.next().expect("line 1"));
    run.input(Input::Key(Key::Enter));
    run.rest();
    assert!(line_shown(&run, 2), "line 1 is taken: {:?}", run.texts());
    run.typed("ab12");
    run.rest();
    let typed = |run: &Run| run.texts().iter().any(|t| t == "AB12");
    assert!(typed(&run), "{:?}", run.texts());
    super::backup_kef_paper::plug(&mut run, true);
    super::backup_kef_paper::plug(&mut run, false);
    assert!(!typed(&run), "the line is emptied: {:?}", run.texts());
    assert!(line_shown(&run, 2), "line 1 stays: {:?}", run.texts());
    run.typed(lines.next().expect("line 2"));
    run.input(Input::Key(Key::Enter));
    run.rest();
    assert!(line_shown(&run, 3), "line 2 is taken: {:?}", run.texts());
}

/// Invariant: A GPG public key in Files has Restore from its paperkey in its menu, which opens the flow that restores its key; a GPG file Faraday restores no key from has no such line.
/// Regression: The file's menu offered nothing, so a public key in Files was restored from only through a vault's GPG keys.
/// Owner: app
#[test]
fn a_public_key_in_files_is_restored_from_its_menu() {
    use faraday_files_area::{FilesPress, Offer};
    let (cert, _) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let cert = String::from_utf8(cert).expect("armour");
    let restores = super::files_press(|f| matches!(f, FilesPress::Offer(Offer::RestoreGpg(_))));
    for (text, offered) in [(cert.as_str(), true), (NOT_RESTORED, false)] {
        let mut run =
            super::restore_load_wallet::on_files_with((480, 3200, 286), "restored.asc", text);
        run.watch_text();
        run.touch_where(super::files_press(|f| matches!(f, FilesPress::Menu(_))));
        run.rest();
        assert_eq!(run.draws_where(&restores), offered);
        if offered {
            run.touch_where(&restores);
            run.rest();
            assert_eq!(run.page(), backup_flow_page(), "the flow is shown");
            let lines = run.page_lines();
            assert!(
                lines.iter().any(|l| l == EN.gpg_restore_line_one),
                "{lines:?}"
            );
        }
    }
}

/// Invariant: Once a restored key's sticks are written, the Done card's Unlock names the plan's first vault and, its passphrase typed, ends on that key's own page, where it signs.
/// Regression: Done only left the flow, and the person looked for the key through the vault list, the vault's contents and its GPG keys.
/// Owner: app
#[test]
fn done_leads_to_the_restored_keys_page() {
    let (cert, paperkey) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let mut run = typing_back(&cert, 1);
    // The lock seals the vault the key went into.
    run.fixtures.randomness([7; 32]);
    type_back(&mut run, &paperkey);
    forward(&mut run);
    assert!(drawn(&run, EN.backup_flow_card_lock), "{:?}", run.texts());
    forward(&mut run);
    super::backup_key_sticks::at_done(&run, &["one", "two"], |run| {
        let vault = EN.backup_flow_vault_n.replace("{}", "1");
        let label = EN.backup_flow_unlock_vault.replace("{}", &vault);
        let lines = run.page_lines();
        assert!(lines.contains(&label), "{lines:?}");
        run.bring_where(is_own(|b| matches!(b, B::UnlockDone(0))));
        run.rest();
        run.typed(faraday_testkit::VAULT_PASSPHRASE);
        run.touch_where(|p| {
            matches!(
                p,
                Press::Vaults(faraday_vaults::Press::Unlock(
                    faraday_vault_unlock::Press::Unlock
                ))
            )
        });
        run.rest();
        let lines = run.page_lines();
        assert!(
            lines.iter().any(|l| l.contains("Restored <")),
            "the key is named: {lines:?}"
        );
        run.scroll_where(|p| *p == gpg(faraday_gpg::Press::Sign));
        assert!(run.draws_where(|p| *p == gpg(faraday_gpg::Press::Sign)));
    });
}

/// Invariant: On the Pi's panel a restore's Make card opens with the on-screen keyboard down, Next line and Scan the paperkey in reach; a press on the line brings up its hex keys, which type into it, and it stays up for the lines after.
/// Regression: The keyboard stood over the card as it opened, with the scan that fills every line under it.
/// Owner: app
#[test]
fn a_restores_first_line_waits_for_a_press_to_raise_the_keyboard() {
    let osk = is_own(|b| {
        matches!(b, B::LineKey(t)
            if t.by == faraday_port::event::KeyBy::Screen && t.key == Key::Char('0'))
    });
    let (cert, paperkey) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let mut run = typing_back(&cert, 1);
    assert!(!run.draws_where(&osk), "down: {:?}", run.texts());
    for way in [B::NextLine, B::ScanPaperkey] {
        let drawn = run.draws_where(is_own(|b| *b == way));
        assert!(drawn, "{:?}", run.texts());
    }
    run.bring_where(is_own(|b| matches!(b, B::Line | B::LineAt(_))));
    run.rest();
    assert!(run.draws_where(&osk), "up: {:?}", run.texts());
    run.touch_where(&osk);
    run.rest();
    run.input(Input::Key(Key::Backspace));
    run.typed(paperkey.lines().next().expect("line 1"));
    run.input(Input::Key(Key::Enter));
    run.rest();
    assert!(run.draws_where(&osk), "up for line 2: {:?}", run.texts());
}

/// The rows line 1 stands on while it is typed, top first, `typed` being what it holds: each row's
/// text, its left edge, and its top and bottom. They stand under the line's label.
fn typed_rows(run: &Run, typed: &str) -> Vec<(String, i32, (i32, i32))> {
    let at = |text: &str| faraday_app_test::ink_text_rect(run.runtime.seen().ink, text);
    let label = EN.gpg_restore_line.replace("{}", "1");
    let (_, under, _, _) = at(&label).expect("the line's label is drawn");
    run.texts()
        .into_iter()
        .filter(|t| t.len() >= 6 && typed.contains(t.as_str()))
        .map(|t| {
            let (x, y, _, h) = at(&t).expect("the row is drawn");
            (t, x, (y, y + h))
        })
        .filter(|(_, _, (top, _))| *top > under)
        .collect()
}

/// Invariant: On the Pi's panel with its keyboard up, a paperkey's line being typed shows every character typed, wrapped at its spaces, all of it above the keyboard; one typed on the screen's keys, with no spaces, does too. A press on its second row puts the caret there, and Up moves it a row.
/// Regression: The line stayed on one row and its start ran out of view, so 22 bytes could not be compared with the paper before they were handed in.
/// Owner: app
#[test]
fn a_paperkeys_line_being_typed_wraps_above_the_keyboard() {
    let osk = is_own(|b| matches!(b, B::LineKey(t) if t.by == faraday_port::event::KeyBy::Screen));
    let (cert, paperkey) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    // One digit short, so that the line does not end by itself.
    let whole = paperkey.lines().next().expect("line 1").trim();
    let spaced = whole[..whole.len() - 1].to_owned();
    let digits = spaced
        .split_once(':')
        .expect("its number")
        .1
        .replace(' ', "");
    for typed in [digits, spaced.clone()] {
        let mut run = typing_back(&cert, 1);
        run.bring_where(is_own(|b| matches!(b, B::Line | B::LineAt(_))));
        run.typed(&typed);
        run.rest();
        let rows = typed_rows(&run, &typed);
        assert!(rows.len() >= 2, "it wraps: {:?}", run.texts());
        let shown: String = rows.iter().map(|r| r.0.as_str()).collect();
        assert_eq!(shown, typed, "every character is shown");
        let hits = run.runtime.hits().iter();
        let keyboard = hits.filter(|h| osk(&h.press)).map(|h| h.rect.y).min();
        let keyboard = keyboard.expect("the keyboard is up");
        for (row, _, (_, foot)) in &rows {
            assert!(*foot <= keyboard, "{row} ends at {foot}, under {keyboard}");
        }
        if typed != spaced {
            continue;
        }
        assert!(rows[0].0.ends_with(' '), "broken at a space: {rows:?}");
        // Before the second row's first digit, then a row up: the same place of the first row.
        let (second, (_, x, (top, foot))) = (rows[0].0.len(), rows[1].clone());
        run.fixtures
            .input(&[Scripted::Touch(faraday_port::values::Point {
                x: x - 6,
                y: (top + foot) / 2,
            })]);
        run.settle();
        run.input(Input::Key(Key::Char('A')));
        run.rest();
        let mut now = typed;
        now.insert(second, 'A');
        let shown = |run: &Run, now: &str| -> String {
            typed_rows(run, now).into_iter().map(|r| r.0).collect()
        };
        assert_eq!(shown(&run, &now), now);
        run.input(Input::Key(Key::Up));
        run.input(Input::Key(Key::Char('B')));
        run.rest();
        now.insert(1, 'B');
        assert_eq!(shown(&run, &now), now);
    }
}
