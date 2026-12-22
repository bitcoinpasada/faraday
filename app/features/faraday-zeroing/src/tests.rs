//! Deleting files and zeroing a stick, by what a person presses and what the stick answers.

use faraday_app_test::{Seen, TestView, asked, seen};
use faraday_kernel::{FactsChanged, Feature, Notice, route};
use faraday_port::storage::{
    Room, StickId, StickInfo, StickMake, StorageAnswer, StorageAsk, Wiped, Zeroing as Step,
};
use faraday_port::{Answer, Ask, Failure, Text};

use crate::{Kind, Msg, Out, Press, Refusal, Said, State, Why, Zeroing};

type Reply = Box<dyn FnOnce(StorageAnswer) -> Msg>;

fn stick(id: &str, files: &[&str], vaults: &[&str]) -> StickInfo {
    StickInfo {
        id: StickId(Text::of(id)),
        label: Text::of("BACKUP"),
        boot: false,
        serial: Some(7),
        files: files.iter().map(|f| (Text::of(f), 100)).collect(),
        vaults: vaults.iter().map(|v| Text::of(v)).collect(),
        make: StickMake::default(),
    }
}

fn id(s: &str) -> StickId {
    StickId(Text::of(s))
}

fn names(files: &[&str]) -> Vec<Text> {
    files.iter().map(|f| Text::of(f)).collect()
}

fn view() -> TestView {
    TestView::device().with_sticks(vec![stick(
        "usb1",
        &["notes.txt", "wallet.bin", "Old.KDBX", "k.KeyX", "plain.bin"],
        &["wallet.bin"],
    )])
}

fn no_sticks() -> TestView {
    TestView::device().with_sticks(vec![])
}

fn run(state: &mut State, view: &TestView, msg: Msg) -> Seen<Msg, Out> {
    seen(route::<Zeroing>(state, msg, &view.ctx()))
}

fn press(state: &mut State, view: &TestView, p: Press) -> Seen<Msg, Out> {
    run(state, view, Msg::Press(p))
}

fn sticks_changed(state: &mut State, view: &TestView) -> Seen<Msg, Out> {
    seen(Zeroing::notice(
        state,
        &Notice::Facts(FactsChanged::Sticks),
        &view.ctx(),
    ))
}

fn refusal(state: &State, view: &TestView, msg: &Msg) -> Option<Refusal> {
    Zeroing::refuses(state, msg, &view.ctx().view)
}

fn open(state: &mut State, view: &TestView, chosen: &[&str]) -> Seen<Msg, Out> {
    run(
        state,
        view,
        Msg::Open {
            stick: id("usb1"),
            chosen: names(chosen),
        },
    )
}

/// The sheet open on `usb1` with `chosen` ticked, the stick's space not yet answered.
fn opened(view: &TestView, chosen: &[&str]) -> State {
    let mut state = State::new();
    let _ = open(&mut state, view, chosen);
    state
}

/// Each ask a step carried, as the storage ask and the message its answer becomes.
fn storage(s: Seen<Msg, Out>) -> Vec<(StorageAsk, Reply)> {
    s.asks
        .into_iter()
        .filter_map(|ask| {
            let (request, reply) = asked(ask);
            let Ask::Storage(request) = request else {
                return None;
            };
            let reply: Reply = Box::new(move |a| reply(Answer::Storage(a)).0);
            Some((request, reply))
        })
        .collect()
}

/// The one storage ask of a step.
fn only(s: Seen<Msg, Out>) -> (StorageAsk, Reply) {
    let mut asks = storage(s);
    assert_eq!(asks.len(), 1, "one ask");
    asks.remove(0)
}

fn step(next: u32, total: u32, done: bool) -> StorageAnswer {
    StorageAnswer::Zeroing(Ok(Step { next, total, done }))
}

