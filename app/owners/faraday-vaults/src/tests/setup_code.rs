//! A setup code or entries scanned on another page, put in the vault the read card's way named
//! (`docs/SCANNING.md` §5.3).

use faraday_app_test::{TestView, seen};
use faraday_kernel::feature::{SetupAnswer, SetupInto};
use faraday_kernel::session::FileKind;
use faraday_kernel::{AtLock, Feature, FileId, Notice, Ticket, Waiting};
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::records::{field, kind};
use faraday_vault_contents::Press as C;
use faraday_vault_unlock::Press as U;

use super::{opened_of, start};
use crate::{Msg, Out, Press, State, Vaults};

const SETUP: &str =
    "otpauth://totp/Example:ann%40example.com?secret=JBSWY3DPEHPK3PXP&issuer=Example";
const TWO: &str = "Title: Mail\nUsername: ann\n\nTitle: Bank\nUsername: ben\n";

fn drive(state: &mut State, msg: Msg, view: &TestView) -> Vec<Out> {
    let mut queue = std::collections::VecDeque::from([msg]);
    let mut outs = Vec::new();
    while let Some(m) = queue.pop_front() {
        let fx = seen(Vaults::update(state, m, &view.ctx()));
        queue.extend(fx.thens);
        outs.extend(fx.outs);
    }
    outs
}

