//! The stick visit by what a person or the disk process does: a stick arriving and leaving, the
//! visit's gate, copying in, writing out, a name taken on the stick and the write that waits for
//! a lock.

use faraday_app_test::{Seen, TestView, asked, changed, seen};
use faraday_kernel::{
    AnyChange, Carried, Done, FactsChanged, Feature, FileId, Holds, Notice, route, session,
};
use faraday_port::bytes::Bytes;
use faraday_port::storage::{
    Codes, OnTaken, Sha256, StickId, StickInfo, StickMake, StorageAnswer, StorageAsk, Written,
};
use faraday_port::{Answer, Ask as PortAsk, Order};
use faraday_text::Text;

use crate::state::{Ask, Logged, NameTaken, Sending, Sheet};
use crate::wait::WriteWait;
use crate::{Msg, Origin, Out, Press, Sent, State, StickVisit, Wrote};

#[cfg(test)]
mod import_and_sign;
#[cfg(test)]
mod load_after_selftest;
#[cfg(test)]
mod names;
#[cfg(test)]
mod over_a_lock;
#[cfg(test)]
mod secret_notice;
#[cfg(test)]
mod settings_file;
#[cfg(test)]
mod spend_lock_write;
#[cfg(test)]
mod two_sticks;
#[cfg(test)]
mod vault_lines;

fn stick(id: &str, boot: bool, files: &[(&str, u64)]) -> StickInfo {
    StickInfo {
        id: StickId(Text::of(id)),
        label: Text::of(id),
        boot,
        serial: None,
        files: files.iter().map(|(n, s)| (Text::of(n), *s)).collect(),
        vaults: Vec::new(),
        make: StickMake::default(),
    }
}

fn id(s: &str) -> StickId {
    StickId(Text::of(s))
}

fn run(state: &mut State, view: &TestView, msg: Msg) -> Seen<Msg, Out> {
    seen(route::<StickVisit>(state, msg, &view.ctx()))
}

/// A press the stick's card or Write draws for the stick shown.
fn press_on(state: &mut State, view: &TestView, press: fn(StickId) -> Press) -> Seen<Msg, Out> {
    let shown = view.ctx().view.facts.sticks.listed[state.shown].id.clone();
    run(state, view, Msg::Press(press(shown)))
}

/// A press on the tick of the file in this row of the stick shown.
fn tick(state: &mut State, view: &TestView, row: usize) {
    let stick = view.ctx().view.facts.sticks.listed[state.shown].clone();
    let press = Press::In(stick.id, stick.files[row].0.clone());
    let _ = run(state, view, Msg::Press(press));
}

/// A press on the tick of the file in this row of the Outbox.
fn tick_out(state: &mut State, view: &TestView, row: usize) {
    let file = view.ctx().view.session.outbox()[row].id;
    let _ = run(state, view, Msg::Press(Press::Out(file)));
}

/// A press on the chip of the stick in this place of the listing.
fn show(state: &mut State, view: &TestView, at: usize) {
    let stick = view.ctx().view.facts.sticks.listed[at].id.clone();
    let _ = run(state, view, Msg::Press(Press::Stick(stick)));
}

fn facts(state: &mut State, view: &TestView) -> Seen<Msg, Out> {
    seen(StickVisit::notice(
        state,
        &Notice::Facts(FactsChanged::Sticks),
        &view.ctx(),
    ))
}

fn showed(s: &Seen<Msg, Out>) -> bool {
    s.outs.iter().any(|o| matches!(o, Out::Show | Out::Asked))
}

fn locked_first(s: &Seen<Msg, Out>) -> bool {
    s.outs.iter().any(|o| matches!(o, Out::LockFirst))
}

/// Whether the Inbox was asked to hold a file for this answer, and what became of it once the
/// session answered as a new file under the name it came with: `Some(true)` it stays, `Some(false)`
/// the session was asked to remove it again, `None` it was never asked.
fn copied(state: &mut State, view: &TestView, mut s: Seen<Msg, Out>) -> Option<bool> {
    let (what, reply) = changed(s.changes.pop()?);
    let AnyChange::Session(session::Change::PutInbox(put)) = what else {
        return None;
    };
    let file = view
        .ctx()
        .view
        .session
        .inbox()
        .iter()
        .find(|f| f.name == put.name)
        .map_or(FileId::minted(1), |f| f.id);
    let done = Done::Session(session::Done::PutInbox(Ok(session::Arrived {
        file,
        name: put.name,
        how: session::Arrival::Listed,
    })));
    let after = run(state, view, reply(done).0);
    let removed = after.changes.into_iter().any(|c| {
        matches!(
            changed(c).0,
            AnyChange::Session(session::Change::RemoveFile(_))
        )
    });
    Some(!removed)
}

fn sha(bytes: &[u8]) -> Sha256 {
    Sha256(faraday_crypto::sha256(bytes))
}

fn ask(ticket: u32, stick: &str, name: &str) -> Ask {
    Ask {
        ticket,
        stick: id(stick),
        name: Text::of(name),
    }
}

/// The read an ask carries answered with these bytes, as the disk process answers it.
fn read_answered(ask: faraday_kernel::AskFor<Msg>, bytes: &[u8]) -> Msg {
    let answer = Answer::Storage(StorageAnswer::Read(Ok(Bytes::new(bytes.to_vec()))));
    faraday_app_test::answer(ask, answer)
}

/// The codes an ask waits for answered: the picture and what each of its codes holds.
fn codes_answered(ask: faraday_kernel::AskFor<Msg>, codes: &[&[u8]]) -> Msg {
    let answer = Answer::Storage(StorageAnswer::Codes(Ok(Codes {
        picture: Bytes::new(vec![9; 9]),
        codes: codes.iter().map(|c| Bytes::new(c.to_vec())).collect(),
    })));
    faraday_app_test::answer(ask, answer)
}

/// The Inbox's answer to a put: a new file, listed as `file` under the name it came with.
fn put_answered(change: faraday_kernel::ChangeFor<Msg>, file: FileId) -> Msg {
    let (what, reply) = changed(change);
    let AnyChange::Session(session::Change::PutInbox(put)) = what else {
        panic!("a put in the Inbox");
    };
    let done = Done::Session(session::Done::PutInbox(Ok(session::Arrived {
        file,
        name: put.name,
        how: session::Arrival::Listed,
    })));
    reply(done).0
}

/// The write an ask carries answered as written, under the name it was sent with.
pub(crate) fn write_answered(ask: faraday_kernel::AskFor<Msg>) -> Msg {
    let (what, reply) = asked(ask);
    let PortAsk::Storage(StorageAsk::Write { name, .. }) = what else {
        panic!("a write to the stick");
    };
    let wrote = Written::Wrote { wrote_as: name };
    reply(Answer::Storage(StorageAnswer::Written(Ok(wrote)))).0
}

/// A TakeFile change answered with these bytes.
pub(crate) fn answered(change: faraday_kernel::ChangeFor<Msg>, bytes: &[u8]) -> Msg {
    let (what, reply) = changed(change);
    assert!(matches!(
        what,
        AnyChange::Session(session::Change::TakeFile(_))
    ));
    let done = Done::Session(session::Done::TakeFile(Ok(Bytes::new(bytes.to_vec()))));
    reply(done).0
}

/// Whether Faraday's `file` is known the same as `n.txt` of stick `a`, listed at `size`.
fn known_same(state: &State, size: u64, file: FileId) -> bool {
    let on = stick("a", false, &[("n.txt", size)]);
    state.same.on(&on, "n.txt", file)
}

/// What an ask asks of the disk process.
fn asked_of(ask: faraday_kernel::AskFor<Msg>) -> PortAsk {
    asked(ask).0
}

/// The write an ask carries: the file's name, whether it replaces, and what a taken name does.
fn written(ask: faraday_kernel::AskFor<Msg>) -> Option<(Text, bool, OnTaken)> {
    sent_write(ask).map(|(name, replace, on_taken, _)| (name, replace, on_taken))
}

/// The write an ask carries, as `written` gives it, and the copies it names to the disk process.
fn sent_write(ask: faraday_kernel::AskFor<Msg>) -> Option<(Text, bool, OnTaken, Vec<[u8; 32]>)> {
    match asked(ask).0 {
        PortAsk::Storage(StorageAsk::Write {
            name,
            replace,
            on_taken,
            copies,
            ..
        }) => Some((
            name,
            replace,
            on_taken,
            copies.into_iter().map(|c| c.0).collect(),
        )),
        _ => None,
    }
}

/// The bytes of a file that is a vault by its contents (KeePass 4 and a vault's length): `tag`
/// tells one from another.
fn vault_bytes(tag: u8) -> Vec<u8> {
    let mut bytes = vec![tag; 400];
    bytes[..8].copy_from_slice(&faraday_codec::vault_file::SIGNATURE);
    bytes[10..12].copy_from_slice(&4u16.to_le_bytes());
    bytes
}

/// The SeedQR of a twelve-word seed, as the digits it is read as.
fn seedqr() -> Vec<u8> {
    let mut digits = "0000".repeat(11);
    digits.push_str("0003");
    digits.into_bytes()
}

/// Invariant: A visit from Add a key goes whether or not a key or secret is held, a visit from any other page goes only with nothing held, and a visit with no stick in goes nowhere; each refusal is one refused press, its reason given once.
/// Regression: The visit opened over a held key, so the stick pane stood over a session that must lock first.
/// Owner: app
#[test]
fn a_visit_from_any_page_but_add_a_key_goes_only_with_nothing_held() {
    let held = Holds {
        kept: true,
        ..Holds::NONE
    };
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &[])])
        .with_holds(held);
    let mut state = State::new(None);
    let from_add = run(&mut state, &view, Msg::Visit(Origin::AddKey));
    assert!(showed(&from_add) && from_add.notes.is_empty());
    let elsewhere = run(&mut state, &view, Msg::Visit(Origin::Elsewhere));
    assert!(!showed(&elsewhere) && elsewhere.refused.len() == 1 && elsewhere.notes.is_empty());
    let free = TestView::device().with_sticks(vec![stick("a", false, &[])]);
    assert!(showed(&run(
        &mut state,
        &free,
        Msg::Visit(Origin::Elsewhere)
    )));
    let none = TestView::device();
    let nothing = run(&mut state, &none, Msg::Visit(Origin::AddKey));
    assert!(!showed(&nothing) && nothing.refused.len() == 1 && nothing.notes.is_empty());
}

/// Invariant: A stick arriving while the camera is on is not taken: the visit shows and Lock is offered only once the camera is off.
/// Regression: A stick shown by the kernel during a scan put the Lock sheet over the scan without turning the camera off (main 61abed3b8, 93f293b51).
/// Owner: app
#[test]
fn a_stick_arriving_while_the_camera_is_on_is_held_back() {
    let view = TestView::device().with_sticks(vec![stick("a", false, &[])]);
    let mut state = State::new(None);
    let _ = run(&mut state, &view, Msg::Camera(true));
    let arrived = facts(&mut state, &view);
    assert!(!showed(&arrived) && !locked_first(&arrived));
    let off = run(&mut state, &view, Msg::Camera(false));
    assert!(showed(&off));
    let unclean = TestView::device()
        .with_sticks(vec![stick("a", false, &[])])
        .with_unclean();
    let mut state = State::new(None);
    let _ = run(&mut state, &unclean, Msg::Camera(true));
    assert!(!locked_first(&facts(&mut state, &unclean)));
    let off = run(&mut state, &unclean, Msg::Camera(false));
    assert!(locked_first(&off) && !showed(&off));
}

