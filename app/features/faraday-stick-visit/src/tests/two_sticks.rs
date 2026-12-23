//! Two sticks that hold files of the same names: what is asked of one never touches the other.

use faraday_app_test::{Seen, TestView, asked, changed};
use faraday_kernel::session::{self, FileKind};
use faraday_kernel::{AnyChange, AskFor, Done, FileId};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_port::storage::{Codes, OnTaken, StickId, StorageAnswer, StorageAsk, Written};
use faraday_port::{Answer, Ask as PortAsk};
use faraday_text::Text;

use super::{
    answered, codes_answered, copied, facts, id, press_on, put_answered, read_answered, run,
    seedqr, sha, show, stick, tick, tick_out, write_answered,
};
use crate::screen_tests::drawn;
use crate::state::Sheet;
use crate::wait::WriteWait;
use crate::{Msg, Out, Press, State};

/// The stick a write is asked of.
fn stick_of(ask: AskFor<Msg>) -> StickId {
    match asked(ask).0 {
        PortAsk::Storage(StorageAsk::Write { stick, .. }) => stick,
        _ => panic!("a write to a stick"),
    }
}

/// The files whose review was asked for, each with the stick it is said to come from.
fn signs(s: &Seen<Msg, Out>) -> Vec<(FileId, Text)> {
    let sign = |o: &Out| match o {
        Out::Sign(file, from) => Some((*file, from.clone())),
        _ => None,
    };
    s.outs.iter().filter_map(sign).collect()
}

/// Invariant: Import and sign opens the review of the PSBT it was pressed for alone: another stick's PSBT of that name, still being read when it was pressed, comes in and opens none.
/// Regression: The PSBT to sign was kept by its name, so the other stick's, answered first, opened as the one pressed, said to come from the stick it did not come from.
/// Owner: app
#[test]
fn import_and_sign_opens_the_psbt_of_its_own_stick() {
    let files = [("tx.psbt", 4)];
    let sticks = || vec![stick("a", false, &files), stick("b", false, &files)];
    let view = TestView::device().with_sticks(sticks());
    let held = TestView::device()
        .with_sticks(sticks())
        .with_inbox_file("tx.psbt", FileKind::Psbt)
        .with_inbox_file("tx-2.psbt", FileKind::Psbt);
    let of_a = held.ctx().view.session.inbox()[0].id;
    let of_b = held.ctx().view.session.inbox()[1].id;
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    let mut on_a = press_on(&mut state, &view, Press::Copy);
    show(&mut state, &view, 1);
    let mut on_b = press_on(&mut state, &view, Press::CopyLoad);
    let mut come = |ask, bytes: &[u8], file| {
        let mut read = run(&mut state, &view, read_answered(ask, bytes));
        let put = put_answered(read.changes.remove(0), file);
        signs(&run(&mut state, &held, put))
    };
    assert_eq!(come(on_a.asks.remove(0), b"of a", of_a), []);
    let opened = come(on_b.asks.remove(0), b"of b", of_b);
    assert_eq!(opened, [(of_b, Text::of("id:b"))]);
}

/// Invariant: A file the person unticks while it is read does not come in, a picture of a seed, any other picture or a file, by its row or by Unselect all, though its stick was left and shown again meanwhile, when its row is drawn as the person left it; ticked again before the answer it comes in, and so does one whose tick only went as another stick was shown.
/// Regression: The tick was fixed at the press of Import, so a picture of a seed came in with its row unticked, to load at the pull.
/// Owner: app
#[test]
fn a_file_unticked_while_it_is_read_stays_out() {
    let files = [("photo.png", 9), ("seed.png", 9), ("words.txt", 9)];
    let view =
        TestView::device().with_sticks(vec![stick("a", false, &files), stick("b", false, &files)]);
    let untick_all = |state: &mut State| {
        let _ = press_on(state, &view, Press::InAll);
    };
    let there_and_back = |state: &mut State| {
        show(state, &view, 1);
        show(state, &view, 0);
    };
    for row in 0..files.len() {
        let press = |state: &mut State| tick(state, &view, row);
        let comes_in = |then: &dyn Fn(&mut State)| {
            let mut state = State::new(None);
            let _ = facts(&mut state, &view);
            untick_all(&mut state);
            press(&mut state);
            let ask = press_on(&mut state, &view, Press::Copy).asks.remove(0);
            then(&mut state);
            let ticked = !state.inn.is_empty();
            let answer = match row {
                0 => codes_answered(ask, &[]),
                1 => codes_answered(ask, &[&seedqr()]),
                _ => read_answered(ask, b"a note"),
            };
            let read = run(&mut state, &view, answer);
            let came = copied(&mut state, &view, read) == Some(true);
            (ticked, came)
        };
        assert_eq!(comes_in(&|_| {}), (true, true));
        assert_eq!(comes_in(&press), (false, false));
        assert_eq!(comes_in(&untick_all), (false, false));
        let twice = |s: &mut State| {
            press(s);
            press(s);
        };
        assert_eq!(comes_in(&twice), (true, true));
        // Shown again with nothing else ticked than what is being read.
        let back_alone = |s: &mut State| {
            there_and_back(s);
            for other in (0..files.len()).filter(|r| *r != row) {
                if s.inn.iter().any(|n| n.as_str() == files[other].0) {
                    tick(s, &view, other);
                }
            }
        };
        assert_eq!(comes_in(&back_alone), (true, true));
        assert_eq!(
            comes_in(&|s| {
                back_alone(s);
                press(s);
            }),
            (false, false)
        );
        assert_eq!(
            comes_in(&|s| {
                press(s);
                back_alone(s);
            }),
            (false, false)
        );
    }
}

