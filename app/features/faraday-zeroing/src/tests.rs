//! Deleting files and zeroing a stick, by what a person presses and what the stick answers.

use faraday_app_test::{Seen, TestView, asked, seen};
use faraday_kernel::{FactsChanged, Feature, Line, Notice, Worded, route};
use faraday_organisms::content::Block;
use faraday_port::storage::{
    Room, StickId, StickInfo, StickMake, StorageAnswer, StorageAsk, Wiped, Zeroing as Step,
};
use faraday_port::{Answer, Ask, Failure, Text};

use crate::{Kind, Msg, Out, Press, Pulled, Refusal, Said, State, Why, Zeroing};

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
        case(Some("notes.txt"), None, &[][..], false),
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
    let (mut state, _) = whole_begun(&v, 1);
    let s = sticks_changed(&mut state, &no_sticks());
    assert_eq!(emptied(&s.outs), 0);
    assert_eq!(logged(&s.outs).len(), 1);
}

/// Invariant: Stop ends zeroing after the step in flight, saying how far it got, and asks for no further step.
/// Regression: Stop does nothing and the stick is zeroed to its end.
/// Owner: app
#[test]
fn stop_ends_zeroing_after_the_step_in_flight() {
    let v = view();
    let (mut state, reply) = whole_begun(&v, 1);
    assert!(press(&mut state, &v, Press::Stop).asks.is_empty());
    assert!(state.zeroing().is_some_and(|z| z.stop));
    let msg = reply(step(502, 1000, false));
    let s = run(&mut state, &v, msg);
    assert!(s.asks.is_empty());
    assert!(matches!(logged(&s.outs)[..], [Said::Stopped(50)]));
    assert!(state.zeroing().is_none());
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
            [Out::Log(Said::NotDeleted(name, _), false)] => {
                assert_eq!(name.as_str(), "plain.bin");
            }
            other => panic!("unexpected outs: {}", other.len()),
        }
    }
}

/// Invariant: The Delete sheet closes when its stick is taken out, and Cancel closes it with nothing asked.
/// Regression: A sheet left open on a stick that is gone deletes from the next stick put in.
/// Owner: app
#[test]
fn the_sheet_goes_with_its_stick() {
    let v = view();
    let mut state = opened(&v, &["notes.txt"]);
    let s = sticks_changed(&mut state, &no_sticks());
    assert!(state.ask().is_none() && s.asks.is_empty());
    let mut state = opened(&v, &["notes.txt"]);
    assert!(press(&mut state, &v, Press::Cancel).asks.is_empty());
    assert!(state.ask().is_none());
}

/// Invariant: With a vault chosen the sheet offers the hold and no tap; with a plain file it offers the tap and no hold.
/// Regression: The Delete sheet draws a tap that is refused, or a hold nobody can reach.
/// Owner: app
#[test]
fn the_sheet_draws_a_hold_for_a_vault_and_a_tap_for_a_plain_file() {
    let v = view();
    let drawn = |chosen: &[&str]| {
        let state = opened(&v, chosen);
        v.showing(|view, show| {
            let model = <Zeroing as faraday_present::Present>::present(&state, view, show);
            let dialog = model.sheet.expect("the sheet is up");
            let hold = dialog
                .sheet
                .body
                .0
                .iter()
                .any(|b| matches!(b, Block::Hold(_)));
            (hold, dialog.sheet.foot.items.len() == 2)
        })
    };
    assert_eq!(drawn(&["wallet.bin"]), (true, false));
    assert_eq!(drawn(&["notes.txt"]), (false, true));
}

/// The words a line is drawn with.
fn worded(v: &TestView, line: &impl Worded) -> String {
    v.showing(|_, show| match line.words(show) {
        Line::Fixed(t) => t.to_string(),
        Line::Filled(t) => t.as_str().to_string(),
    })
}

/// Invariant: A file that failed to delete and a zeroing step that failed are logged with the failure that caused them, and are drawn with the kernel's own words for that failure, different for each.
/// Regression: A failed delete or zeroing step is logged with no reason, or with another failure's words.
/// Owner: app
#[test]
fn a_failed_delete_and_a_failed_step_say_why() {
    let v = view();
    let mut state = opened(&v, &["plain.bin"]);
    let (ask, reply) = only(press(&mut state, &v, Press::Go));
    assert!(matches!(ask, StorageAsk::Wipe { .. }));
    let msg = reply(StorageAnswer::Wiped(Err(Failure::Gone)));
    let s = run(&mut state, &v, msg);
    let [deleted] = logged(&s.outs)[..] else {
        panic!("one line logged");
    };
    assert!(matches!(deleted, Said::NotDeleted(n, Kind::Gone) if n.as_str() == "plain.bin"));
    let deleted_words = worded(&v, deleted);
    assert!(deleted_words.contains(&worded(&v, &Failure::Gone)));

    let (mut state, reply) = whole_begun(&v, 1);
    let msg = reply(StorageAnswer::Zeroing(Err(Failure::ReadOnly)));
    let s = run(&mut state, &v, msg);
    let [stopped] = logged(&s.outs)[..] else {
        panic!("one line logged");
    };
    assert!(matches!(
        stopped,
        Said::StoppedBy(0, Why::Failed(Kind::ReadOnly))
    ));
    let stopped_words = worded(&v, stopped);
    assert!(stopped_words.contains(&worded(&v, &Failure::ReadOnly)));
    assert_ne!(worded(&v, &Failure::Gone), worded(&v, &Failure::ReadOnly));
    assert!(state.zeroing().is_none());
}

/// Invariant: The line the visit's log keeps (made when it was said) is the line drawn for the same thing, for every line zeroing says and every failure it names.
/// Regression: The log line was worded apart from the drawn one, so a failure's reason in the visit's log read otherwise than the kernel's words for it.
/// Owner: app
#[test]
fn the_logged_line_is_the_drawn_line() {
    let v = view();
    let n = || Text::of("a.txt");
    let kinds = || {
        vec![
            Kind::Unsupported,
            Kind::Unavailable,
            Kind::Busy,
            Kind::Silent,
            Kind::Gone,
            Kind::TooLarge,
            Kind::NoRoom,
            Kind::ReadOnly,
            Kind::NotFat,
            Kind::Malformed,
            Kind::Empty,
            Kind::Declined,
            Kind::Adapter,
            Kind::LeftBehind(Text::of("left.txt")),
            Kind::Os(5),
        ]
    };
    let mut lines = vec![
        Said::Deleted(n()),
        Said::NameOnly(n()),
        Said::FreeZeroed(n()),
        Said::PartitionZeroed(n()),
        Said::PartitionPasses(n(), 2),
        Said::Stopped(40),
        Said::StoppedBy(7, Why::Pulled(Pulled::Stick)),
        Said::StoppedBy(7, Why::Pulled(Pulled::SdCard)),
    ];
    for kind in kinds() {
        lines.push(Said::NotDeleted(n(), kind));
    }
    for kind in kinds() {
        lines.push(Said::StoppedBy(7, Why::Failed(kind)));
    }
    for line in &lines {
        assert_eq!(line.line().as_str(), worded(&v, line));
    }
}