/// Invariant: The boot stick alone at its first look leaves the page as it is, and put back after a pull shows the visit; a listing with another stick shows the visit.
/// Regression: The visit sent Show for the boot stick at power-on, so the device opened Files for a boot stick with nothing to bring in; Files opens for a file to bring in through the import's list (F328), not the visit.
/// Owner: app
#[test]
fn the_boot_stick_alone_at_its_first_look_leaves_the_page() {
    let boot = TestView::device().with_sticks(vec![stick("boot", true, &[("x.txt", 1)])]);
    let mut state = State::new(None);
    assert!(!showed(&facts(&mut state, &boot)));
    let _ = facts(&mut state, &TestView::device());
    assert!(showed(&facts(&mut state, &boot)));
    let both = TestView::device().with_sticks(vec![
        stick("boot", true, &[("x.txt", 1)]),
        stick("a", false, &[]),
    ]);
    let mut state = State::new(None);
    assert!(showed(&facts(&mut state, &both)));
}

/// Invariant: A process that holds something a lock loses is offered Lock when a stick arrives, never the visit, and a write that waited is given up.
/// Regression: A stick arriving over an unclean process opened the visit, and a kept write went to it.
/// Owner: app
#[test]
fn a_stick_arriving_over_an_unclean_process_offers_lock() {
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &[("x.txt", 1)])])
        .with_unclean();
    let wait = WriteWait {
        stick: Some(Text::of("id:a")),
        label: Text::default(),
        spend: false,
        names: vec![Text::of("x.txt")],
        hashes: vec![[1; 32]],
    };
    let mut state = State::new(Some(wait));
    let arrived = facts(&mut state, &view);
    assert!(locked_first(&arrived) && !showed(&arrived));
    assert!(arrived.changes.is_empty() && state.write_waiting.is_none());
}

/// Invariant: When the last stick goes, the press the Pull sheet waited with carries on, once, and the sheet is gone; with the sheet cancelled first the press is given up, and the pull carries nothing on.
/// Regression: The Pull sheet stood after its stick went and the press waiting on it never ran, or a press given up ran at the next pull.
/// Owner: app
#[test]
fn a_stick_pulled_lets_what_waited_carry_on() {
    let with = TestView::device().with_sticks(vec![stick("a", false, &[])]);
    let resumed = |s: &Seen<Msg, Out>| s.outs.iter().filter(|o| matches!(o, Out::Resume)).count();
    for cancelled in [false, true] {
        let mut state = State::new(None);
        let _ = facts(&mut state, &with);
        let _ = run(&mut state, &with, Msg::Pull);
        assert_eq!(state.sheet, Some(Sheet::Pull));
        if cancelled {
            let given = run(&mut state, &with, Msg::Press(Press::Cancel));
            assert!(matches!(given.outs[..], [Out::PullGivenUp]));
        }
        let out = facts(&mut state, &TestView::device());
        assert!(out.outs.iter().any(|o| matches!(o, Out::Pulled { .. })));
        assert_eq!(resumed(&out), usize::from(!cancelled));
        assert!(state.sheet.is_none());
    }
}

/// Invariant: A write kept for a lock is given up when the stick it named is pulled, and the last stick going is told to the parent, which says "Stick removed" once it knows what the pull loaded; with another stick still in, the one named going gives it up and the one staying does not.
/// Regression: A "Lock and write" kept for a pulled stick went on to the next stick, or to a lock the person pressed minutes later.
/// Owner: app
#[test]
fn a_write_kept_for_a_lock_is_given_up_when_its_stick_is_pulled() {
    let wait = || WriteWait {
        stick: Some(Text::of("id:a")),
        label: Text::default(),
        spend: false,
        names: vec![Text::of("x.txt")],
        hashes: vec![[1; 32]],
    };
    let both = TestView::device().with_sticks(vec![stick("a", false, &[]), stick("b", false, &[])]);
    let mut state = State::new(None);
    let _ = facts(&mut state, &both);
    state.lock_to_write = Some(wait());
    // The other stick goes: the wait stays.
    let only_a = TestView::device().with_sticks(vec![stick("a", false, &[])]);
    let _ = facts(&mut state, &only_a);
    assert!(state.lock_to_write.is_some(), "the named stick is still in");
    // The named stick goes with another in: given up.
    let mut state = State::new(None);
    let _ = facts(&mut state, &both);
    state.lock_to_write = Some(wait());
    let only_b = TestView::device().with_sticks(vec![stick("b", false, &[])]);
    let _ = facts(&mut state, &only_b);
    assert!(state.lock_to_write.is_none());
    // The last one goes: given up, and the person is told.
    let mut state = State::new(None);
    let _ = facts(&mut state, &only_a);
    state.lock_to_write = Some(wait());
    let out = facts(&mut state, &TestView::device());
    assert!(state.lock_to_write.is_none());
    assert!(out.outs.iter().any(|o| matches!(o, Out::Pulled { .. })));
    assert!(
        out.notes.is_empty(),
        "the parent says it, with the keys the pull loaded"
    );
    let mut carried = Carried::empty();
    StickVisit::carry(&mut state, &mut carried);
    assert!(carried.take::<WriteWait>(crate::WRITE_WAITING).is_none());
}

/// Invariant: Leaving the Files page with the Write out sheet up closes it and gives its kept write up, so a lock pressed elsewhere writes nothing.
/// Regression: The Write out sheet and its kept write outlived the page, and a later lock wrote the files to a stick.
/// Owner: app
#[test]
fn leaving_the_page_gives_the_kept_write_up() {
    let view = TestView::device()
        .with_sticks(vec![stick("s", false, &[])])
        .with_outbox_named("a.txt")
        .with_unclean();
    let mut state = State::new(None);
    state.out = vec![Text::of("a.txt")];
    let sent = run(&mut state, &view, Msg::TakeWrite(vec![Text::of("a.txt")]));
    for change in sent.changes {
        let msg = answered(change, b"alpha");
        let _ = run(&mut state, &view, msg);
    }
    assert!(state.lock_to_write.is_some());
    let _ = StickVisit::notice(&mut state, &Notice::Left, &view.ctx());
    assert!(state.sheet.is_none() && state.lock_to_write.is_none());
    let mut carried = Carried::empty();
    StickVisit::carry(&mut state, &mut carried);
    assert!(carried.take::<WriteWait>(crate::WRITE_WAITING).is_none());
}

/// Invariant: A picture holding a SeedQR comes in only on the person's own tick: another is dropped, left listed, and said so.
/// Regression: A picture of a seed's code was copied into the Inbox from a default tick (main 658c5f846).
/// Owner: app
#[test]
fn a_pictures_secret_codes_come_in_only_on_the_persons_own_tick() {
    let view = TestView::device().with_sticks(vec![stick("a", false, &[("seed.png", 9)])]);
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    let import = |state: &mut State| {
        let mut pressed = press_on(state, &view, Press::Copy);
        let answer = codes_answered(pressed.asks.remove(0), &[&seedqr()]);
        let read = run(state, &view, answer);
        copied(state, &view, read)
    };
    assert_eq!(import(&mut state), None);
    assert!(matches!(state.log.as_slice(), [Logged::NotCopied(_)]));
    tick(&mut state, &view, 0);
    assert_eq!(import(&mut state), Some(true));
}

/// Invariant: Whose tick a file was asked on is what it was when Import was pressed: a default tick on one stick is not made the person's own by a tick of the same name on the stick shown since, and the person's own tick is kept though another stick came in.
/// Regression: The tick was looked up by the file's name when the read was answered, among the ticks of the stick shown then, so a picture of a seed came in unasked, or one asked for was refused.
/// Owner: app
#[test]
fn a_file_being_read_keeps_the_tick_it_was_asked_on() {
    let picture = [("IMG_0001.png", 9)];
    let a = TestView::device().with_sticks(vec![stick("a", false, &picture)]);
    let both = TestView::device().with_sticks(vec![
        stick("a", false, &picture),
        stick("b", false, &picture),
    ]);
    let mut state = State::new(None);
    let _ = facts(&mut state, &both);
    let mut pressed = press_on(&mut state, &both, Press::Copy);
    show(&mut state, &both, 1);
    let _ = press_on(&mut state, &both, Press::InAll);
    tick(&mut state, &both, 0);
    let answer = codes_answered(pressed.asks.remove(0), &[&seedqr()]);
    let read = run(&mut state, &both, answer);
    assert_eq!(copied(&mut state, &both, read), None);
    assert_eq!(state.inn.len(), 1, "the other stick's tick stays");

    let mut state = State::new(None);
    let _ = facts(&mut state, &a);
    let _ = press_on(&mut state, &a, Press::InAll);
    tick(&mut state, &a, 0);
    let mut pressed = press_on(&mut state, &a, Press::Copy);
    let _ = facts(&mut state, &both);
    let answer = codes_answered(pressed.asks.remove(0), &[&seedqr()]);
    let read = run(&mut state, &both, answer);
    assert_eq!(copied(&mut state, &both, read), Some(true));
}

/// Invariant: Import pressed again while its files are being read loses none of them: none is asked twice, each answer brings its file in, and with Import and load pressed the second time they load at the pull.
/// Regression: A second press made the first one's answers stale and left the files marked as being read, so they never came in and could not be asked for again.
/// Owner: app
#[test]
fn a_second_import_loses_no_file_being_read() {
    let view =
        TestView::device().with_sticks(vec![stick("a", false, &[("one.txt", 3), ("two.txt", 3)])]);
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    let pressed = press_on(&mut state, &view, Press::Copy);
    assert_eq!(pressed.asks.len(), 2);
    let again = press_on(&mut state, &view, Press::CopyLoad);
    assert!(again.asks.is_empty(), "both are being read");
    let files = [FileId::minted(1), FileId::minted(2)];
    for (ask, file) in pressed.asks.into_iter().zip(files) {
        let mut read = run(&mut state, &view, read_answered(ask, b"abc"));
        let put = put_answered(read.changes.remove(0), file);
        let _ = run(&mut state, &view, put);
    }
    let pulled = facts(&mut state, &TestView::device().with_selftest_passed());
    assert!((pulled.outs.iter()).any(|o| matches!(o, Out::Pulled { load, .. } if *load == files)));
}

/// Invariant: A file read from a stick that has been pulled since does not come in, though a stick is in that place again; the file is asked for anew by the next Import.
/// Regression: A late read answer put a pulled stick's file into the Inbox, as the file of the stick put in after it.
/// Owner: app
#[test]
fn a_read_asked_before_a_pull_brings_nothing_in_after_it() {
    let view = TestView::device().with_sticks(vec![stick("a", false, &[("n.txt", 3)])]);
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    let mut first = press_on(&mut state, &view, Press::Copy);
    let _ = facts(&mut state, &TestView::device());
    let _ = facts(&mut state, &view);
    let mut second = press_on(&mut state, &view, Press::Copy);
    let late = run(
        &mut state,
        &view,
        read_answered(first.asks.remove(0), b"old"),
    );
    assert!(late.changes.is_empty());
    let now = run(
        &mut state,
        &view,
        read_answered(second.asks.remove(0), b"new"),
    );
    assert_eq!(copied(&mut state, &view, now), Some(true));
}

/// Invariant: A pull says of each file still being read from that stick that it was not read, with another stick still in too, and says nothing of one the person had unticked.
/// Regression: The files were dropped with nothing said, so an Import cut short by a pull looked done.
/// Owner: app
#[test]
fn a_pull_says_which_files_were_being_read() {
    let a = stick("a", false, &[("one.txt", 3), ("two.txt", 3)]);
    let both = TestView::device().with_sticks(vec![a, stick("b", false, &[])]);
    let left = TestView::device().with_sticks(vec![stick("b", false, &[])]);
    let mut state = State::new(None);
    let _ = facts(&mut state, &both);
    let _ = press_on(&mut state, &both, Press::Copy);
    tick(&mut state, &both, 1);
    let _ = facts(&mut state, &left);
    assert!(matches!(
        state.log.as_slice(),
        [Logged::NotRead(name, crate::Why::Gone)] if name.as_str() == "one.txt"
    ));
}