/// Invariant: Replace writes to the stick its sheet was raised for, though another came in meanwhile that a kept write names and that holds a file of the same name.
/// Regression: The kept write showed its own stick before it was known to have a file left, and Replace wrote over the file of the stick shown, which nobody was asked about.
/// Owner: app
#[test]
fn replace_writes_to_the_stick_its_sheet_was_raised_for() {
    let files = [("labels.txt", 6)];
    let wait = WriteWait {
        stick: Some(Text::of("id:a")),
        label: Text::new(),
        spend: true,
        names: vec![Text::of("signed.psbt")],
        hashes: vec![sha(b"signed").0],
    };
    let b = || TestView::device().with_sticks(vec![stick("b", false, &files)]);
    let both = b()
        .with_outbox_named("signed.psbt")
        .with_outbox_named("labels.txt");
    let mut state = State::new(Some(wait));
    let _ = facts(&mut state, &both);
    tick_out(&mut state, &both, 1);
    let mut write = press_on(&mut state, &both, Press::Write);
    let take = answered(write.changes.remove(0), b"signed");
    let mut sent = run(&mut state, &both, take);
    let _ = run(&mut state, &both, write_answered(sent.asks.remove(0)));

    let left = b().with_outbox_named("labels.txt");
    tick_out(&mut state, &left, 0);
    let _ = press_on(&mut state, &left, Press::Write);
    assert_eq!(state.sheet, Some(Sheet::Taken));
    let came = TestView::device()
        .with_sticks(vec![stick("b", false, &files), stick("a", false, &files)])
        .with_outbox_named("labels.txt");
    let _ = facts(&mut state, &came);
    // A press drawn for a sheet of the other's answers nothing here.
    let other = Msg::Press(Press::Replace(id("a")));
    assert!(run(&mut state, &came, other).changes.is_empty());
    let mut replace = run(&mut state, &came, Msg::Press(Press::Replace(id("b"))));
    let take = answered(replace.changes.remove(0), b"labels");
    let mut then = run(&mut state, &came, take);
    assert_eq!(stick_of(then.asks.remove(0)), id("b"));
}

/// Invariant: A stick a kept write brings up is shown with the ticks of its own files: Import copies those, not what was ticked on the stick shown before.
/// Regression: The ticks of the stick shown before stayed, so Import counted its files and copied none of the one shown.
/// Owner: app
#[test]
fn a_kept_write_shows_its_stick_with_its_own_ticks() {
    let wait = WriteWait {
        stick: Some(Text::of("id:a")),
        label: Text::new(),
        spend: true,
        names: vec![Text::of("signed.psbt")],
        hashes: vec![sha(b"signed").0],
    };
    let b = stick("b", false, &[("of-b.txt", 3)]);
    let a = stick("a", false, &[("of-a.txt", 3)]);
    let alone = TestView::device()
        .with_sticks(vec![b.clone()])
        .with_outbox_named("signed.psbt");
    let both = TestView::device()
        .with_sticks(vec![b, a])
        .with_outbox_named("signed.psbt");
    let mut state = State::new(Some(wait));
    let _ = facts(&mut state, &alone);
    let _ = facts(&mut state, &both);
    let mut import = press_on(&mut state, &both, Press::Copy);
    assert_eq!(import.asks.len(), 1);
    let PortAsk::Storage(StorageAsk::Read { stick, name }) = asked(import.asks.remove(0)).0 else {
        panic!("a read");
    };
    assert_eq!((stick, name.as_str()), (id("a"), "of-a.txt"));
}