/// Zeroing the whole partition begun, its emptying answered, and the first ZeroFree asked.
fn whole_begun(view: &TestView, passes: u8) -> (State, Reply) {
    let mut state = opened(view, &[]);
    let _ = press(&mut state, view, Press::Whole);
    let _ = press(&mut state, view, Press::Passes(passes));
    let (ask, reply) = only(press(&mut state, view, Press::Held));
    assert!(matches!(ask, StorageAsk::MakeEmpty { .. }));
    let msg = reply(StorageAnswer::Emptied(Ok(())));
    let (ask, reply) = only(run(&mut state, view, msg));
    assert!(matches!(ask, StorageAsk::ZeroFree { from: 2, .. }));
    (state, reply)
}

fn logged(outs: &[Out]) -> Vec<&Said> {
    outs.iter()
        .filter_map(|o| match o {
            Out::Log(said, _) => Some(said),
            _ => None,
        })
        .collect()
}

fn emptied(outs: &[Out]) -> usize {
    outs.iter()
        .filter(|o| matches!(o, Out::Emptied { .. }))
        .count()
}

/// Invariant: A vault, a `.kdbx` or `.keyx` file in any case, a file used as a key file since the last lock, the free space and the whole partition are deleted or zeroed by a hold only: the tap is refused and the hold goes on; a plain file is deleted by the tap.
/// Regression: A tap on Delete wipes a vault or zeroes a whole stick by accident.
/// Owner: app
#[test]
fn a_hold_not_a_tap_deletes_a_vault_a_key_file_and_zeroes() {
    struct Case {
        file: Option<&'static str>,
        what: Option<Press>,
        key_files: &'static [&'static str],
        hold: bool,
    }
    let case = |file, what, key_files, hold| Case {
        file,
        what,
        key_files,
        hold,
    };
    let cases = [
        case(Some("wallet.bin"), None, &[][..], true),
        case(Some("Old.KDBX"), None, &[][..], true),
        case(Some("k.KeyX"), None, &[][..], true),
        case(Some("plain.bin"), None, &[][..], false),
        case(Some("plain.bin"), None, &["plain.bin"][..], true),
        case(None, Some(Press::Free), &[][..], true),
        case(None, Some(Press::Whole), &[][..], true),
    ];
    for Case {
        file,
        what,
        key_files,
        hold,
    } in cases
    {
        let v = view().with_key_files_used(key_files);
        let mut state = opened(&v, &file.into_iter().collect::<Vec<_>>());
        if let Some(what) = what {
            let _ = press(&mut state, &v, what);
        }
        let tap = refusal(&state, &v, &Msg::Press(Press::Go));
        assert_eq!(tap.is_some(), hold, "{file:?} {key_files:?}");
        assert!(matches!(tap, None | Some(Refusal::NeedsHold)));
        assert!(refusal(&state, &v, &Msg::Press(Press::Held)).is_none());
        // The hold is never refused for needing a hold, and the tap goes where it is allowed.
        let go = if hold { Press::Held } else { Press::Go };
        assert!(!press(&mut state, &v, go).asks.is_empty(), "{file:?}");
    }
}

/// Invariant: Nothing the boot import still reads is deleted or zeroed: the tap and the hold on the sheet, and the opening of it on that file, are refused, and the free space is never refused.
/// Regression: A file or a stick is zeroed while the import is reading it.
/// Owner: app
#[test]
fn nothing_the_import_still_reads_is_deleted() {
    let v = view();
    let reading = vec![(id("usb1"), Text::of("NOTES.TXT"))];
    let mut state = opened(&v, &["notes.txt"]);
    let _ = run(&mut state, &v, Msg::Reading(reading));
    assert!(matches!(
        refusal(&state, &v, &Msg::Press(Press::Go)),
        Some(Refusal::BeingImported)
    ));
    assert!(press(&mut state, &v, Press::Go).asks.is_empty());
    assert!(state.ask().is_some(), "the sheet stays");
    let open = Msg::Open {
        stick: id("usb1"),
        chosen: names(&["notes.txt"]),
    };
    assert!(matches!(
        refusal(&state, &v, &open),
        Some(Refusal::BeingImported)
    ));
    // Another file is deleted; the whole partition is refused, the free space is not.
    let _ = press(&mut state, &v, Press::Pick(0));
    let _ = press(&mut state, &v, Press::Pick(4));
    assert!(refusal(&state, &v, &Msg::Press(Press::Go)).is_none());
    let _ = press(&mut state, &v, Press::Whole);
    assert!(matches!(
        refusal(&state, &v, &Msg::Press(Press::Held)),
        Some(Refusal::BeingImported)
    ));
    let _ = press(&mut state, &v, Press::Free);
    assert!(refusal(&state, &v, &Msg::Press(Press::Held)).is_none());
}