/// The session's answer to a file the visit put in the Inbox, as the visit is told it.
fn put_msg(own: bool, file: FileId, name: &str, new: bool) -> Msg {
    Msg::Put {
        ask: ask(1, "a", "n.txt"),
        own,
        load: false,
        size: 3,
        from: crate::Putting::File,
        kept: Some(crate::Kept {
            file,
            name: Text::of(name),
            new,
        }),
    }
}

/// Invariant: A file copied in that the Inbox kept under another name, because it held a different file of the name, is said in the visit's log with both names; a file kept as it came says nothing.
/// Regression: The visit kept only whether a file was new, so a stick file kept as `n-2.txt` was never said to have taken another name.
/// Owner: app
#[test]
fn a_copied_file_kept_under_another_name_is_said() {
    let view = TestView::device().with_sticks(vec![stick("a", false, &[("n.txt", 3)])]);
    let mut state = State::new(None);
    let _ = run(
        &mut state,
        &view,
        put_msg(true, FileId::minted(1), "n.txt", true),
    );
    assert!(state.log.is_empty());
    let _ = run(
        &mut state,
        &view,
        put_msg(true, FileId::minted(2), "n-2.txt", true),
    );
    let [Logged::KeptAs(asked, kept)] = state.log.as_slice() else {
        panic!("the rename is not logged");
    };
    assert_eq!((asked.as_str(), kept.as_str()), ("n.txt", "n-2.txt"));
}

/// Whether the visit asked the session to take the file `id` out of the Inbox again.
fn removed(s: Seen<Msg, Out>, id: FileId) -> bool {
    s.changes.into_iter().any(|c| {
        matches!(
            changed(c).0,
            AnyChange::Session(session::Change::RemoveFile(session::RemoveFile(f))) if f == id
        )
    })
}

/// Invariant: A copied file the Inbox reads as a secret stays only when the person ticked it themselves: any other is taken out of the Inbox again and said not copied, and a secret that was listed already is left.
/// Regression: Copied files all went into the Inbox, so a seed file left on a stick by default tick was held in the session (main d5e312cf7).
/// Owner: app
#[test]
fn a_copied_secret_stays_only_on_the_persons_own_tick() {
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &[("n.txt", 3)])])
        .with_inbox_file("n.txt", session::FileKind::Words)
        .with_secret_file("n.txt");
    let file = view.ctx().view.session.inbox()[0].id;
    let mut state = State::new(None);
    let out = run(&mut state, &view, put_msg(false, file, "n.txt", true));
    assert!(removed(out, file));
    assert!(matches!(state.log.as_slice(), [Logged::NotCopied(_)]));
    state.log.clear();
    let own = run(&mut state, &view, put_msg(true, file, "n.txt", true));
    assert!(!removed(own, file) && state.log.is_empty());
    let listed = run(&mut state, &view, put_msg(false, file, "n.txt", false));
    assert!(!removed(listed, file));
    let plain = TestView::device()
        .with_sticks(vec![stick("a", false, &[("n.txt", 3)])])
        .with_inbox_file("n.txt", session::FileKind::Other);
    let file = plain.ctx().view.session.inbox()[0].id;
    let kept = run(&mut state, &plain, put_msg(false, file, "n.txt", true));
    assert!(!removed(kept, file));
}

/// Invariant: A copied file is known the same as the stick's only under the name it came with: one the Inbox kept under another name, or one not kept, is not.
/// Regression: A copied file was marked the same on the stick before the Inbox answered, so a file the Inbox renamed or refused showed as held.
/// Owner: app
#[test]
fn a_copied_file_is_the_same_only_under_the_name_it_came_with() {
    let view = TestView::device().with_sticks(vec![stick("a", false, &[("n.txt", 3)])]);
    let mut state = State::new(None);
    let file = FileId::minted(100);
    let _ = run(&mut state, &view, put_msg(false, file, "n-2.txt", true));
    assert!(!known_same(&state, 3, file));
    let none = Msg::Put {
        ask: ask(1, "a", "n.txt"),
        own: false,
        load: false,
        size: 3,
        from: crate::Putting::File,
        kept: None,
    };
    let _ = run(&mut state, &view, none);
    assert!(!known_same(&state, 3, file));
    assert!(matches!(
        state.log.as_slice(),
        [Logged::KeptAs(..), Logged::NotRead(..)]
    ));
    let _ = run(&mut state, &view, put_msg(false, file, "n.txt", true));
    assert!(known_same(&state, 3, file));
}

/// Invariant: Overwrite on the name-taken sheet sends the write over only with the SHA-256 of the file on the stick, else beside it, and the bytes sent again must still be those first sent.
/// Regression: Overwrite replaced a file nothing proved was a copy, or sent other bytes than the first write.
/// Owner: app
#[test]
fn overwrite_is_only_with_the_hash_of_the_file_on_the_stick() {
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &[("v.kdbx", 9)])])
        .with_outbox_named("v.kdbx");
    let first = b"first bytes".to_vec();
    let sent_id = view.ctx().view.session.outbox()[0].id;
    let entry = |on_stick: Option<Sha256>| NameTaken {
        stick: id("a"),
        name: Text::of("v.kdbx"),
        on_stick: Text::of("v.kdbx"),
        sha: on_stick,
        sent: Some(sha(&first)),
        id: sent_id,
        inbox: false,
        beside: Text::new(),
        other: None,
    };
    let known = Some(sha(b"on stick"));
    let overwrite = || Press::Overwrite(id("a"), sent_id);
    for (press, on_stick, expect) in [
        (overwrite(), known, OnTaken::Over(sha(b"on stick"))),
        (overwrite(), None, OnTaken::Beside),
        (Press::Beside(id("a"), sent_id), known, OnTaken::Beside),
    ] {
        let mut state = State::new(None);
        state.names.push_back(entry(on_stick));
        state.sheet = Some(Sheet::NameTaken);
        let mut pressed = run(&mut state, &view, Msg::Press(press));
        let take = answered(pressed.changes.remove(0), &first);
        let mut then = run(&mut state, &view, take);
        let (name, _, on_taken) = written(then.asks.remove(0)).expect("a write");
        assert_eq!((name.as_str(), on_taken), ("v.kdbx", expect));
        assert!(state.sheet.is_none());
    }
    let mut state = State::new(None);
    state.names.push_back(entry(Some(sha(b"on stick"))));
    let mut pressed = run(&mut state, &view, Msg::Press(overwrite()));
    let take = answered(pressed.changes.remove(0), b"changed since");
    let then = run(&mut state, &view, take);
    assert!(then.asks.is_empty());
    assert!(matches!(state.log.as_slice(), [Logged::Given(_)]));
}

/// Invariant: Replace and Keep both act only with the Already on the stick sheet up: a press on the sheet's last frame sends nothing.
/// Regression: Replace and Keep both wrote the ticked files with no sheet to hold the choice.
/// Owner: app
#[test]
fn replace_and_keep_both_act_only_with_their_sheet() {
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &[("out.txt", 1)])])
        .with_outbox_named("out.txt");
    let mut state = State::new(None);
    state.out.push(Text::of("out.txt"));
    for press in [Press::Replace, Press::KeepBoth] {
        let none = press_on(&mut state, &view, press);
        assert!(none.changes.is_empty() && none.asks.is_empty());
    }
    let ask_first = press_on(&mut state, &view, Press::Write);
    assert!(ask_first.changes.is_empty());
    assert_eq!(state.sheet, Some(Sheet::Taken));
    assert_eq!(state.taken.len(), 1);
    let keep = press_on(&mut state, &view, Press::KeepBoth);
    assert_eq!(keep.changes.len(), 1);
    assert!(state.sheet.is_none());
}

/// Invariant: A process that is not clean writes nothing: the Write out sheet stands until it locks.
/// Regression: Write sent files the disk process would refuse, or kept them as written.
/// Owner: app
#[test]
fn an_unclean_process_writes_nothing() {
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &[])])
        .with_outbox_named("out.txt")
        .with_unclean();
    let mut state = State::new(None);
    state.out.push(Text::of("out.txt"));
    let sent = press_on(&mut state, &view, Press::Write);
    assert!(sent.changes.is_empty() && sent.asks.is_empty());
    assert_eq!(state.sheet, Some(Sheet::WriteOut));
}

/// Invariant: A kept "Lock and write" writes only a file whose name and SHA-256 both match one in the Outbox, to the stick it named, and survives its own lock.
/// Regression: A kept write matched a file by name alone, so a file changed since was written.
/// Owner: app
#[test]
fn a_waiting_write_writes_only_the_file_it_hashed() {
    let a = b"alpha".to_vec();
    let b = b"beta".to_vec();
    let wait = WriteWait {
        stick: Some(Text::of("id:s")),
        label: Text::default(),
        spend: false,
        names: vec![Text::of("a.txt"), Text::of("b.txt")],
        hashes: vec![sha(&a).0, sha(&b).0],
    };
    let mut carried = Carried::empty();
    let mut earlier = State::new(None);
    earlier.lock_to_write = Some(wait);
    earlier.names.push_back(NameTaken {
        stick: id("s"),
        name: Text::of("gone"),
        on_stick: Text::of("gone"),
        sha: None,
        sent: None,
        id: faraday_kernel::FileId::minted(1),
        inbox: false,
        beside: Text::new(),
        other: None,
    });
    StickVisit::carry(&mut earlier, &mut carried);
    let view = TestView::device()
        .with_sticks(vec![stick("s", false, &[])])
        .with_outbox_named("a.txt")
        .with_outbox_named("b.txt");
    let (mut state, _) = StickVisit::start(&mut carried, &view.ctx());
    assert!(state.write_waiting.is_some());
    let arrived = facts(&mut state, &view);
    assert!(showed(&arrived) && arrived.changes.len() == 2);
    let mut sends = Vec::new();
    for (change, bytes) in arrived
        .changes
        .into_iter()
        .zip([&a, &b'x'.to_ne_bytes().to_vec()])
    {
        let msg = answered(change, bytes);
        let mut then = run(&mut state, &view, msg);
        sends.extend(then.asks.drain(..).filter_map(written));
    }
    assert_eq!(sends.len(), 1);
    assert_eq!(sends[0].0.as_str(), "a.txt");
    assert!(state.write_waiting.is_none());
}

/// Invariant: A kept write that names a stick not yet in waits for it, and one that names no stick writes nothing.
/// Regression: A waiting write went to the first stick that came, whichever it was.
/// Owner: app
#[test]
fn a_waiting_write_goes_only_to_the_stick_it_named() {
    let wait = |stick: Option<&str>| WriteWait {
        stick: stick.map(Text::of),
        label: Text::default(),
        spend: false,
        names: vec![Text::of("a.txt")],
        hashes: vec![sha(b"alpha").0],
    };
    let view = TestView::device()
        .with_sticks(vec![stick("other", false, &[])])
        .with_outbox_named("a.txt");
    let mut state = State::new(Some(wait(Some("id:s"))));
    let arrived = facts(&mut state, &view);
    assert!(arrived.changes.is_empty() && state.write_waiting.is_some());
    let mut state = State::new(Some(wait(None)));
    let arrived = facts(&mut state, &view);
    assert!(arrived.changes.is_empty() && state.write_waiting.is_none());
}