/// The Outbox's rows of [`sticks_in`]'s view.
const NOTE: usize = 0;
/// The vault's row.
const VAULT: usize = 1;

/// A view with these sticks in, each with a file of every name below, and two of those names, a
/// note and a vault, waiting in the Outbox.
fn sticks_in(ids: &[&str]) -> TestView {
    let files = [
        ("note.txt", 9),
        ("v.kdbx", 9),
        ("tx.psbt", 9),
        ("code.png", 9),
    ];
    TestView::device()
        .with_sticks(ids.iter().map(|id| stick(id, false, &files)).collect())
        .with_outbox_named("note.txt")
        .with_outbox_vault("v.kdbx")
        .with_inbox_file("held.txt", FileKind::Text)
}

/// What was asked of the sticks and what came in from them, everything asked answered as the disk
/// process and the session answer: a file's bytes name its stick, and a vault's name is taken.
#[derive(Default)]
struct Did {
    /// The sticks read from.
    read: Vec<StickId>,
    /// The sticks written to, or whose files or own name were changed or offered to be deleted.
    changed: Vec<StickId>,
    /// The sticks whose files the Inbox was asked to hold.
    came: Vec<StickId>,
}

impl Did {
    /// Answers what this asked, and what that asked, until nothing is.
    fn settle(&mut self, state: &mut State, view: &TestView, first: Seen<Msg, Out>) {
        let mut queue = vec![first];
        while let Some(s) = queue.pop() {
            for out in s.outs {
                if let Out::DeleteFiles(stick, _) = out {
                    self.changed.push(stick);
                }
            }
            for ask in s.asks {
                let answer = self.answer(ask);
                queue.push(run(state, view, answer));
            }
            for change in s.changes {
                let (what, reply) = changed(change);
                let done = match what {
                    AnyChange::Session(session::Change::PutInbox(put)) => {
                        let of = String::from_utf8(put.bytes.expose().clone()).expect("text");
                        self.came.push(id(&of));
                        session::Done::PutInbox(Ok(session::Arrived {
                            file: FileId::minted(500),
                            name: put.name,
                            how: session::Arrival::Listed,
                        }))
                    }
                    AnyChange::Session(session::Change::TakeFile(_)) => {
                        session::Done::TakeFile(Ok(Bytes::new(b"ours".to_vec())))
                    }
                    _ => continue,
                };
                queue.push(run(state, view, reply(Done::Session(done)).0));
            }
        }
    }

    /// The disk process's answer to one ask.
    fn answer(&mut self, ask: AskFor<Msg>) -> Msg {
        let (what, reply) = asked(ask);
        let PortAsk::Storage(what) = what else {
            panic!("the visit asks the disk process alone");
        };
        let of = |stick: &StickId| Bytes::new(stick.0.as_str().as_bytes().to_vec());
        let answer = match what {
            StorageAsk::Read { stick, .. } => {
                let bytes = of(&stick);
                self.read.push(stick);
                StorageAnswer::Read(Ok(bytes))
            }
            StorageAsk::ReadCodes { stick, .. } => {
                let picture = of(&stick);
                self.read.push(stick);
                let codes = Vec::new();
                StorageAnswer::Codes(Ok(Codes { picture, codes }))
            }
            StorageAsk::Hash { stick, .. } => {
                self.read.push(stick);
                StorageAnswer::Hashed(Ok(sha(b"theirs")))
            }
            StorageAsk::Write {
                stick,
                name,
                on_taken,
                ..
            } => {
                self.changed.push(stick);
                let beside = crate::free_name(std::slice::from_ref(&name), &name);
                StorageAnswer::Written(Ok(match on_taken {
                    OnTaken::Ask => Written::NameTaken {
                        on_stick: name,
                        sha: Some(sha(b"theirs")),
                    },
                    OnTaken::Beside => Written::Wrote { wrote_as: beside },
                    OnTaken::Over(_) => Written::Wrote { wrote_as: name },
                }))
            }
            StorageAsk::Rename { stick, .. } => {
                self.changed.push(stick);
                StorageAnswer::Renamed(Ok(()))
            }
            StorageAsk::Name { stick, .. } => {
                self.changed.push(stick);
                StorageAnswer::Named(Ok(()))
            }
            StorageAsk::Wipe { .. }
            | StorageAsk::Space { .. }
            | StorageAsk::ZeroFree { .. }
            | StorageAsk::MakeEmpty { .. } => panic!("not the visit's to ask"),
        };
        reply(Answer::Storage(answer)).0
    }
}

