//! What waits for the person on Home and in the session pane, run whole by drawn presses: a
//! locked vault file's Unlock, an import put off, a flow in progress with Resume and Tools' and
//! Check's Files group, each on the small panel or the phone's box and the wide layout's pane.

#![cfg(test)]

use faraday_present::{Pressed as _, SessionPress};

use super::boot_landing::kit;
use super::decode_ways::{FINISHED, with_inbox_bytes};
use super::nav_flows::begin_a_wallet;
use super::restore_load_wallet::on_files_with;
use super::{AppPress, Page, Press, Run, go_to, in_make_a_wallet, session_press};

/// The small panel, whose Home leads with the job, the phone's bar, and a wide window, whose
/// session pane lists it.
const SMALL: (u16, u16, u16) = (480, 640, 286);
const BAR: (u16, u16, u16) = (400, 800, 160);
const WIDE: (u16, u16, u16) = (1366, 768, 96);

fn is_press(p: &Press, is: impl Fn(&SessionPress) -> bool) -> bool {
    session_press(p).is_some_and(is)
}

fn unlock(p: &Press) -> bool {
    is_press(p, |s| matches!(s, SessionPress::UnlockFile(_)))
}

pub(super) fn resume(p: &Press) -> bool {
    is_press(p, |s| matches!(s, SessionPress::Resume(_)))
}

fn import(p: &Press) -> bool {
    is_press(p, |s| matches!(s, SessionPress::Import))
}

fn file_do(p: &Press) -> bool {
    is_press(p, |s| matches!(s, SessionPress::FileDo(_)))
}

fn anchor(a: faraday_port::values::Anchor) -> (&'static str, u32) {
    (a.scope, a.n)
}

fn open_home() -> Press {
    Press::App(AppPress::Open(Page::Device(faraday_device::Page::Home)))
}

/// From a vault page back to Home: the vault, the list, then Home.
fn back_home(run: &mut Run) {
    for _ in 0..3 {
        if run.page() == anchor(faraday_home::ANCHORS[0]) {
            return;
        }
        run.input(faraday_port::event::Input::Back);
        run.rest();
    }
}

/// Invariant: A locked vault file in the Inbox waits on Home with Unlock, the small panel's lead and the wide pane's row alike, and a touch on it opens the vault owner's Unlock on that file; once the vault is open nothing waits to be unlocked.
/// Regression: Home listed no locked vault file, so the person found Unlock only by way of Files (owner, 2026-12-15).
/// Owner: app
#[test]
fn a_locked_vault_file_waits_on_home_with_unlock_until_it_is_open() {
    let vault = faraday_testkit::test_vault().unwrap_or_default();
    for size in [SMALL, WIDE] {
        let mut run = with_inbox_bytes(size, &[("test.kdbx", vault.clone())]);
        run.rest();
        assert!(run.draws_where(unlock), "{size:?}: Home offers Unlock");
        run.touch_where(unlock);
        run.rest();
        assert_eq!(run.page(), anchor(faraday_vaults::ANCHORS[1]), "{size:?}");
        run.typed("test vault");
        run.touch_where(|p| {
            matches!(
                p,
                Press::Vaults(faraday_vaults::Press::Unlock(
                    faraday_vault_unlock::Press::Unlock
                ))
            )
        });
        run.rest();
        assert_eq!(run.page(), anchor(faraday_vaults::ANCHORS[2]), "{size:?}");
        run.touch_where(super::contents(|c| {
            matches!(c, super::Contents::LoadNotNow)
        }));
        run.rest();
        back_home(&mut run);
        assert!(!run.draws_where(unlock), "{size:?}: the vault is open");
    }
}

/// Invariant: A boot stick's file put off with Later waits on Home as the import's job, and a touch on it brings the import's list back; while the list stands there is no such job.
/// Regression: Later left the file with no way back but Files, and Home said nothing waited (owner, 2026-12-15).
/// Owner: app
#[test]
fn an_import_put_off_waits_on_home_and_its_press_brings_the_list_back() {
    for size in [SMALL, WIDE] {
        let tag = format!("jobs{}", size.0);
        let kit = kit(&tag, &[("notes.txt", b"words")]);
        let mut run = Run::start_kit(&kit.0, size.0, size.1, size.2);
        run.watch_text();
        run.rest();
        assert!(!run.draws_where(import), "{size:?}: the list is up");
        run.touch_where(|p| p.kind() == "faraday-boot-import.Later");
        run.rest();
        assert!(run.draws_where(import), "{size:?}: Home lists the import");
        run.touch_where(import);
        run.rest();
        assert!(
            run.runtime
                .hits()
                .iter()
                .any(|h| h.press.kind() == "faraday-boot-import.Tick"),
            "{size:?}: the list is back: {:?}",
            run.texts()
        );
    }
}