/// Invariant: An answer reaches only the sheet or zeroing that asked: a stick's space for a sheet opened since, a file's delete nobody waits for and a zeroing step after the stick was pulled change nothing and tell no one.
/// Regression: A late answer from a closed sheet or a pulled stick starts another step or logs a delete.
/// Owner: app
#[test]
fn a_late_answer_for_another_ask_is_dropped() {
    let v = view();
    let room = |free| StorageAnswer::Space(Ok(Room { free, size: 1000 }));
    let mut state = State::new();
    let (_, first) = only(open(&mut state, &v, &[]));
    let (_, second) = only(open(&mut state, &v, &[]));
    let stale = first(room(10));
    let _ = run(&mut state, &v, stale);
    assert_eq!(state.ask().and_then(|d| d.space), None);
    let fresh = second(room(20));
    let _ = run(&mut state, &v, fresh);
    assert_eq!(state.ask().and_then(|d| d.space), Some((20, 1000)));

    // A delete nobody waits for is not logged, nor told to the other areas.
    let nobody = Msg::Wiped {
        ticket: 99,
        stick: id("usb1"),
        name: Text::of("notes.txt"),
        done: Ok(Wiped::Zeroed),
    };
    assert!(run(&mut state, &v, nobody).outs.is_empty());

    // Zeroing goes on to its next step, the stick is pulled, and the step in flight is dropped.
    let (mut state, reply) = whole_begun(&v, 1);
    let step_one = reply(step(100, 1000, false));
    let (ask, late) = only(run(&mut state, &v, step_one));
    assert!(matches!(ask, StorageAsk::ZeroFree { from: 100, .. }));
    let gone = no_sticks();
    let pulled = sticks_changed(&mut state, &gone);
    assert!(state.zeroing().is_none());
    assert_eq!(logged(&pulled.outs).len(), 1);
    let after = late(step(200, 1000, false));
    let s = run(&mut state, &gone, after);
    assert!(s.asks.is_empty() && s.outs.is_empty());
}

/// Invariant: A whole-stick zeroing that fails or loses its stick before the partition was emptied tells the backup flow its copies on the stick are gone, as one that was emptied does, once, and says how far it got.
/// Regression: The backup flow still counts a copy on a stick whose file tables were wiped.
/// Owner: app
#[test]
fn a_whole_wipe_that_may_have_emptied_the_stick_loses_its_copies() {
    let v = view();
    // The emptying fails.
    let mut state = opened(&v, &[]);
    let _ = press(&mut state, &v, Press::Whole);
    let (_, reply) = only(press(&mut state, &v, Press::Held));
    let failed = reply(StorageAnswer::Emptied(Err(Failure::ReadOnly)));
    let s = run(&mut state, &v, failed);
    assert_eq!(emptied(&s.outs), 1);
    assert!(matches!(logged(&s.outs)[..], [Said::StoppedBy(0, _)]));
    assert!(state.zeroing().is_none());

    // The stick is pulled before the emptying answers.
    let mut state = opened(&v, &[]);
    let _ = press(&mut state, &v, Press::Whole);
    let _ = only(press(&mut state, &v, Press::Held));
    let s = sticks_changed(&mut state, &no_sticks());
    assert_eq!(emptied(&s.outs), 1);

    // Emptied, then pulled: the copies were told gone once, at the emptying.
    let mut state = opened(&v, &[]);
    let _ = press(&mut state, &v, Press::Whole);
    let (_, reply) = only(press(&mut state, &v, Press::Held));
    let msg = reply(StorageAnswer::Emptied(Ok(())));
    let s = run(&mut state, &v, msg);
    assert_eq!(emptied(&s.outs), 1);
    let s = sticks_changed(&mut state, &no_sticks());
    assert_eq!(emptied(&s.outs), 0);
    assert_eq!(logged(&s.outs).len(), 1);
}