/// The stick a press is for: the one it names, `sheets` where it answers a sheet raised for one,
/// none where it acts on none.
fn whose(press: &Press, sheets: &StickId) -> Option<StickId> {
    match press {
        Press::In(stick, _)
        | Press::Copy(stick)
        | Press::CopyLoad(stick)
        | Press::Write(stick)
        | Press::Replace(stick)
        | Press::KeepBoth(stick)
        | Press::Overwrite(stick, _)
        | Press::Beside(stick, _)
        | Press::Stick(stick)
        | Press::InAll(stick)
        | Press::DeleteFiles(stick)
        | Press::DeleteUnprotected(stick)
        | Press::Menu(stick, ..)
        | Press::StickName(stick) => Some(stick.clone()),
        Press::DeleteOne
        | Press::Rename
        | Press::RenameField
        | Press::RenameName(_)
        | Press::RenameKey(_)
        | Press::RenameGo
        | Press::StickNameField
        | Press::StickNameKey(_)
        | Press::StickNameGo
        | Press::Details => Some(sheets.clone()),
        Press::Pill(_)
        | Press::Out(_)
        | Press::Cancel
        | Press::LoadText
        | Press::LeaveText
        | Press::OutAll
        | Press::Settings
        | Press::Inbox(_)
        | Press::Lock
        | Press::SignAnother
        | Press::PowerOff
        | Press::FileMenu(_)
        | Press::FileFirst(_) => None,
    }
}

/// The sticks the sheets that are up ask about.
fn asked_about(state: &State) -> Vec<StickId> {
    let menu = state.menu.as_ref().map(|(stick, _)| stick);
    let naming = state.naming.as_ref().map(|n| &n.stick);
    let sheets = [state.taken_on.as_ref(), menu, naming];
    sheets.into_iter().flatten().cloned().collect()
}

/// What the person did on stick `a` before the sticks changed; the reads it leaves unanswered.
type Before = fn(&mut State, &TestView) -> Vec<AskFor<Msg>>;

/// Write pressed for the vault alone on each stick in turn, both on their way before either is
/// answered: each name is taken, `a`'s asked about first.
fn vault_to_both(state: &mut State, view: &TestView, did: &mut Did) {
    tick_out(state, view, NOTE);
    let mut writes = Vec::new();
    for at in [0, 1] {
        show(state, view, at);
        for take in press_on(state, view, Press::Write).changes {
            writes.extend(run(state, view, answered(take, b"ours")).asks);
        }
    }
    assert_eq!(writes.len(), 2);
    for write in writes {
        let taken = did.answer(write);
        let _ = run(state, view, taken);
    }
}

/// The menu of the note on stick `a` opened, then this pressed.
fn from_menu(state: &mut State, view: &TestView, then: Press) -> Seen<Msg, Out> {
    let menu = Press::Menu(id("a"), 0, Text::of("note.txt"));
    let _ = run(state, view, Msg::Press(menu));
    run(state, view, Msg::Press(then))
}

/// The visit's page and the sheets it raises for a stick, as they stand for stick `a`.
const BEFORE: &[Before] = &[
    // The page.
    |_, _| Vec::new(),
    // Its files being read.
    |state, view| press_on(state, view, Press::Copy).asks,
    // Already on the stick.
    |state, view| {
        tick_out(state, view, VAULT);
        press_on(state, view, Press::Write).asks
    },
    // A vault's name taken on `a`, and then on `b`.
    |state, view| {
        vault_to_both(state, view, &mut Did::default());
        show(state, view, 0);
        Vec::new()
    },
    // The note's menu, its Rename with a name typed, and the stick's own name typed.
    |state, view| {
        let menu = Press::Menu(id("a"), 0, Text::of("note.txt"));
        run(state, view, Msg::Press(menu)).asks
    },
    |state, view| {
        let _ = from_menu(state, view, Press::Rename);
        run(state, view, Msg::Key(Key::Char('x'))).asks
    },
    |state, view| {
        let _ = press_on(state, view, Press::StickName);
        run(state, view, Msg::Key(Key::Char('x'))).asks
    },
];