/// Invariant: A kept write's names and hashes are read back only whole: a control character, a short hash, a line with no name or a missing hash gives up the whole write, and a good one reads back as written.
/// Regression: A newline in a file name made a second line in the kept list (main 948e491e8).
/// Owner: app
#[test]
fn a_kept_write_that_does_not_read_back_whole_is_given_up() {
    use faraday_kernel::CarryValue;
    let good = WriteWait {
        stick: Some(Text::of("0123abcd")),
        label: Text::default(),
        spend: true,
        names: vec![Text::of("a b.txt"), Text::of("c.png")],
        hashes: vec![[7; 32], [9; 32]],
    };
    let kept = good.encode();
    assert!(WriteWait::decode(kept.expose()) == Some(good));
    let wait = |stick: &str, names: &[&str], hashes: usize| WriteWait {
        stick: Some(Text::of(stick)),
        label: Text::default(),
        spend: false,
        names: names.iter().map(|n| Text::of(n)).collect(),
        hashes: vec![[7; 32]; hashes],
    };
    assert!(WriteWait::decode(wait("id:s", &["x.txt"], 1).encode().expose()).is_some());
    for (stick, names, hashes) in [
        ("id:s", &["new\nline"][..], 1),
        ("id:s", &["tab\there"][..], 1),
        ("id\ns", &["x.txt"][..], 1),
        ("id:s", &[""][..], 1),
        ("id:s", &["x.txt"][..], 0),
        ("id:s", &["x.txt"][..], 2),
        ("id:s", &[][..], 0),
    ] {
        let bad = wait(stick, names, hashes).encode();
        assert!(
            WriteWait::decode(bad.expose()).is_none(),
            "{stick:?} {names:?} {hashes}"
        );
    }
    let split = WriteWait {
        stick: None,
        label: Text::default(),
        spend: false,
        names: vec![Text::of("a")],
        hashes: Vec::new(),
    };
    assert!(split.sound().is_none());
}

/// Invariant: The files known the same on a stick are forgotten when the stick is pulled, and a file is marked the same only when its name, size and SHA-256 all match what the stick hashed.
/// Regression: A pulled stick's marks stood for the next stick of the same name, and a file of the same name and size but other bytes was marked (main 7e7cfa757).
/// Owner: app
#[test]
fn files_are_marked_the_same_only_by_name_size_and_hash() {
    let both = TestView::device()
        .with_sticks(vec![
            stick("a", false, &[("n.txt", 5)]),
            stick("b", false, &[]),
        ])
        .with_outbox_named("n.txt");
    let mut state = State::new(None);
    state.looked = true;
    let first = facts(&mut state, &both);
    assert_eq!(first.asks.len(), 1);
    let theirs = sha(b"hello");
    let hashed = run(
        &mut state,
        &both,
        Msg::Hashed {
            ask: ask(0, "a", "n.txt"),
            sha: Some(theirs),
        },
    );
    assert_eq!(hashed.changes.len(), 1);
    let mut changes = hashed.changes;
    let other = answered(changes.remove(0), b"world");
    let _ = run(&mut state, &both, other);
    assert!(!known_same(&state, 5, FileId::minted(0)));
    let hashed = run(
        &mut state,
        &both,
        Msg::Hashed {
            ask: ask(0, "a", "n.txt"),
            sha: Some(theirs),
        },
    );
    let mut changes = hashed.changes;
    let same = answered(changes.remove(0), b"hello");
    let _ = run(&mut state, &both, same);
    assert!(known_same(&state, 5, FileId::minted(0)));
    let _ = run(
        &mut state,
        &both,
        Msg::Hashed {
            ask: ask(0, "b", "n.txt"),
            sha: Some(theirs),
        },
    );
    let one = TestView::device().with_sticks(vec![stick("b", false, &[])]);
    let _ = facts(&mut state, &one);
    assert!(!known_same(&state, 5, FileId::minted(0)));
}

/// Invariant: Faraday Demo's pills plug a stick's folder in or pull it; on a device, whose sticks are put in by hand, a press does nothing.
/// Regression: A device's pill press asked the host to plug a folder in.
/// Owner: app
#[test]
fn a_pill_plugs_a_folder_in_only_where_sticks_are_folders() {
    let mut state = State::new(None);
    let device = run(&mut state, &TestView::device(), Msg::Press(Press::Pill(2)));
    assert!(device.orders.is_empty());
    let demo = run(&mut state, &TestView::demo(), Msg::Press(Press::Pill(2)));
    assert!(matches!(
        demo.orders.as_slice(),
        [Order::ToggleStick(StickId(t))] if t.as_str() == "STICK-2"
    ));
    let boot = run(&mut state, &TestView::demo(), Msg::Press(Press::Pill(1)));
    assert!(matches!(
        boot.orders.as_slice(),
        [Order::ToggleStick(StickId(t))] if t.as_str() == "BOOTSTICK"
    ));
}

/// Invariant: Write pressed again while a file is on its way to the stick does not send it a second time, and its answer, whichever Write sent it, is told once: the file leaves the Outbox, and a secret written is named in the stick's notice.
/// Regression: The second Write made the first one's answer stale and sent the file again, so the stick held the file and a copy beside it, with no word of the first, a secret's included.
/// Owner: app
#[test]
fn a_file_on_its_way_is_sent_once_and_its_answer_counts() {
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &[])])
        .with_outbox_named("sec.txt")
        .with_secret_file("sec.txt");
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    tick_out(&mut state, &view, 0);
    let mut pressed = press_on(&mut state, &view, Press::Write);
    let take = answered(pressed.changes.remove(0), b"words");
    let mut sent = run(&mut state, &view, take);
    let again = press_on(&mut state, &view, Press::Write);
    assert!(again.changes.is_empty(), "it is on its way");
    let answer = || Msg::Wrote {
        sent: Sent {
            ask: ask(1, "a", "sec.txt"),
            file: view.ctx().view.session.outbox()[0].id,
        },
        how: Wrote::As(Text::of("sec.txt")),
    };
    let wrote = run(&mut state, &view, write_answered(sent.asks.remove(0)));
    assert_eq!(wrote.changes.len(), 1, "marked written");
    assert!(state.out.is_empty() && state.wrote("sec.txt"));
    assert_eq!(state.unprotected[0].names, [Text::of("sec.txt")]);
    let twice = run(&mut state, &view, answer());
    assert!(twice.changes.is_empty());
}

/// Invariant: The Already on the stick sheet is answered for its own stick and files alone: it goes when that stick is pulled, though another is in, and Replace then writes nothing; another stick put in meanwhile changes neither the stick nor the files.
/// Regression: The sheet stood after its stick was pulled and Replace wrote over the file of that name on the other stick, which nobody was asked about.
/// Owner: app
#[test]
fn the_taken_sheet_goes_with_its_stick() {
    let files = [("out.txt", 1)];
    let with = |sticks: &[&str]| {
        TestView::device()
            .with_sticks(sticks.iter().map(|s| stick(s, false, &files)).collect())
            .with_outbox_named("out.txt")
            .with_outbox_named("other.txt")
    };
    let asked = |state: &mut State, view: &TestView| {
        let _ = facts(state, view);
        tick_out(state, view, 1);
        let _ = press_on(state, view, Press::Write);
        assert_eq!(state.sheet, Some(Sheet::Taken));
    };
    let mut state = State::new(None);
    asked(&mut state, &with(&["a", "b"]));
    let _ = facts(&mut state, &with(&["b"]));
    assert!(state.sheet.is_none());
    for stick in ["a", "b"] {
        let press = Msg::Press(Press::Replace(id(stick)));
        assert!(run(&mut state, &with(&["b"]), press).changes.is_empty());
    }

    let mut state = State::new(None);
    asked(&mut state, &with(&["b"]));
    let _ = facts(&mut state, &with(&["a", "b"]));
    let mut replace = press_on(&mut state, &with(&["a", "b"]), Press::Replace);
    assert_eq!(replace.changes.len(), 1, "the file it asked about");
    let take = answered(replace.changes.remove(0), b"x");
    let mut then = run(&mut state, &with(&["a", "b"]), take);
    let PortAsk::Storage(StorageAsk::Write { stick, .. }) = asked_of(then.asks.remove(0)) else {
        panic!("a write to the stick");
    };
    assert_eq!(stick, id("b"));
}

/// Invariant: A take-away's Write from a process that is not clean keeps, through the lock, exactly its own ticked files by name and SHA-256 and the stick shown, and the lock that follows carries them.
/// Regression: The take-away's write through a lock sent every ticked file, or none, and a kept write named no hash to check (main d9492c283).
/// Owner: app
#[test]
fn a_take_aways_write_through_a_lock_keeps_its_own_ticked_files_and_hashes() {
    use faraday_kernel::CarryValue;
    let view = TestView::device()
        .with_sticks(vec![stick("s", false, &[])])
        .with_outbox_named("a.txt")
        .with_outbox_named("b.txt")
        .with_outbox_named("c.txt")
        .with_unclean();
    let mut state = State::new(None);
    state.out = vec![Text::of("a.txt"), Text::of("b.txt"), Text::of("c.txt")];
    let offered = vec![Text::of("a.txt"), Text::of("c.txt")];
    let sent = run(&mut state, &view, Msg::TakeWrite(offered));
    assert_eq!(state.sheet, Some(Sheet::WriteOut));
    assert_eq!(
        sent.changes.len(),
        2,
        "only the take-away's own files are hashed"
    );
    for (change, bytes) in sent.changes.into_iter().zip([&b"alpha"[..], &b"gamma"[..]]) {
        let msg = answered(change, bytes);
        let _ = run(&mut state, &view, msg);
    }
    let mut carried = Carried::empty();
    StickVisit::carry(&mut state, &mut carried);
    let kept = carried.take::<WriteWait>(crate::WRITE_WAITING);
    let kept = kept.expect("the write is kept");
    assert_eq!(kept.names, vec![Text::of("a.txt"), Text::of("c.txt")]);
    assert_eq!(kept.hashes, vec![sha(b"alpha").0, sha(b"gamma").0]);
    assert_eq!(kept.stick.as_deref(), Some("id:s"));
    assert!(WriteWait::decode(kept.encode().expose()).is_some());
}

/// Invariant: A take-away's Write writes the files it offers that wait in the Outbox though nothing ticked them (a process that is not clean takes no stick at its arrival, so no default tick stands), and nothing it does not offer or the Outbox does not hold.
/// Regression: The take-away's Write from a process not clean sent no file at all, because the visit read its own tick set, which no flow can set.
/// Owner: app
#[test]
fn a_take_aways_write_ticks_the_files_it_offers() {
    let view = TestView::device()
        .with_sticks(vec![stick("s", false, &[])])
        .with_outbox_named("a.txt")
        .with_outbox_named("b.txt")
        .with_unclean();
    let mut state = State::new(None);
    assert!(state.out.is_empty());
    let offered = vec![Text::of("a.txt"), Text::of("gone.txt")];
    let sent = run(&mut state, &view, Msg::TakeWrite(offered));
    assert_eq!(
        sent.changes.len(),
        1,
        "only the held file is read to be sent"
    );
    assert_eq!(state.plan_names, vec![Text::of("a.txt")]);
    assert!(state.out.contains(&Text::of("a.txt")) && !state.out.contains(&Text::of("b.txt")));
}

/// Invariant: A hash that comes after the Write out sheet was cancelled keeps nothing for the lock, and no file waits through a lock with no stick shown.
/// Regression: A late answer to a cancelled "Lock and write" set the write the next lock carried.
/// Owner: app
#[test]
fn a_cancelled_lock_and_write_keeps_nothing_even_when_a_hash_comes_late() {
    let view = TestView::device()
        .with_sticks(vec![stick("s", false, &[])])
        .with_outbox_named("a.txt")
        .with_unclean();
    let mut state = State::new(None);
    state.out = vec![Text::of("a.txt")];
    let sent = run(&mut state, &view, Msg::TakeWrite(vec![Text::of("a.txt")]));
    let _ = run(&mut state, &view, Msg::Press(Press::Cancel));
    assert!(state.sheet.is_none());
    for change in sent.changes {
        let msg = answered(change, b"alpha");
        let _ = run(&mut state, &view, msg);
    }
    assert!(state.lock_to_write.is_none());
    let none = TestView::device().with_outbox_named("a.txt").with_unclean();
    let mut state = State::new(None);
    state.out = vec![Text::of("a.txt")];
    let sent = run(&mut state, &none, Msg::TakeWrite(vec![Text::of("a.txt")]));
    assert!(sent.changes.is_empty() && state.lock_to_write.is_none());
}