/// A read card's way over with `text`: whether the owner took it, as it answers once, by the
/// ticket asked with.
fn offered(state: &mut State, text: &str, into: SetupInto, view: &TestView) -> bool {
    let ticket: Ticket = Waiting::default().begin();
    let msg = Msg::SetupCode(ticket, SecretText::of(text), into);
    let answers: Vec<bool> = drive(state, msg, view)
        .iter()
        .filter_map(|o| match o {
            Out::SetupAnswered(t, a) if *t == ticket => Some(*a == SetupAnswer::Taken),
            _ => None,
        })
        .collect();
    assert_eq!(answers.len(), 1, "one answer");
    answers[0]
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
    assert!(offered(&mut state, SETUP, into, view));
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

/// Invariant: The code carried goes with the Unlock it waits on: at Back, as the vault pages are left and at a lock it is held no more; nor does another file's vault, opened, get a form or leave it held.
/// Regression: The code stayed held after the person gave the unlock up, and a form filled with it opened in the next vault; or it was no held secret (main 9e2d99e5b).
/// Owner: app
#[test]
fn a_setup_code_goes_with_the_unlock_it_waits_on() {
    let view = view();
    let ends: [fn(&mut State, &TestView); 3] = [
        |s, v| {
            // The Back alone: the messages it queues are not needed to drop the code.
            let _ = seen(Vaults::update(s, Press::Unlock(U::Back).into(), &v.ctx()));
        },
        |s, v| {
            let _ = seen(Vaults::notice(s, &Notice::Left, &v.ctx()));
        },
        |s, _| s.at_lock(),
    ];
    for (n, end) in ends.into_iter().enumerate() {
        let mut state = carried(&view);
        end(&mut state, &view);
        assert!(!state.setup.holds().typed, "end {n} keeps the code");
    }
    let mut state = carried(&view);
    let opened = Box::new(opened_of("a.kdbx", 7, 77));
    drive(&mut state, Msg::Opened(opened), &view);
    assert!(!state.contents.form_is_up());
    assert!(!state.setup.holds().typed, "the code is gone");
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
    assert!(offered(&mut state, TWO, SetupInto::Open(id), &view));
    assert_eq!(titles(&state), ["Mail", "Bank"]);
    assert!(!state.contents.form_is_up());
    assert!(offered(&mut state, SETUP, SetupInto::Open(id), &view));
    assert!(state.contents.form_is_up());
}

/// `a.kdbx` open, and `b.kdbx` locked in Files.
fn one_open(view: &TestView) -> (State, faraday_keys::vault::VaultId) {
    let mut state = start(view);
    let opened = Box::new(opened_of("a.kdbx", 7, 77));
    drive(&mut state, Msg::Opened(opened), view);
    let id = state.open.each()[0].id;
    (state, id)
}

/// Unlock on `b.kdbx`, with `typed` typed in it.
fn unlock_up(state: &mut State, typed: &str, view: &TestView) {
    let open = Msg::OpenFile(file(view), Text::of("b.kdbx"));
    drive(state, open, view);
    for c in typed.chars() {
        let key = faraday_port::event::Key::Char(c);
        drive(
            state,
            Msg::Unlock(faraday_vault_unlock::Msg::Key(key)),
            view,
        );
    }
}

/// Invariant: A code for the open vault never lands under another page: where a page over the vault's contents holds what a person typed or began (another vault's Unlock, Make a new vault, an entry's form, Make a key) the code is refused, that page is as it was and nothing is put in the vault; an Unlock with nothing typed gives way to it.
/// Regression: Vaults showed Unlock for the other vault, the filled form unseen under it, and unlocking that vault dropped the code; or a half-typed entry was wiped by the code's own form.
/// Owner: app
#[test]
fn a_code_is_refused_where_a_page_in_use_stands_over_the_vault() {
    let view = view();
    let over: [fn(&mut State, &TestView); 4] = [
        |s, v| unlock_up(s, "abc", v),
        |s, v| {
            let create = faraday_vault_list::Press::Create;
            drive(s, Msg::List(create.into()), v);
        },
        |s, v| {
            let into = SetupInto::Open(s.open.each()[0].id);
            assert!(offered(s, SETUP, into, v), "the first code's form");
        },
        |s, v| {
            let make = faraday_gpg::Msg::Make(vec![(s.open.each()[0].id, Text::of("a"))]);
            drive(s, Msg::Gpg(make), v);
            assert!(s.gpg.in_use(), "Make a key's form is up");
        },
    ];
    for (n, up) in over.into_iter().enumerate() {
        let (mut state, id) = one_open(&view);
        up(&mut state, &view);
        let form = state.contents.form_is_up();
        for text in [SETUP, TWO] {
            assert!(
                !offered(&mut state, text, SetupInto::Open(id), &view),
                "{n}"
            );
        }
        assert_eq!(state.contents.form_is_up(), form, "{n}");
        assert!(titles(&state).is_empty(), "{n}: nothing is put in");
        if n == 0 {
            assert!(state.unlock.in_use(), "the passphrase typed is kept");
        }
        assert_eq!(state.list.inner().creating(), n == 1);
    }
    let (mut state, id) = one_open(&view);
    unlock_up(&mut state, "", &view);
    assert!(offered(&mut state, SETUP, SetupInto::Open(id), &view));
    assert!(state.unlock.picked().is_none() && state.contents.form_is_up());
}

/// Invariant: A code for a locked vault waits on that vault's own Unlock and no other: one already up on it keeps the passphrase typed, and one in use on another file refuses the code.
/// Regression: The code was left waiting under another vault's Unlock, and went with it.
/// Owner: app
#[test]
fn a_code_waits_on_its_own_vaults_unlock_alone() {
    let view = view().with_inbox_file("c.kdbx", FileKind::Vault);
    let mut state = start(&view);
    unlock_up(&mut state, "abc", &view);
    let other = view.ctx().view.session.inbox()[1].id;
    let into = SetupInto::Locked(other, Text::of("c.kdbx"));
    assert!(!offered(&mut state, SETUP, into, &view));
    assert!(!state.setup.holds().typed);
    let into = SetupInto::Locked(file(&view), Text::of("b.kdbx"));
    assert!(offered(&mut state, SETUP, into, &view));
    assert!(state.setup.holds().typed && state.unlock.in_use());
}

/// Invariant: Entries go into a vault all or none: with room for one of two, none is added and the code is refused, at the read card and at the codes screen's own scan alike.
/// Regression: The entries that fitted were added and the rest refused, so scanning again once there was room added those twice.
/// Owner: app
#[test]
fn entries_that_do_not_all_fit_are_not_added_in_part() {
    let view = view();
    let (mut state, id) = one_open(&view);
    let one = "Title: Mail\nUsername: ann\n";
    // The least limit one entry fits under, which two do not.
    let (mut below, mut limit) = (0, 1 << 20);
    while limit - below > 1 {
        let n = (below + limit) / 2;
        state.open.store.lower_limit(n);
        let all = faraday_vault::entries::parse(one);
        let all: Vec<_> = all.iter().collect();
        let c = faraday_app_test::test_compute();
        if state.open.store.fits(c, id, &[], &all) {
            limit = n;
        } else {
            below = n;
        }
    }
    state.open.store.lower_limit(limit);
    assert!(!offered(&mut state, TWO, SetupInto::Open(id), &view));
    assert!(titles(&state).is_empty());
    let text = SecretText::of(TWO);
    let _ = seen(crate::setup::add_entries(
        &mut state,
        id,
        &text,
        &view.ctx(),
    ));
    assert!(titles(&state).is_empty());
    assert!(offered(&mut state, one, SetupInto::Open(id), &view));
    assert_eq!(titles(&state), ["Mail"]);
}

/// Invariant: A vault open to read only, and one a lock is sealing, takes neither a setup code nor entries: the card is answered no and nothing is put in.
/// Regression: The code was taken and only then refused, and it was gone.
/// Owner: app
#[test]
fn a_vault_that_cannot_be_written_takes_no_code() {
    let view = view();
    // A vault a later Faraday made opens to read only.
    let mut state = start(&view);
    let file = faraday_testkit::newer_format_vault("abc").expect("the file seals");
    let mut opened = opened_of("a.kdbx", 7, 77);
    opened.stretched = faraday_keys::job::StretchJob::open(file, SecretText::of("abc"))
        .run(faraday_app_test::test_compute());
    drive(&mut state, Msg::Opened(Box::new(opened)), &view);
    let read_only = state.open.each()[0].id;
    assert!(state.open.store.read_only(read_only).is_some());
    let before = state.open.store.records(read_only).len();
    for text in [SETUP, TWO] {
        let into = SetupInto::Open(read_only);
        assert!(!offered(&mut state, text, into, &view));
    }
    assert!(!state.contents.form_is_up());
    assert_eq!(state.open.store.records(read_only).len(), before);

    let view = view
        .with_seeded()
        .with_answers(faraday_kernel::session::ANSWER_POOL);
    let (mut state, id) = one_open(&view);
    state.open.edited(id);
    let close = faraday_kernel::vaults::Change::Close(faraday_kernel::vaults::Close {
        seal: true,
        idle: false,
    });
    let given = faraday_kernel::ChangeId {
        generation: 0,
        n: 1,
    };
    let close = Msg::Given(given, faraday_kernel::AnyChange::Vaults(close));
    let _ = seen(Vaults::update(&mut state, close, &view.ctx()));
    assert!(state.seal.sealing());
    for text in [SETUP, TWO] {
        assert!(!offered(&mut state, text, SetupInto::Open(id), &view));
    }
    assert!(titles(&state).is_empty() && !state.contents.form_is_up());
}