/// How the sticks change: the view then, and whether the person pressed the chip of the other one.
const SWAPS: &[(&[&str], bool)] = &[
    (&["a", "b"], false),
    (&["a", "b"], true),
    (&["b", "a"], false),
    (&["b"], false),
    (&["c", "b"], false),
    (&["a"], false),
];

/// Invariant: Whatever is pressed on the visit's page or a sheet of it, drawn before or after the sticks changed (the other one shown, listed first, pulled, or put in its place), only the stick the press was drawn for is read, written or renamed, only its files come in, and none of it is done once that stick is out.
/// Regression: What was pressed went to the stick shown when it was handled, and files were told apart by their names alone, so a press for one stick wrote, read or signed the other's file of that name.
/// Owner: app
#[test]
fn a_press_acts_only_on_the_stick_it_was_drawn_for() {
    let first = sticks_in(&["a", "b"]);
    let mut all = Did::default();
    for (b, before) in BEFORE.iter().enumerate() {
        for (w, (ids, chip)) in SWAPS.iter().enumerate() {
            let now = sticks_in(ids);
            let stands = || {
                let mut state = State::new(None);
                let _ = facts(&mut state, &first);
                let reads = before(&mut state, &first);
                let shown = drawn(&state, &first, (1400, 3000));
                if *chip {
                    show(&mut state, &now, 1);
                } else {
                    let _ = facts(&mut state, &now);
                }
                (state, reads, shown)
            };
            let (state, _, mut presses) = stands();
            presses.extend(drawn(&state, &now, (1400, 3000)));
            for (n, press) in presses.into_iter().enumerate() {
                let at = format!("page {b}, change {w}, press {n}");
                let (mut state, reads, _) = stands();
                let mut did = Did::default();
                let whose = whose(&press, &id("a"));
                let stood = asked_about(&state);
                let pressed = run(&mut state, &now, Msg::Press(press));
                did.settle(&mut state, &now, pressed);
                let is_in = |s: &StickId| ids.contains(&s.0.as_str());
                let mine = |s: &StickId| Some(s) == whose.as_ref() && is_in(s);
                assert!(did.read.iter().all(mine), "{at}: read another stick");
                assert!(did.changed.iter().all(mine), "{at}: changed another stick");
                let mut asks = asked_about(&state).into_iter();
                let stands = asks.all(|s| mine(&s) || stood.contains(&s));
                assert!(stands, "{at}: a sheet for another stick");
                // The files being read before come in still, from the stick they were asked of.
                for ask in reads {
                    let answer = Did::default().answer(ask);
                    let read = run(&mut state, &now, answer);
                    did.settle(&mut state, &now, read);
                }
                let asked_before = |s: &StickId| b == 1 && *s == id("a") && is_in(s);
                let came = |s: &StickId| mine(s) || asked_before(s);
                assert!(did.came.iter().all(came), "{at}: another stick's file");
                all.read.extend(did.read);
                all.changed.extend(did.changed);
                all.came.extend(did.came);
            }
        }
    }
    for touched in [&all.read, &all.changed, &all.came] {
        assert!(["a", "b"].iter().all(|s| touched.contains(&id(s))));
    }
}

/// Invariant: The receipt names the stick each file was written to: a vault whose name was taken on one stick, answered after a later Write to another, is said to be on the first.
/// Regression: The answer went with the last Write, so the vault was said to be on the stick that Write was for.
/// Owner: app
#[test]
fn a_receipt_names_the_stick_its_file_was_written_to() {
    let view = sticks_in(&["a", "b"]);
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    let mut did = Did::default();
    vault_to_both(&mut state, &view, &mut did);
    let vault = view.ctx().view.session.outbox()[VAULT].id;
    for of in ["b", "a"] {
        // The first of the two is `a`'s: `b`'s press answers nothing until it is first.
        let press = Press::Overwrite(id(of), vault);
        let pressed = run(&mut state, &view, Msg::Press(press));
        did.settle(&mut state, &view, pressed);
    }
    let on = state.wrote_as("v.kdbx").map(|(label, _)| label.clone());
    assert_eq!(on, Some(Text::of("a")));
    let press = Press::Overwrite(id("b"), vault);
    let pressed = run(&mut state, &view, Msg::Press(press));
    did.settle(&mut state, &view, pressed);
    let on = state.wrote_as("v.kdbx").map(|(label, _)| label.clone());
    assert_eq!(on, Some(Text::of("b")), "one write, two sticks");
}