/// Invariant: Stop ends zeroing after the step in flight, saying how far it got over every pass, and asks for no further step.
/// Regression: Stop does nothing and the stick is zeroed to its end, or a stop in the second of two passes says how far that pass alone got.
/// Owner: app
#[test]
fn stop_ends_zeroing_after_the_step_in_flight() {
    let v = view();
    for (passes, percent) in [(1, 50), (2, 75)] {
        let (mut state, mut reply) = whole_begun(&v, passes);
        if passes == 2 {
            let msg = reply(step(1002, 1000, true));
            (_, reply) = only(run(&mut state, &v, msg));
        }
        assert!(press(&mut state, &v, Press::Stop).asks.is_empty());
        let msg = reply(step(502, 1000, false));
        let s = run(&mut state, &v, msg);
        assert!(s.asks.is_empty());
        assert!(matches!(logged(&s.outs)[..], [Said::Stopped(p)] if *p == percent));
        assert!(state.zeroing().is_none());
    }
}

/// Invariant: Stop pressed while the partition is being emptied ends the zeroing when the emptying answers, saying 0%, with the emptied stick told once and no zeroing step asked.
/// Regression: One full zeroing step is asked and written after Stop, and only its answer ends the zeroing.
/// Owner: app
#[test]
fn stop_before_the_emptying_answers_ends_there() {
    let v = view();
    let mut state = opened(&v, &[]);
    let _ = press(&mut state, &v, Press::Whole);
    let (ask, reply) = only(press(&mut state, &v, Press::Held));
    assert!(matches!(ask, StorageAsk::MakeEmpty { .. }));
    assert!(press(&mut state, &v, Press::Stop).asks.is_empty());
    let msg = reply(StorageAnswer::Emptied(Ok(())));
    let s = run(&mut state, &v, msg);
    assert!(s.asks.is_empty());
    assert_eq!(emptied(&s.outs), 1);
    assert!(matches!(logged(&s.outs)[..], [Said::Stopped(0)]));
    assert!(state.zeroing().is_none());
}

/// Invariant: The whole partition is zeroed once or twice as chosen, never more or fewer; a second pass starts again from the first cluster and the log says the passes.
/// Regression: Two passes is asked for and the stick is zeroed once, or a second pass starts from the wrong cluster.
/// Owner: app
#[test]
fn passes_stay_one_or_two() {
    let v = view();
    let (mut state, reply) = whole_begun(&v, 2);
    let msg = reply(step(1002, 1000, true));
    let (ask, reply) = only(run(&mut state, &v, msg));
    assert!(matches!(ask, StorageAsk::ZeroFree { from: 2, .. }));
    let msg = reply(step(1002, 1000, true));
    let s = run(&mut state, &v, msg);
    assert!(s.asks.is_empty());
    assert!(matches!(logged(&s.outs)[..], [Said::PartitionPasses(_, 2)]));
}