/// Invariant: A flow begun and left waits on Home with Resume, on the phone's box and in the wide pane's band, and a touch on it returns to the flow; on Tools the flows in progress are a group of their own, which Home's band has none of.
/// Regression: Home and the session pane named no flow in progress, so a flow left for another page was found only by its tab (owner, 2026-12-15).
/// Owner: app
#[test]
fn a_flow_in_progress_waits_with_resume_on_home_and_tools_groups_it() {
    let group = faraday_strings::EN.session_group_progress;
    for size in [BAR, WIDE] {
        let mut run = Run::start_at(size.0, size.1, size.2);
        run.watch_text();
        run.rest();
        assert!(!run.draws_where(resume), "{size:?}: nothing begun");
        begin_a_wallet(&mut run);
        run.touch(&open_home());
        run.rest();
        assert!(!in_make_a_wallet(&mut run), "{size:?}: Home is shown");
        assert!(run.draws_where(resume), "{size:?}: Home offers Resume");
        if size == WIDE {
            assert!(
                !run.texts().iter().any(|t| t == group),
                "the wide Home's band holds the flow, no group: {:?}",
                run.texts()
            );
            go_to(
                &mut run,
                faraday_device::Page::TOOLS,
                faraday_home::Place::Tools,
            );
            run.rest();
            assert!(run.draws_where(resume), "Tools offers Resume");
            assert!(
                run.texts().iter().any(|t| t == group),
                "Tools' flows are a group of their own: {:?}",
                run.texts()
            );
            run.touch(&open_home());
            run.rest();
        }
        run.touch_where(resume);
        run.rest();
        assert!(in_make_a_wallet(&mut run), "{size:?}: Resume returns");
    }
}

/// Invariant: A finished transaction in the Inbox is a row of the Files group on Tools and on Check, its button doing what Files' menu does first (it opens Decode), and a vault file has no row in that group.
/// Regression: Tools and Check named none of the files Faraday holds, so a file was found only by way of Files (owner, 2026-12-15).
/// Owner: app
#[test]
fn tools_and_check_list_the_files_a_tool_takes_each_with_its_next_step() {
    for (page, place) in [
        (faraday_device::Page::TOOLS, faraday_home::Place::Tools),
        (faraday_device::Page::CHECK, faraday_home::Place::Check),
    ] {
        let mut run = on_files_with(WIDE, "paid.tx", FINISHED);
        go_to(&mut run, page, place);
        run.rest();
        assert!(
            run.draws_where(file_do),
            "the file's button on Tools and Check"
        );
        run.touch_where(file_do);
        run.rest();
        let decode = faraday_device::anchor(faraday_device::Page::Signing(
            faraday_signing_area::Page::Decode,
        ));
        assert_eq!(run.page(), anchor(decode), "the button opens Decode");
    }
    let vault = faraday_testkit::test_vault().unwrap_or_default();
    let mut run = with_inbox_bytes(WIDE, &[("test.kdbx", vault)]);
    go_to(
        &mut run,
        faraday_device::Page::TOOLS,
        faraday_home::Place::Tools,
    );
    run.rest();
    // Its one row is the locked vault file's own, whose press beyond Unlock opens its details.
    let rows = run
        .runtime
        .hits()
        .iter()
        .filter(|h| is_press(&h.press, |s| matches!(s, SessionPress::File(_))))
        .count();
    assert_eq!(rows, 1, "a vault file is no row of the Files group");
}

/// Invariant: A flow resumed from another page by its Resume row returns, backed out of, to the page it was begun from, not to the page it was resumed from.
/// Regression: A resumed flow's Back, Cancel and Done led to where it was resumed, not where it was begun (main c4c1eb2dc).
/// Owner: app
#[test]
fn a_resumed_flow_backs_out_to_where_it_was_begun() {
    let mut run = Run::start_at(WIDE.0, WIDE.1, WIDE.2);
    run.watch_text();
    run.rest();
    begin_a_wallet(&mut run);
    go_to(
        &mut run,
        faraday_device::Page::TOOLS,
        faraday_home::Place::Tools,
    );
    run.rest();
    run.touch_where(resume);
    run.rest();
    assert!(in_make_a_wallet(&mut run), "Resume returns to the flow");
    for _ in 0..8 {
        if !in_make_a_wallet(&mut run) {
            break;
        }
        run.input(faraday_port::event::Input::Back);
        run.rest();
    }
    assert!(!in_make_a_wallet(&mut run), "the flow was left");
    assert_eq!(
        run.page(),
        anchor(faraday_device::anchor(faraday_device::Page::Home)),
        "back at Home, where Make a new wallet was begun"
    );
}