/// Invariant: The idle lock gives up a write waiting for a lock, and a lock a person pressed carries it.
/// Regression: A "Lock and write" survived the idle lock and wrote to a stick nobody was there to see.
/// Owner: app
#[test]
fn the_idle_lock_gives_up_a_waiting_write() {
    let wait = || WriteWait {
        stick: Some(Text::of("id:s")),
        label: Text::default(),
        spend: false,
        names: vec![Text::of("a.txt")],
        hashes: vec![sha(b"alpha").0],
    };
    for idle in [false, true] {
        let mut state = State::new(None);
        state.lock_to_write = Some(wait());
        let mut carried = Carried::empty();
        if idle {
            carried.mark_idle();
        }
        StickVisit::carry(&mut state, &mut carried);
        let kept = carried.take::<WriteWait>(crate::WRITE_WAITING);
        assert_eq!(kept.is_some(), !idle, "idle: {idle}");
    }
}

/// Invariant: A take-away's write onto a name the stick holds asks on the Already on the stick sheet, and Replace writes only the take-away's own files; a kept write asks there too and writes only a file whose hash still matches.
/// Regression: Replace after a take-away's sheet sent every ticked file, and a kept write overwrote a taken name beside it unasked.
/// Owner: app
#[test]
fn the_sheet_answers_only_for_the_files_that_asked() {
    let view = TestView::device()
        .with_sticks(vec![stick("s", false, &[("a.txt", 3)])])
        .with_outbox_named("a.txt")
        .with_outbox_named("b.txt");
    let mut state = State::new(None);
    state.out = vec![Text::of("a.txt"), Text::of("b.txt")];
    let asked_sheet = run(&mut state, &view, Msg::TakeWrite(vec![Text::of("a.txt")]));
    assert_eq!(state.sheet, Some(Sheet::Taken));
    assert!(asked_sheet.changes.is_empty());
    let replace = press_on(&mut state, &view, Press::Replace);
    assert_eq!(replace.changes.len(), 1, "b.txt is not the take-away's");
    // A kept write: the name is taken, so it asks; the file written is the one hashed.
    let mut state = State::new(Some(WriteWait {
        stick: Some(Text::of("id:s")),
        label: Text::default(),
        spend: false,
        names: vec![Text::of("a.txt")],
        hashes: vec![sha(b"alpha").0],
    }));
    let arrived = facts(&mut state, &view);
    assert!(arrived.changes.is_empty());
    assert_eq!(state.sheet, Some(Sheet::Taken));
    let mut replace = press_on(&mut state, &view, Press::Replace);
    assert_eq!(replace.changes.len(), 1);
    let changed_since = answered(replace.changes.remove(0), b"changed");
    let then = run(&mut state, &view, changed_since);
    assert!(then.asks.is_empty(), "a file changed since is not written");
}

/// Invariant: A picture ticked on a stick that is then pulled is not the person's own tick on the stick shown next, so that stick's same-named picture, ticked by default, lets no SeedQR in.
/// Regression: Pulling the shown stick left the tick the person made on it in the own ticks, and the other stick's same-named picture came in as their own tick.
/// Owner: app
#[test]
fn a_tick_made_on_a_pulled_stick_is_not_the_persons_own_on_the_next() {
    let both = TestView::device().with_sticks(vec![
        stick("a", false, &[("IMG_0001.png", 9)]),
        stick("b", false, &[("IMG_0001.png", 9)]),
    ]);
    let mut state = State::new(None);
    let _ = facts(&mut state, &both);
    show(&mut state, &both, 1);
    let _ = press_on(&mut state, &both, Press::InAll);
    tick(&mut state, &both, 0);
    assert_eq!(state.inn, vec![Text::of("IMG_0001.png")]);
    let only_a = TestView::device().with_sticks(vec![stick("a", false, &[("IMG_0001.png", 9)])]);
    let _ = facts(&mut state, &only_a);
    assert_eq!(state.inn, vec![Text::of("IMG_0001.png")]);
    let mut pressed = press_on(&mut state, &only_a, Press::Copy);
    let answer = codes_answered(pressed.asks.remove(0), &[&seedqr()]);
    let out = run(&mut state, &only_a, answer);
    assert_eq!(copied(&mut state, &only_a, out), None);
    assert!(matches!(state.log.as_slice(), [Logged::NotCopied(_)]));
}

/// Invariant: A picture the person unticks and ticks again is their own tick: its SeedQR comes in, as it does for a picture they ticked once.
/// Regression: Unticking and reticking a default-ticked picture left it ticked but not the person's own, and Import refused its SeedQR.
/// Owner: app
#[test]
fn a_picture_the_person_unticks_and_reticks_comes_in_as_their_own_tick() {
    let view = TestView::device().with_sticks(vec![stick("a", false, &[("IMG_0001.png", 9)])]);
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    tick(&mut state, &view, 0);
    tick(&mut state, &view, 0);
    assert_eq!(state.inn, vec![Text::of("IMG_0001.png")]);
    let mut pressed = press_on(&mut state, &view, Press::Copy);
    let answer = codes_answered(pressed.asks.remove(0), &[&seedqr()]);
    let out = run(&mut state, &view, answer);
    assert_eq!(copied(&mut state, &view, out), Some(true));
}

/// Invariant: A hash answered for a stick listed before it was pulled and plugged in again starts no compare, so the file is never marked the same on the old stick's hash.
/// Regression: A hash asked before a pull and answered after the replug went on with a fresh ticket and marked a file the same on the old stick's bytes.
/// Owner: app
#[test]
fn a_hash_asked_before_a_pull_starts_no_compare_after_the_replug() {
    let with = TestView::device()
        .with_sticks(vec![stick("a", false, &[("n.txt", 5)])])
        .with_outbox_named("n.txt");
    let mut state = State::new(None);
    state.looked = true;
    let _ = facts(&mut state, &with);
    let old = state.same_ticket;
    let other = TestView::device().with_sticks(vec![stick("b", false, &[])]);
    let _ = facts(&mut state, &other);
    let _ = facts(&mut state, &with);
    assert_ne!(state.same_ticket, old);
    let late = run(
        &mut state,
        &with,
        Msg::Hashed {
            ask: ask(old, "a", "n.txt"),
            sha: Some(sha(b"hello")),
        },
    );
    assert!(late.changes.is_empty(), "a late hash starts no compare");
}

/// Invariant: When one of two sticks is pulled the other's files are asked for their hashes again, the answer in flight is dropped, and the new answer marks the file the same.
/// Regression: A pull of any stick dropped the shown stick's hash answer in flight and left the file recorded as asked, so it was never marked the same while the stick stayed in.
/// Owner: app
#[test]
fn a_pull_of_one_stick_asks_the_other_sticks_hashes_again() {
    let two = TestView::device()
        .with_sticks(vec![
            stick("a", false, &[("n.txt", 5)]),
            stick("b", false, &[]),
        ])
        .with_outbox_named("n.txt");
    let mut state = State::new(None);
    state.looked = true;
    let first = facts(&mut state, &two);
    assert_eq!(first.asks.len(), 1);
    let old = state.same_ticket;
    let one = TestView::device()
        .with_sticks(vec![stick("a", false, &[("n.txt", 5)])])
        .with_outbox_named("n.txt");
    let again = facts(&mut state, &one);
    assert_eq!(again.asks.len(), 1, "the file is asked again");
    let hashed = |ticket| Msg::Hashed {
        ask: ask(ticket, "a", "n.txt"),
        sha: Some(sha(b"hello")),
    };
    let late = run(&mut state, &one, hashed(old));
    assert!(late.changes.is_empty());
    let ticket = state.same_ticket;
    let now = run(&mut state, &one, hashed(ticket));
    assert_eq!(now.changes.len(), 1);
}

/// Invariant: The Write out sheet names the stick the write waits for by its label, not by the identity kept across the lock.
/// Regression: The sheet read "Lock, then write a.txt to 0123abcd", the stick's serial, where the person knows the stick by its label.
/// Owner: app
#[test]
fn the_write_out_sheet_names_the_stick_by_its_label() {
    let wait = WriteWait {
        stick: Some(Text::of("0123abcd")),
        label: Text::of("BACKUP"),
        spend: false,
        names: vec![Text::of("a.txt")],
        hashes: vec![[1; 32]],
    };
    let line = crate::sheets::lock_names_line(&faraday_strings::EN, &wait);
    assert!(line.as_str().contains("BACKUP") && !line.as_str().contains("0123abcd"));
}

/// Invariant: A name-taken vault sent again goes over the file on the stick only when it comes from the Outbox or from Files and this session has it, never from any other Inbox copy.
/// Regression: Save beside or Overwrite resent an Inbox vault with replace set, so the disk process could write an older copy over a newer one.
/// Owner: app
#[test]
fn a_vault_sent_again_replaces_only_from_the_outbox() {
    let entry = NameTaken {
        stick: id("a"),
        name: Text::of("v.kdbx"),
        on_stick: Text::of("v.kdbx"),
        sha: Some(sha(b"on stick")),
        sent: Some(sha(&vault_bytes(1))),
        id: faraday_kernel::FileId::minted(1),
        inbox: false,
        beside: Text::new(),
        other: None,
    };
    let sticks = vec![stick("a", false, &[("v.kdbx", 9)])];
    let from_outbox = TestView::device()
        .with_sticks(sticks.clone())
        .with_outbox_named("v.kdbx");
    let from_inbox = TestView::device()
        .with_sticks(sticks)
        .with_inbox_file("v.kdbx", session::FileKind::Vault);
    let mine = TestView::device()
        .with_sticks(vec![stick("a", false, &[("v.kdbx", 9)])])
        .with_inbox_file("v.kdbx", session::FileKind::Vault)
        .with_vaults(Box::new(Knows::of(&[vault_bytes(1)])));
    for (view, inbox, replaces) in [
        (from_outbox, false, true),
        (from_inbox, true, false),
        (mine, true, true),
    ] {
        let ctx = view.ctx();
        let list = if inbox {
            ctx.view.session.inbox()
        } else {
            ctx.view.session.outbox()
        };
        let sent_id = list[0].id;
        let mut state = State::new(None);
        state.names.push_back(NameTaken {
            stick: entry.stick.clone(),
            name: entry.name.clone(),
            on_stick: entry.on_stick.clone(),
            sha: entry.sha,
            sent: entry.sent,
            id: sent_id,
            inbox,
            beside: Text::new(),
            other: None,
        });
        state.sheet = Some(Sheet::NameTaken);
        let press = Press::Overwrite(entry.stick.clone(), sent_id);
        let mut pressed = run(&mut state, &view, Msg::Press(press));
        let take = answered(pressed.changes.remove(0), &vault_bytes(1));
        let mut then = run(&mut state, &view, take);
        let (_, replace, _) = written(then.asks.remove(0)).expect("a write");
        assert_eq!(replace, replaces);
    }
}

/// A vault owner that knows the vault files this session unlocked, made or sealed, each by its
/// SHA-256, and the older copy each was sealed from.
struct Knows {
    open: faraday_keys::vault::OpenVaults,
    mine: Vec<[u8; 32]>,
    /// The hashes of files of another vault this session has seen, named "Other".
    elsewhere: Vec<[u8; 32]>,
}

impl Knows {
    fn of(files: &[Vec<u8>]) -> Knows {
        Knows {
            open: Default::default(),
            mine: files.iter().map(|f| faraday_crypto::sha256(f)).collect(),
            elsewhere: Vec::new(),
        }
    }
}