/// Invariant: Zeroing the free space writes over the free space alone, once: the partition is never made empty, and no copy written to the stick is told gone, whether it finishes or its stick is pulled.
/// Regression: The free-space row makes the partition empty, taking every file, or runs the passes chosen for a whole partition, or tells the backup flow its copies are gone.
/// Owner: app
#[test]
fn zeroing_the_free_space_leaves_the_files() {
    let v = view();
    let begun = || {
        let mut state = opened(&v, &[]);
        let _ = press(&mut state, &v, Press::Whole);
        let _ = press(&mut state, &v, Press::Passes(2));
        let _ = press(&mut state, &v, Press::Free);
        let (ask, reply) = only(press(&mut state, &v, Press::Held));
        assert!(matches!(ask, StorageAsk::ZeroFree { from: 2, .. }));
        (state, reply)
    };
    let (mut state, reply) = begun();
    let msg = reply(step(1002, 1000, true));
    let s = run(&mut state, &v, msg);
    assert!(s.asks.is_empty());
    assert_eq!(emptied(&s.outs), 0);
    assert!(matches!(logged(&s.outs)[..], [Said::FreeZeroed(_)]));

    let (mut state, _) = begun();
    let s = sticks_changed(&mut state, &no_sticks());
    assert_eq!(emptied(&s.outs), 0);
    assert!(matches!(logged(&s.outs)[..], [Said::StoppedBy(0, _)]));
}

/// Invariant: Each chosen file is deleted by its own ask; a file that went is told to the areas that kept its name and logged as deleted, a file that did not go is logged with its reason and told to no one.
/// Regression: A file that failed to delete is dropped from the import's list or the backup's copies.
/// Owner: app
#[test]
fn a_file_that_went_is_told_and_one_that_did_not_is_only_logged() {
    let v = view();
    let mut state = opened(&v, &["notes.txt", "plain.bin"]);
    let asks = storage(press(&mut state, &v, Press::Go));
    assert_eq!(asks.len(), 2);
    assert!(state.ask().is_none());
    let mut results = vec![
        StorageAnswer::Wiped(Ok(Wiped::NameOnly)),
        StorageAnswer::Wiped(Err(Failure::Gone)),
    ];
    for (ask, reply) in asks {
        assert!(matches!(ask, StorageAsk::Wipe { .. }));
        let msg = reply(results.remove(0));
        let s = run(&mut state, &v, msg);
        match &s.outs[..] {
            [
                Out::Deleted {
                    name,
                    zeroed: false,
                    ..
                },
                Out::Log(Said::NameOnly(_), true),
            ] => assert_eq!(name.as_str(), "notes.txt"),
            [Out::Log(Said::NotDeleted(name, Kind::Gone), false)] => {
                assert_eq!(name.as_str(), "plain.bin");
            }
            other => panic!("unexpected outs: {}", other.len()),
        }
    }
}

/// Invariant: The Delete sheet closes when its stick is taken out, with nothing asked.
/// Regression: A sheet left open on a stick that is gone deletes from the next stick put in.
/// Owner: app
#[test]
fn the_sheet_goes_with_its_stick() {
    let v = view();
    let mut state = opened(&v, &["notes.txt"]);
    let s = sticks_changed(&mut state, &no_sticks());
    assert!(state.ask().is_none() && s.asks.is_empty());
}

/// Invariant: A zeroing step that fails ends the zeroing, asks for no further step, and is logged with how far it got and the failure.
/// Regression: A failed step is asked again, or is logged as stopped with no reason or as finished.
/// Owner: app
#[test]
fn a_failed_step_ends_zeroing_and_says_why() {
    let v = view();
    let (mut state, reply) = whole_begun(&v, 1);
    let msg = reply(StorageAnswer::Zeroing(Err(Failure::ReadOnly)));
    let s = run(&mut state, &v, msg);
    assert!(s.asks.is_empty());
    assert!(matches!(
        logged(&s.outs)[..],
        [Said::StoppedBy(0, Why::Failed(Kind::ReadOnly))]
    ));
    assert!(state.zeroing().is_none());
}