/// Invariant: A secret written to two sticks is named in the notice of both, though the first answer took the file out of the Outbox before the second came.
/// Regression: The second answer looked for the file in the Outbox, found none and took it for no secret, so the stick held an unprotected secret with no word of it.
/// Owner: app
#[test]
fn a_secret_written_to_two_sticks_is_named_on_both() {
    let sticks = || vec![stick("a", false, &[]), stick("b", false, &[])];
    let holds = TestView::device()
        .with_sticks(sticks())
        .with_outbox_named("seed.txt")
        .with_secret_file("seed.txt");
    let gone = TestView::device().with_sticks(sticks());
    let mut state = State::new(None);
    let _ = facts(&mut state, &holds);
    tick_out(&mut state, &holds, 0);
    let mut writes = Vec::new();
    for at in [0, 1] {
        show(&mut state, &holds, at);
        let take = press_on(&mut state, &holds, Press::Write).changes.remove(0);
        writes.extend(run(&mut state, &holds, answered(take, b"words")).asks);
    }
    for (write, view) in writes.into_iter().zip([&holds, &gone]) {
        let _ = run(&mut state, view, write_answered(write));
    }
    let named: Vec<_> = state.unprotected.iter().map(|u| &u.stick).collect();
    assert_eq!(named, [&id("a"), &id("b")]);
}

/// Invariant: The free name Save beside offers on one stick does not avoid a name written to another.
/// Regression: The names just written were kept without their stick, so the other stick's copy was offered a name further on than it needed.
/// Owner: app
#[test]
fn a_free_name_goes_by_its_own_stick() {
    let files = [("v.kdbx", 9), ("w.kdbx", 9)];
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &files), stick("b", false, &files)])
        .with_outbox_vault("v.kdbx")
        .with_outbox_vault("w.kdbx");
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    // The visit ticks one vault: the other is ticked by the person.
    tick_out(&mut state, &view, 1);
    let mut writes = Vec::new();
    for at in [0, 1] {
        show(&mut state, &view, at);
        for take in press_on(&mut state, &view, Press::Write).changes {
            writes.extend(run(&mut state, &view, answered(take, b"ours")).asks);
        }
    }
    let mut did = Did::default();
    for write in writes {
        let taken = did.answer(write);
        let _ = run(&mut state, &view, taken);
    }
    // Both vaults go beside on `a`; `b` is then asked about the first.
    let mut offered = Vec::new();
    for at in [0, 1] {
        offered.extend(state.names.front().map(|t| t.beside.clone()));
        let vault = view.ctx().view.session.outbox()[at].id;
        let press = Msg::Press(Press::Beside(id("a"), vault));
        let pressed = run(&mut state, &view, press);
        did.settle(&mut state, &view, pressed);
    }
    let first = state.names.front().expect("asked about `b`");
    assert_eq!((&first.stick, &first.beside), (&id("b"), &offered[0]));
}

/// Invariant: A page's Bring in opens Files on the stick it names, the first listed, with that stick's own ticks, though the other was shown before.
/// Regression: With two sticks in, Bring in from the first opened Files on the other, whose files Import then brought in.
/// Owner: app
#[test]
fn bring_in_opens_on_the_stick_it_names() {
    let sticks = vec![
        stick("a", false, &[("a.psbt", 4)]),
        stick("b", false, &[("b.psbt", 4)]),
    ];
    let view = TestView::device().with_sticks(sticks);
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    show(&mut state, &view, 1);
    let _ = run(&mut state, &view, Msg::Visit(crate::Origin::Elsewhere));
    let read = press_on(&mut state, &view, Press::Copy);
    let of: Vec<String> = read
        .asks
        .into_iter()
        .map(|ask| match asked(ask).0 {
            PortAsk::Storage(StorageAsk::Read { stick, name }) => {
                format!("{} {}", stick.0.as_str(), name.as_str())
            }
            _ => panic!("a read of a stick's file"),
        })
        .collect();
    assert_eq!(of, ["a a.psbt"]);
}