/// The copy every vault of `Knows` was sealed from.
const OLDER: [u8; 32] = [0xAA; 32];

impl faraday_kernel::vaults::Read for Knows {
    fn open(&self) -> &faraday_keys::vault::OpenVaults {
        &self.open
    }
    fn current(&self) -> Option<faraday_keys::vault::VaultId> {
        None
    }
    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }
    fn made_or_unlocked(&self, sha: &[u8; 32]) -> bool {
        self.mine.contains(sha)
    }
    fn vault_copies(&self, sha: &[u8; 32]) -> Vec<[u8; 32]> {
        let mut out = vec![*sha];
        if self.mine.contains(sha) {
            out.push(OLDER);
        }
        out.sort_unstable();
        out
    }
    fn copy_lists(&self) -> Vec<Vec<[u8; 32]>> {
        vec![self.mine.clone()]
    }
    fn vault_of_copy(&self, sha: &[u8; 32]) -> Option<([u8; 32], Text)> {
        if self.mine.contains(sha) {
            Some(([1; 32], Text::of("Mine")))
        } else if self.elsewhere.contains(sha) {
            Some(([2; 32], Text::of("Other")))
        } else {
            None
        }
    }
}

/// Whether the write of the one Inbox vault `v.kdbx` goes over a file of its name on the stick,
/// with the vault owner `knows` it and the visit's `receipt`.
fn inbox_vault_replaces(knows: bool, receipt: Option<crate::Receipt>) -> bool {
    let plain = TestView::device()
        .with_sticks(vec![stick("a", false, &[("v.kdbx", 9)])])
        .with_inbox_file("v.kdbx", session::FileKind::Vault);
    let seen = if knows {
        vec![vault_bytes(1)]
    } else {
        Vec::new()
    };
    let view = plain.with_vaults(Box::new(Knows::of(&seen)));
    let mut state = State::new(None);
    state.from_inbox.push(Text::of("v.kdbx"));
    state.receipt = receipt;
    let mut pressed = press_on(&mut state, &view, Press::Write);
    let take = answered(pressed.changes.remove(0), &vault_bytes(1));
    let mut then = run(&mut state, &view, take);
    written(then.asks.remove(0))
        .map(|(_, replace, _)| replace)
        .unwrap_or(false)
}

fn receipt_of(by_flow: bool, failed: Option<crate::Why>) -> crate::Receipt {
    crate::Receipt {
        ticket: Some(1),
        stick: id("s"),
        label: Text::of("a"),
        at: None,
        files: vec![crate::Receipted {
            name: Text::of("v.kdbx"),
            sha: Some(sha(&vault_bytes(1))),
            failed,
        }],
        by_flow,
    }
}

/// Invariant: A vault from Files is asked to go over the same vault on the stick only when the vault owner has seen its hash (this session made, unlocked or sealed it) or the last write of the visit put these bytes on a stick; a take-away's write, a failed one and any other copy are not.
/// Regression: A vault copied from Files never replaced the vault on the stick, so a vault the person had just unlocked and changed was written beside the old one.
/// Owner: app
#[test]
fn a_vault_from_files_replaces_only_one_this_session_has() {
    assert!(!inbox_vault_replaces(false, None));
    assert!(inbox_vault_replaces(true, None));
    assert!(inbox_vault_replaces(false, Some(receipt_of(false, None))));
    assert!(!inbox_vault_replaces(false, Some(receipt_of(true, None))));
    assert!(!inbox_vault_replaces(
        false,
        Some(receipt_of(false, Some(crate::Why::Gone)))
    ));
}

/// Invariant: A vault whose name is taken is sent again from the box and by the handle it was first sent from, so a vault of the same name in the other box is never the one written, and a file that has gone is given up.
/// Regression: The name-taken answer looked the file up by name, Outbox first, and wrote the session's edited vault when the person had ticked the older copy in the Inbox.
/// Owner: app
#[test]
fn the_name_taken_resend_is_the_file_that_was_sent() {
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &[("v.kdbx", 9)])])
        .with_outbox_named("v.kdbx")
        .with_inbox_file("v.kdbx", session::FileKind::Vault);
    let (out_id, in_id) = {
        let ctx = view.ctx();
        (
            ctx.view.session.outbox()[0].id,
            ctx.view.session.inbox()[0].id,
        )
    };
    for (file, inbox) in [(in_id, true), (out_id, false)] {
        let mut state = State::new(None);
        state.sending.push(Sending {
            ask: ask(1, "a", "v.kdbx"),
            id: file,
            by_flow: false,
            inbox,
            sha: sha(b"bytes"),
            size: 5,
            vault: true,
            secret: false,
        });
        let taken = Msg::Wrote {
            sent: Sent {
                ask: ask(1, "a", "v.kdbx"),
                file,
            },
            how: Wrote::Taken {
                on_stick: Text::of("v.kdbx"),
                sha: Some(sha(b"on stick")),
            },
        };
        let _ = run(&mut state, &view, taken);
        assert_eq!(state.sheet, Some(Sheet::NameTaken));
        let press = Press::Beside(id("a"), file);
        let mut pressed = run(&mut state, &view, Msg::Press(press));
        let (what, _) = changed(pressed.changes.remove(0));
        let AnyChange::Session(session::Change::TakeFile(take)) = what else {
            panic!("the bytes were not asked for");
        };
        assert_eq!(take.0, file);
    }
    let gone = TestView::device().with_sticks(vec![stick("a", false, &[("v.kdbx", 9)])]);
    let mut state = State::new(None);
    state.names.push_back(NameTaken {
        stick: id("a"),
        name: Text::of("v.kdbx"),
        on_stick: Text::of("v.kdbx"),
        sha: None,
        sent: Some(sha(b"bytes")),
        id: in_id,
        inbox: true,
        beside: Text::new(),
        other: None,
    });
    state.sheet = Some(Sheet::NameTaken);
    let pressed = run(&mut state, &gone, Msg::Press(Press::Beside(id("a"), in_id)));
    assert!(pressed.changes.is_empty());
    assert!(matches!(state.log.as_slice(), [Logged::Given(_)]));
}

/// Invariant: A compare begun before a stick was pulled marks nothing when its bytes arrive after the stick, or another of the same id, is plugged in again.
/// Regression: A compare answered after a pull and a replug marked a file of the same size the same, though the stick's bytes had changed.
/// Owner: app
#[test]
fn a_compare_begun_before_a_pull_marks_nothing_after_it() {
    let with = TestView::device()
        .with_sticks(vec![stick("a", false, &[("n.txt", 5)])])
        .with_outbox_named("n.txt");
    let mut state = State::new(None);
    state.looked = true;
    let _ = facts(&mut state, &with);
    let theirs = sha(b"hello");
    let ticket = state.same_ticket;
    let mut hashed = run(
        &mut state,
        &with,
        Msg::Hashed {
            ask: ask(ticket, "a", "n.txt"),
            sha: Some(theirs),
        },
    );
    let late = answered(hashed.changes.remove(0), b"hello");
    let other = TestView::device().with_sticks(vec![stick("b", false, &[])]);
    let _ = facts(&mut state, &other);
    let _ = facts(&mut state, &with);
    let _ = run(&mut state, &with, late);
    assert!(!known_same(&state, 5, FileId::minted(0)));
}

fn with_vaults(mut s: StickInfo, vaults: &[&str]) -> StickInfo {
    s.vaults = vaults.iter().map(|v| Text::of(v)).collect();
    s
}

/// Invariant: A stick file that is not read in (over the read limit) is never ticked: not on arrival, not by a press on its row, and not by Copy.
/// Regression: A file too large to read was ticked, and Copy asked the disk process for it.
/// Owner: app
#[test]
fn a_file_over_the_read_limit_is_not_ticked_or_copied() {
    let big = faraday_codec::MAX_READ + 1;
    let view =
        TestView::device().with_sticks(vec![stick("a", false, &[("big.bin", big), ("ok.txt", 3)])]);
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    assert_eq!(state.inn, vec![Text::of("ok.txt")]);
    tick(&mut state, &view, 0);
    assert_eq!(state.inn, vec![Text::of("ok.txt")]);
    state.inn.push(Text::of("big.bin"));
    state.inn.retain(|n| n.as_str() != "ok.txt");
    let copy = press_on(&mut state, &view, Press::Copy);
    assert!(copy.asks.is_empty() && state.inn.is_empty());
}

/// Invariant: A vault file over 4 MiB is not read and not ticked, where this computer does not say how much memory it has free; one under it is.
/// Regression: A large vault file was read whole into memory that may not hold it.
/// Owner: app
#[test]
fn a_vault_over_four_mib_is_not_ticked() {
    let view = TestView::device().with_sticks(vec![with_vaults(
        stick(
            "a",
            false,
            &[
                ("big.kdbx", 4 * 1024 * 1024 + 1),
                ("small.kdbx", 4 * 1024 * 1024),
            ],
        ),
        &["big.kdbx", "small.kdbx"],
    )]);
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    assert_eq!(state.inn, vec![Text::of("small.kdbx")]);
}

/// Invariant: A name-taken answer that comes once its stick has been pulled asks nothing: the write is given up and said so.
/// Regression: The name-taken sheet came up for a stick that was no longer in.
/// Owner: app
#[test]
fn a_name_taken_on_a_pulled_stick_asks_nothing() {
    let view = TestView::device().with_outbox_named("v.kdbx");
    let file = view.ctx().view.session.outbox()[0].id;
    let mut state = State::new(None);
    state.sending.push(Sending {
        ask: ask(1, "a", "v.kdbx"),
        id: file,
        by_flow: false,
        inbox: false,
        sha: sha(b"bytes"),
        size: 5,
        vault: true,
        secret: false,
    });
    let taken = Msg::Wrote {
        sent: Sent {
            ask: ask(1, "a", "v.kdbx"),
            file,
        },
        how: Wrote::Taken {
            on_stick: Text::of("v.kdbx"),
            sha: Some(sha(b"on stick")),
        },
    };
    let _ = run(&mut state, &view, taken);
    assert!(state.sheet.is_none() && state.names.is_empty());
    assert!(matches!(state.log.as_slice(), [Logged::Given(_)]));
}

/// Invariant: A name-taken question for a stick that is pulled is given up, and the sheet closes.
/// Regression: The name-taken sheet stood for a stick that was no longer in.
/// Owner: app
#[test]
fn a_pulled_stick_gives_up_its_name_taken_questions() {
    let two = TestView::device().with_sticks(vec![stick("a", false, &[]), stick("b", false, &[])]);
    let mut state = State::new(None);
    let _ = facts(&mut state, &two);
    state.names.push_back(NameTaken {
        stick: id("b"),
        name: Text::of("v.kdbx"),
        on_stick: Text::of("v.kdbx"),
        sha: None,
        sent: None,
        id: faraday_kernel::FileId::minted(1),
        inbox: false,
        beside: Text::new(),
        other: None,
    });
    state.sheet = Some(Sheet::NameTaken);
    let one = TestView::device().with_sticks(vec![stick("a", false, &[])]);
    let _ = facts(&mut state, &one);
    assert!(state.names.is_empty() && state.sheet.is_none());
}

/// Invariant: A secret held unprotected is never ticked to go out by default or by Select all, and a press on an Inbox secret's row ticks nothing.
/// Regression: A visit ticked an unprotected secret by default and Write sent it.
/// Owner: app
#[test]
fn an_unprotected_secret_is_not_ticked_to_go_out() {
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &[])])
        .with_outbox_named("pub.psbt")
        .with_outbox_named("sec.psbt")
        .with_secret_file("sec.psbt");
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    assert_eq!(state.out, vec![Text::of("pub.psbt")]);
    state.out.clear();
    let _ = run(&mut state, &view, Msg::Press(Press::OutAll));
    assert_eq!(state.out, vec![Text::of("pub.psbt")]);
}

