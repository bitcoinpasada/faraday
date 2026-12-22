//! A setup code or entries scanned on another page, put in the vault the read card's way named
//! (`docs/SCANNING.md` §5.3).

use faraday_app_test::{TestView, seen};
use faraday_kernel::feature::SetupInto;
use faraday_kernel::session::FileKind;
use faraday_kernel::{AtLock, Feature, FileId, Notice};
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::records::{field, kind};
use faraday_vault_contents::Press as C;
use faraday_vault_unlock::Press as U;

use super::{opened_of, start};
use crate::{Msg, Press, State, Vaults};

const SETUP: &str =
    "otpauth://totp/Example:ann%40example.com?secret=JBSWY3DPEHPK3PXP&issuer=Example";
const TWO: &str = "Title: Mail\nUsername: ann\n\nTitle: Bank\nUsername: ben\n";

fn drive(state: &mut State, msg: Msg, view: &TestView) {
    let mut queue = std::collections::VecDeque::from([msg]);
    while let Some(m) = queue.pop_front() {
        queue.extend(seen(Vaults::update(state, m, &view.ctx())).thens);
    }
}

/// `b.kdbx` held in Files, no vault open.
fn view() -> TestView {
    TestView::device()
        .with_selftest_passed()
        .with_inbox_file("b.kdbx", FileKind::Vault)
}

fn file(view: &TestView) -> FileId {
    view.ctx().view.session.inbox()[0].id
}

/// The code carried to the vault on `b.kdbx`: its Unlock is up.
fn carried(view: &TestView) -> State {
    let mut state = start(view);
    let into = SetupInto::Locked(file(view), Text::of("b.kdbx"));
    drive(
        &mut state,
        Msg::SetupCode(SecretText::of(SETUP), into),
        view,
    );
    assert!(state.unlock.picked().is_some(), "Unlock is up");
    assert!(state.setup.holds().typed, "the code waits");
    state
}

/// The titles of the entries in the vault open last.
fn titles(state: &State) -> Vec<String> {
    let id = state.open.each().last().expect("a vault is open").id;
    let entries = state.open.store.records(id);
    entries
        .of(kind::ENTRY)
        .filter_map(|(_, r)| r.public_text(field::TITLE).map(str::to_string))
        .collect()
}

/// Invariant: A setup code carried through Unlock fills a new entry's form once that vault is open, and Save adds it there and stays on the vault's contents.
/// Regression: The vault opened with nothing in it, so the person had to scan the code again; or Save went to the codes screen, where nobody had been.
/// Owner: app
#[test]
fn a_setup_code_waits_for_its_vault_and_fills_the_form() {
    let view = view();
    let mut state = carried(&view);
    let mut opened = opened_of("b.kdbx", 7, 1);
    opened.file = file(&view);
    drive(&mut state, Msg::Opened(Box::new(opened)), &view);
    assert!(state.contents.form_is_up());
    assert!(!state.setup.holds().typed, "the code went into the form");
    drive(&mut state, Press::Contents(C::FormSave).into(), &view);
    assert_eq!(titles(&state), ["Example"]);
    assert!(state.contents.is_up() && !state.totp.is_up());
}

/// Invariant: The code carried goes with the Unlock it waits on: after Back, after the vault pages are left, and after a lock, a vault opened later gets no form; nor does another file's vault.
/// Regression: The code stayed held after the person gave the unlock up, and a form filled with it opened in the next vault; or it was no held secret (main 9e2d99e5b).
/// Owner: app
#[test]
fn a_setup_code_goes_with_the_unlock_it_waits_on() {
    let view = view();
    let ends: [fn(&mut State, &TestView); 4] = [
        |s, v| drive(s, Press::Unlock(U::Back).into(), v),
        |s, v| {
            let _ = seen(Vaults::notice(s, &Notice::Left, &v.ctx()));
        },
        |s, _| s.at_lock(),
        // Another file's vault opens.
        |_, _| {},
    ];
    for end in ends {
        let mut state = carried(&view);
        end(&mut state, &view);
        let opened = Box::new(opened_of("a.kdbx", 7, 77));
        drive(&mut state, Msg::Opened(opened), &view);
        assert!(!state.contents.form_is_up());
        assert!(!state.setup.holds().typed, "the code is gone");
    }
}

/// Invariant: Entries scanned elsewhere are all added to the open vault the way named, and a setup code for it opens the form over its contents.
/// Regression: Entries read by a scan opened nothing and were lost, though the card offered to add them.
/// Owner: app
#[test]
fn entries_go_into_the_open_vault_named() {
    let view = view();
    let mut state = start(&view);
    let opened = Box::new(opened_of("a.kdbx", 7, 77));
    drive(&mut state, Msg::Opened(opened), &view);
    let id = state.open.each()[0].id;
    let into = |text| Msg::SetupCode(SecretText::of(text), SetupInto::Open(id));
    drive(&mut state, into(TWO), &view);
    assert_eq!(titles(&state), ["Mail", "Bank"]);
    assert!(!state.contents.form_is_up());
    drive(&mut state, into(SETUP), &view);
    assert!(state.contents.form_is_up());
}