/// Invariant: A file held in a backup under way is not ticked to go out, by default, by its row or by Select all; the others are.
/// Regression: The visit ticked a copy the backup flow keeps for its writes, and Write sent it to a stick the flow does not name.
/// Owner: app
#[test]
fn a_file_in_a_backup_is_not_ticked_to_go_out() {
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &[])])
        .with_outbox_named("kept.gpg")
        .with_outbox_named("free.psbt")
        .with_held_files(&["kept.gpg"]);
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    assert_eq!(state.out, vec![Text::of("free.psbt")]);
    tick_out(&mut state, &view, 0);
    assert_eq!(state.out, vec![Text::of("free.psbt")]);
    state.out.clear();
    let _ = run(&mut state, &view, Msg::Press(Press::OutAll));
    assert_eq!(state.out, vec![Text::of("free.psbt")]);
    tick_out(&mut state, &view, 1);
    assert!(state.out.is_empty());
}

/// Invariant: A file held in a backup under way is the same file whatever its letters' case, as FAT names are: held as `KEPT.GPG`, the Outbox's `kept.gpg` is not ticked to go out, and a stick's `Notes.TXT` is not ticked to come in while the Inbox holds `notes.txt`.
/// Regression: The held names and the Inbox were compared letter for letter, so a case twin of a held file was ticked and Write sent a file the backup keeps, or a copy in made a second file the stick already has under the Inbox's name.
/// Owner: app
#[test]
fn a_case_twin_of_a_held_or_kept_file_is_the_same_file_for_the_ticks() {
    let out = TestView::device()
        .with_sticks(vec![stick("a", false, &[])])
        .with_outbox_named("kept.gpg")
        .with_outbox_named("free.psbt")
        .with_held_files(&["KEPT.GPG"]);
    let mut state = State::new(None);
    let _ = facts(&mut state, &out);
    assert_eq!(state.out, vec![Text::of("free.psbt")]);
    state.out.clear();
    let _ = run(&mut state, &out, Msg::Press(Press::OutAll));
    assert_eq!(state.out, vec![Text::of("free.psbt")]);
    let inn = TestView::device()
        .with_sticks(vec![stick(
            "a",
            false,
            &[("Notes.TXT", 5), ("other.txt", 5)],
        )])
        .with_inbox_file("notes.txt", session::FileKind::Other);
    let mut state = State::new(None);
    let _ = facts(&mut state, &inn);
    assert_eq!(state.inn, vec![Text::of("other.txt")]);
}

/// Invariant: With several vault files waiting, the one vault ticked for this stick is chosen among all of them, and where it is held in a backup no vault is ticked (as `main` chose); the held vault is never ticked.
/// Regression: The default ticks chose among the free vaults only, ticking another vault where `main` ticked none, or ticked a held vault.
/// Owner: app
#[test]
fn the_default_vault_is_chosen_among_all_and_a_held_one_leaves_none_ticked() {
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &[])])
        .with_outbox_vault("wallet.fvault")
        .with_outbox_vault("other.fvault")
        .with_held_files(&["wallet.fvault"]);
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    assert!(state.out.is_empty(), "{:?}", state.out);
    let free = TestView::device()
        .with_sticks(vec![stick("a", false, &[])])
        .with_outbox_vault("wallet.fvault")
        .with_outbox_vault("other.fvault");
    let mut state = State::new(None);
    let _ = facts(&mut state, &free);
    assert_eq!(state.out, vec![Text::of("wallet.fvault")]);
}

/// Invariant: A secret file of the Inbox is not ticked to be written out, by its row or by Select all.
/// Regression: An Inbox secret was ticked and written to a stick.
/// Owner: app
#[test]
fn an_inbox_secret_is_not_ticked() {
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &[])])
        .with_inbox_file("sec.txt", session::FileKind::Text)
        .with_inbox_file("pub.txt", session::FileKind::Text)
        .with_secret_file("sec.txt");
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    let inbox = [0, 1].map(|at| view.ctx().view.session.inbox()[at].id);
    let _ = run(&mut state, &view, Msg::Press(Press::Inbox(inbox[0])));
    assert!(state.from_inbox.is_empty());
    let _ = run(&mut state, &view, Msg::Press(Press::Inbox(inbox[1])));
    assert_eq!(state.from_inbox, vec![Text::of("pub.txt")]);
    state.from_inbox.clear();
    let _ = run(&mut state, &view, Msg::Press(Press::OutAll));
    assert_eq!(state.from_inbox, vec![Text::of("pub.txt")]);
}

/// Invariant: A take-away's write through a lock keeps no unprotected secret: only the other ticked files are hashed for the next process.
/// Regression: A secret file waited through a lock to be written by the next process.
/// Owner: app
#[test]
fn a_secret_does_not_wait_through_a_lock() {
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &[])])
        .with_outbox_named("pub.psbt")
        .with_outbox_named("sec.psbt")
        .with_secret_file("sec.psbt")
        .with_unclean();
    let mut state = State::new(None);
    state.out = vec![Text::of("pub.psbt"), Text::of("sec.psbt")];
    let fx = run(
        &mut state,
        &view,
        Msg::TakeWrite(vec![Text::of("pub.psbt"), Text::of("sec.psbt")]),
    );
    assert_eq!(fx.changes.len(), 1);
}

/// Invariant: A kept write names no secret file: one in the Outbox that is held as an unprotected secret now is not written.
/// Regression: The next process wrote a file that had become a secret since it was hashed.
/// Owner: app
#[test]
fn a_kept_write_skips_a_secret_file() {
    let view = TestView::device()
        .with_sticks(vec![stick("s", false, &[])])
        .with_outbox_named("sec.psbt")
        .with_secret_file("sec.psbt");
    let wait = WriteWait {
        stick: Some(Text::of("id:s")),
        label: Text::default(),
        spend: false,
        names: vec![Text::of("sec.psbt")],
        hashes: vec![[1; 32]],
    };
    let mut state = State::new(Some(wait));
    let arrived = facts(&mut state, &view);
    assert!(arrived.changes.is_empty());
}

/// Invariant: A vault is written with its own line: the SHA-256 of itself and of the older copies the vault owner says it was sealed from, so the disk process takes a copy of the same vault on the stick for it; a file that is no vault names none, and a vault from Files that the vault owner does not know names only itself.
/// Regression: The visit sent no copies with a write, so a vault went over its own older copy on the stick under no name but its own and a copy that was not this session's was written beside the one on the stick.
/// Owner: app
#[test]
fn a_vault_is_written_with_the_copies_the_vault_owner_knows() {
    let write = |view: &TestView, name: &str, bytes: &[u8], outbox: bool| {
        let mut state = State::new(None);
        if outbox {
            state.out.push(Text::of(name));
        } else {
            state.from_inbox.push(Text::of(name));
        }
        let mut pressed = press_on(&mut state, view, Press::Write);
        let take = answered(pressed.changes.remove(0), bytes);
        let mut then = run(&mut state, view, take);
        sent_write(then.asks.remove(0)).expect("a write")
    };
    let sticks = vec![stick("a", false, &[])];
    let mine = vault_bytes(1);
    let mut line = vec![faraday_crypto::sha256(&mine), OLDER];
    line.sort_unstable();
    let view = TestView::device()
        .with_sticks(sticks.clone())
        .with_outbox_named("v.kdbx")
        .with_vaults(Box::new(Knows::of(std::slice::from_ref(&mine))));
    assert_eq!(write(&view, "v.kdbx", &mine, true).3, line);
    let view = TestView::device()
        .with_sticks(sticks.clone())
        .with_inbox_file("v.kdbx", session::FileKind::Vault)
        .with_vaults(Box::new(Knows::of(std::slice::from_ref(&mine))));
    let (_, replace, _, copies) = write(&view, "v.kdbx", &mine, false);
    assert!(replace && copies == line);
    // Another vault from Files: this session did not unlock or make it.
    let other = vault_bytes(2);
    let (_, replace, _, copies) = write(&view, "v.kdbx", &other, false);
    assert!(!replace);
    assert_eq!(copies, vec![faraday_crypto::sha256(&other)]);
    // A file that is no vault names no copy.
    let view = TestView::device()
        .with_sticks(sticks)
        .with_outbox_named("a.txt");
    assert!(write(&view, "a.txt", b"plain", true).3.is_empty());
}

/// Invariant: A write of an Outbox vault and an Inbox vault of one name to one stick is two files in flight: each name-taken answer asks about the file it came for, by its handle and box, and neither answer is dropped.
/// Regression: Files in flight were keyed by name, so the second file's send dropped the first's entry and its answer was ignored, or the sheet asked about the other file.
/// Owner: app
#[test]
fn an_outbox_and_an_inbox_file_of_one_name_are_both_answered() {
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &[])])
        .with_outbox_named("v.kdbx")
        .with_inbox_file("v.kdbx", session::FileKind::Vault);
    let (out_id, in_id) = {
        let ctx = view.ctx();
        (
            ctx.view.session.outbox()[0].id,
            ctx.view.session.inbox()[0].id,
        )
    };
    let mut state = State::new(None);
    state.out.push(Text::of("v.kdbx"));
    state.from_inbox.push(Text::of("v.kdbx"));
    let pressed = press_on(&mut state, &view, Press::Write);
    assert_eq!(pressed.changes.len(), 2);
    let mut writes = Vec::new();
    for change in pressed.changes {
        let take = answered(change, &vault_bytes(1));
        let mut then = run(&mut state, &view, take);
        writes.push(then.asks.remove(0));
    }
    let ticket = state.write_ticket;
    for file in [in_id, out_id] {
        let taken = Msg::Wrote {
            sent: Sent {
                ask: ask(ticket, "a", "v.kdbx"),
                file,
            },
            how: Wrote::Taken {
                on_stick: Text::of("v.kdbx"),
                sha: Some(sha(b"on stick")),
            },
        };
        let _ = run(&mut state, &view, taken);
    }
    let asked_about: Vec<(FileId, bool)> = state.names.iter().map(|t| (t.id, t.inbox)).collect();
    assert_eq!(asked_about, vec![(in_id, true), (out_id, false)]);
}

/// Invariant: A file zeroing deleted from the stick shown is no longer ticked to copy, whether the visit or the person ticked it; the same name on another stick stays ticked.
/// Regression: The visit had no message for a deleted file, so Copy went on to read a file that was gone.
/// Owner: app
#[test]
fn a_deleted_file_leaves_the_ticks_of_its_stick_only() {
    let view = TestView::device().with_sticks(vec![
        stick("a", false, &[("x.txt", 1), ("y.txt", 1)]),
        stick("b", false, &[("x.txt", 1)]),
    ]);
    let ticked = |state: &mut State| {
        state.inn = vec![Text::of("x.txt"), Text::of("y.txt")];
        state.inn_own = vec![Text::of("x.txt")];
    };
    let delete = |stick: &str| Msg::Deleted {
        stick: id(stick),
        name: Text::of("x.txt"),
    };
    let mut state = State::new(None);
    ticked(&mut state);
    let _ = run(&mut state, &view, delete("a"));
    assert_eq!(state.inn, vec![Text::of("y.txt")]);
    assert!(state.inn_own.is_empty());

    ticked(&mut state);
    let _ = run(&mut state, &view, delete("b"));
    assert_eq!(state.inn.len(), 2);
    assert_eq!(state.inn_own.len(), 1);
}

/// Invariant: The visit's log draws the last two things done, newest first, a delete as good news and a failed delete or a zeroing stopped by a pulled stick or a failed step as bad, each naming its file or how far it came.
/// Regression: A failed delete or a stopped zeroing was told only as a note and was not in the visit's log.
/// Owner: app
#[test]
fn what_zeroing_said_is_drawn_in_the_visits_log() {
    use faraday_organisms::content::Block;
    use faraday_port::Failure;
    use faraday_port::values::Medium;
    use faraday_present::Present;
    let view = TestView::device().with_sticks(vec![stick("a", false, &[("x.txt", 1)])]);
    let drawn = |lines: Vec<Logged>, says: [(bool, &str); 2]| {
        let mut state = State::new(None);
        for line in lines {
            let _ = run(&mut state, &view, Msg::Said(line));
        }
        view.showing(|v, show| {
            let log = StickVisit::present(&state, v, show).log.0;
            assert_eq!(log.len(), 2);
            for (block, (good, name)) in log.iter().zip(says) {
                let text = match block {
                    Block::Good(c) if good => &c.text,
                    Block::Lost(c) if !good => &c.text,
                    _ => panic!("{name}: good is {good}"),
                };
                assert!(text.as_str().contains(name), "{name}: {}", text.as_str());
            }
        });
    };
    drawn(
        vec![
            Logged::StoppedPulled(40, Medium::Stick),
            Logged::NotDeleted(Text::of("x.txt"), Failure::Gone),
            Logged::Deleted(Text::of("y.txt")),
        ],
        [(true, "y.txt"), (false, "x.txt")],
    );
    drawn(
        vec![
            Logged::StoppedFailed(7, Failure::ReadOnly),
            Logged::StoppedPulled(40, Medium::Stick),
        ],
        [(false, "40"), (false, "7")],
    );
}

/// Invariant: A stick file's ⋮ opens the menu only of the file it was drawn on: once the listing has given its place to another file, that press opens nothing, and a press drawn on the new listing opens that file's menu (F328 point 9).
/// Regression: A ⋮ pressed just as the stick was relisted opened the menu, and its Delete from the stick, of the file now in that place.
/// Owner: app
#[test]
fn a_stale_files_menu_press_opens_nothing() {
    let first = TestView::device().with_sticks(vec![stick("a", false, &[("old.txt", 3)])]);
    let mut state = State::new(None);
    let _ = facts(&mut state, &first);
    let drawn = Press::Menu(id("a"), 0, Text::of("old.txt"));
    let relisted = TestView::device().with_sticks(vec![stick("a", false, &[("new.txt", 3)])]);
    let _ = facts(&mut state, &relisted);
    let _ = run(&mut state, &relisted, Msg::Press(drawn));
    assert!(state.sheet.is_none());
    assert!(state.menu.is_none());
    let _ = run(
        &mut state,
        &relisted,
        Msg::Press(Press::Menu(id("a"), 0, Text::of("new.txt"))),
    );
    assert!(state.sheet == Some(Sheet::File));
}

/// The rename the disk process was asked, if one: the stick, the name before and the name asked.
fn rename_asked(s: Seen<Msg, Out>) -> Option<(StickId, Text, Text)> {
    s.asks.into_iter().find_map(|a| match asked(a).0 {
        PortAsk::Storage(StorageAsk::Rename {
            stick, from, to, ..
        }) => Some((stick, from, to)),
        _ => None,
    })
}

/// Invariant: A stick file's Rename sends the disk process one rename, of the file under the name typed with its extension kept, on the stick the menu was opened on; once that stick no longer lists the file, Rename asks nothing and the popup goes.
/// Regression: A rename was asked of whichever stick was shown, or of a file the listing no longer held.
/// Owner: app
#[test]
fn a_stick_files_rename_asks_only_while_its_stick_lists_it() {
    let view = TestView::device().with_sticks(vec![stick("a", false, &[("note.txt", 4)])]);
    let open = |state: &mut State| {
        let _ = facts(state, &view);
        let _ = run(
            state,
            &view,
            Msg::Press(Press::Menu(id("a"), 0, Text::of("note.txt"))),
        );
        let _ = run(state, &view, Msg::Press(Press::Rename));
        for k in [faraday_port::event::Key::Backspace; 4] {
            let _ = run(state, &view, Msg::Key(k));
        }
        for c in "memo".chars() {
            let _ = run(state, &view, Msg::Key(faraday_port::event::Key::Char(c)));
        }
    };
    let mut state = State::new(None);
    open(&mut state);
    let s = run(&mut state, &view, Msg::Key(faraday_port::event::Key::Enter));
    assert_eq!(
        rename_asked(s),
        Some((id("a"), Text::of("note.txt"), Text::of("memo.txt")))
    );
    assert!(state.sheet.is_none());
    let mut state = State::new(None);
    open(&mut state);
    let gone = TestView::device().with_sticks(vec![stick("a", false, &[("other.txt", 4)])]);
    let _ = facts(&mut state, &gone);
    assert!(state.sheet.is_none(), "the popup goes with its file");
    let s = run(&mut state, &gone, Msg::Press(Press::RenameGo));
    assert_eq!(rename_asked(s), None);
}

/// Invariant: A stick file's Details shows only the hash it asked last: a hash asked for a sheet since closed, coming in while another file's Details is up, is dropped and that sheet still reads as reading.
/// Regression: Each Details sheet counted its tickets from one again, so a late hash of the file whose sheet was closed was shown under the next file's name.
/// Owner: app
#[test]
fn a_late_hash_of_a_closed_details_is_dropped() {
    let view =
        TestView::device().with_sticks(vec![stick("a", false, &[("one.txt", 3), ("two.txt", 3)])]);
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    let details = |state: &mut State, place: u16, name: &str| {
        let _ = run(
            state,
            &view,
            Msg::Press(Press::Menu(id("a"), place, Text::of(name))),
        );
        run(state, &view, Msg::Press(Press::Details))
    };
    let mut first = details(&mut state, 0, "one.txt");
    let hash = first.asks.pop().expect("the hash of one.txt");
    let _ = run(&mut state, &view, Msg::Press(Press::Cancel));
    let _ = details(&mut state, 1, "two.txt");
    let late = faraday_app_test::answer(
        hash,
        faraday_port::Answer::Storage(faraday_port::storage::StorageAnswer::Hashed(Ok(sha(
            b"one",
        )))),
    );
    let _ = run(&mut state, &view, late);
    let d = state.details.as_ref().expect("two.txt's Details");
    assert!(d.name.as_str() == "two.txt" && d.sha.is_none() && d.why.is_none());
}

/// Invariant: A stick file's rename moves the ticks of the file to its new name only when the stick it was asked of is the one shown; with another stick shown, the answer ticks nothing there.
/// Regression: The answer carried no stick in use, so a rename of one stick's file moved the tick of the same name on whichever stick was shown.
/// Owner: app
#[test]
fn a_rename_answer_moves_ticks_only_on_its_own_stick() {
    let view = TestView::device().with_sticks(vec![
        stick("a", false, &[("note.txt", 1), ("memo.txt", 1)]),
        stick("b", false, &[("note.txt", 1), ("memo.txt", 1)]),
    ]);
    let renamed = |stick: &str| Msg::Renamed {
        stick: id(stick),
        from: Text::of("note.txt"),
        to: Text::of("memo.txt"),
        done: Ok(()),
    };
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    state.inn = vec![Text::of("note.txt")];
    state.inn_own = vec![Text::of("note.txt")];
    let _ = run(&mut state, &view, renamed("a"));
    assert_eq!(state.inn, vec![Text::of("memo.txt")], "the tick follows");
    assert_eq!(state.inn_own, vec![Text::of("memo.txt")]);

    state.inn = vec![Text::of("note.txt")];
    state.inn_own = vec![Text::of("note.txt")];
    show(&mut state, &view, 1);
    state.inn = vec![Text::of("note.txt")];
    state.inn_own = vec![Text::of("note.txt")];
    let _ = run(&mut state, &view, renamed("a"));
    assert_eq!(state.inn, vec![Text::of("note.txt")], "B's tick stays");
    assert_eq!(state.inn_own, vec![Text::of("note.txt")]);
}

/// The test view's session with an Outbox of its own: a signed message, which the view's helpers
/// cannot make.
struct Outboxing<'a> {
    inner: &'a dyn session::Read,
    outbox: Vec<session::FileView>,
}

impl session::Read for Outboxing<'_> {
    fn keys(&self) -> &faraday_keys::Keys {
        self.inner.keys()
    }
    fn key(&self, id: faraday_kernel::KeyId) -> Option<session::KeyView<'_>> {
        self.inner.key(id)
    }
    fn wallets(&self) -> &[session::WalletView] {
        self.inner.wallets()
    }
    fn wallet(&self, id: faraday_kernel::WalletId) -> Option<&session::WalletView> {
        self.inner.wallet(id)
    }
    fn waiting(&self) -> &[session::WaitingItem] {
        self.inner.waiting()
    }
    fn inbox(&self) -> &[session::FileView] {
        self.inner.inbox()
    }
    fn outbox(&self) -> &[session::FileView] {
        &self.outbox
    }
    fn seeded(&self) -> bool {
        self.inner.seeded()
    }
    fn edits(&self) -> faraday_kernel::Edits {
        self.inner.edits()
    }
}

/// Invariant: A signed message is not written while its key waits for its backup (Messages names it in the held files), by Write though it was ticked before, by a take-away or through a lock, and a take-away of it alone says why; once it is held no more it is written, and another kind of held file goes with a take-away.
/// Regression: A signed message's file went to the stick before its key's backup was written, so the signature left the computer while the key could still be lost (`main`'s `message_file_waits_now`).
/// Owner: app
#[test]
fn a_held_signed_message_is_not_written() {
    use session::FileKind::{Message, Psbt};
    // How many files Write sends, then a take-away's Write, and whether that one said why not.
    let sent = |kind, held: &[&str], unclean: bool| {
        let base = TestView::device()
            .with_sticks(vec![stick("s", false, &[])])
            .with_held_files(held);
        let view = if unclean { base.with_unclean() } else { base };
        let session = Outboxing {
            inner: view.ctx().view.session,
            outbox: vec![session::FileView {
                id: FileId::minted(1),
                name: Text::of("signed.txt"),
                kind,
                secret: false,
            }],
        };
        let mut cx = view.ctx();
        cx.view.session = &session;
        let send = |msg| {
            let mut state = State::new(None);
            state.out = vec![Text::of("signed.txt")];
            let s = seen(route::<StickVisit>(&mut state, msg, &cx));
            (s.changes.len(), s.notes.len())
        };
        let (write, _) = send(Msg::Press(Press::Write(id("s"))));
        let (taken, why) = send(Msg::TakeWrite(vec![Text::of("signed.txt")]));
        (write, taken, why)
    };
    let held = ["signed.txt"];
    assert_eq!(sent(Message, &held, false), (0, 0, 1));
    assert_eq!(sent(Message, &held, true), (0, 0, 1));
    assert_eq!(sent(Message, &[], false), (1, 1, 0));
    assert_eq!(sent(Psbt, &held, false).1, 1);
}

/// Invariant: A picture holding one part of a transfer in two parts leaves the visit holding a secret on its way, as the camera's scan does, until a lock wipes it.
/// Regression: A part of a transfer read from a stick's picture was not held, so the process counted clean with a part of a secret in it (main bec169c60).
/// Owner: app
#[test]
fn a_part_read_from_a_picture_is_held() {
    use faraday_kernel::AtLock as _;
    let words = b"abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let mut encoder = faraday_codec::ur::Encoder::bytes(words, 60).expect("the encoder");
    let part = encoder.next_part();
    let view = TestView::device().with_sticks(vec![stick("a", false, &[("part.png", 9)])]);
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    let mut pressed = press_on(&mut state, &view, Press::Copy);
    assert!(!state.holds().typed);
    let answer = codes_answered(pressed.asks.remove(0), &[part.as_bytes()]);
    let _ = run(&mut state, &view, answer);
    assert!(state.holds().typed, "the part is not held");
    state.at_lock();
    assert!(!state.holds().typed, "the lock left the part");
}
