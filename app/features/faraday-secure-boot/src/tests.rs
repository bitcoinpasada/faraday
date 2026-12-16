//! Making Secure Boot keys, the enrolment files, signing a release's boot program and checking
//! an image: what the feature asks the owners for, what it refuses and what the person is shown.

use std::sync::LazyLock;

use faraday_app_test::{Seen, TestView, changed, hits_of, holds_of, seen, with_show, work};
use faraday_kernel::session::{self, Change as SessionChange, FileKind, NoRandomness};
use faraday_kernel::shared::Changed;
use faraday_kernel::shared::{AnyChange, Done};
use faraday_kernel::vaults::{self, Changed as VaultsChanged};
use faraday_kernel::{
    AtLock, Carried, ChangeReply, Ctx, Edits, Feature, FileId, Holds, Worded, route,
};
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_present::{Page as _, Present};
use faraday_sb::Check;

use crate::{Built, Judged, MakeRefusal, Msg, Out, Page, Press, Said, SecureBoot, State, Subject};

const EFI: &[u8] = include_bytes!("../../../../tools/vectors/release-sums/BOOTX64.EFI");
const SUMS: &[u8] = include_bytes!("../../../../tools/vectors/release-sums/SHA256SUMS");
const ASC: &[u8] = include_bytes!("../../../../tools/vectors/release-sums/SHA256SUMS.asc");
const ASC_OTHER: &[u8] =
    include_bytes!("../../../../tools/vectors/release-sums/SHA256SUMS.other.asc");

/// The Inbox's files by their place: `with_inbox_file` mints `FileId::minted(100 + n)`.
fn image() -> FileId {
    FileId::minted(100)
}
fn sums_file() -> FileId {
    FileId::minted(101)
}
fn asc_file() -> FileId {
    FileId::minted(102)
}

/// The clock the person set: the time is asked, and known.
fn at(view: &TestView) -> Ctx<'_> {
    at_running(view, "0.9.0")
}

/// The same, with the Faraday of this version running.
fn at_running<'a>(view: &'a TestView, version: &'static str) -> Ctx<'a> {
    let settings: &'static faraday_kernel::settings::Settings =
        Box::leak(Box::new(faraday_kernel::settings::Settings {
            version,
            ..Default::default()
        }));
    let mut cx = view.ctx();
    cx.view.clock.set = true;
    cx.view.settings = settings;
    cx
}

fn started() -> State {
    <SecureBoot as Feature>::start(&mut Carried::empty(), &TestView::device().ctx()).0
}

fn step(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Seen<Msg, Out> {
    seen(route::<SecureBoot>(state, msg, cx))
}

fn press(state: &mut State, p: Press, cx: &Ctx<'_>) -> Seen<Msg, Out> {
    assert!(
        drawn(state, cx).contains(&p),
        "the sheet draws no such control"
    );
    step(state, p.into(), cx)
}

/// Every press the sheet on show draws.
fn drawn(state: &State, cx: &Ctx<'_>) -> Vec<Press> {
    with_show(|show| {
        let model = SecureBoot::present(state, &cx.view, show);
        hits_of((800, 2000), |ui| SecureBoot::draw(&model, ui))
            .into_iter()
            .map(|hit| hit.press)
            .collect()
    })
}

/// The first change an update asked of the session owner, and how it is answered.
fn next(fx: &mut Seen<Msg, Out>) -> (SessionChange, ChangeReply<Msg>) {
    let (any, reply) = changed(fx.changes.remove(0));
    let AnyChange::Session(change) = any else {
        panic!("a change for the session")
    };
    (change, reply)
}

/// The message a change's answer makes.
fn answered(reply: ChangeReply<Msg>, done: session::Done) -> Msg {
    reply(Done::Session(done)).0
}

fn bytes(b: &[u8]) -> Bytes {
    Bytes::new(b.to_vec())
}

/// The keys of one owner, made through the feature as the backup flow asks.
static MADE: LazyLock<Built> = LazyLock::new(|| {
    let view = TestView::device();
    let cx = at(&view);
    let mut state = started();
    match make(&mut state, &cx, 1, "  Test owner ", Some(&[0x5a; 64])) {
        Ok(built) => built,
        Err(e) => panic!("keys made: {e:?}"),
    }
});

/// A Make asked and answered with `drawn`, through the draw, the job and its answer.
fn make(
    state: &mut State,
    cx: &Ctx<'_>,
    by: u32,
    owner: &str,
    drawn: Option<&[u8]>,
) -> Result<Built, MakeRefusal> {
    let mut fx = step(
        state,
        Msg::Make {
            by: tk(by),
            owner: Text::of(owner),
        },
        cx,
    );
    let (change, reply) = next(&mut fx);
    let SessionChange::Draw(d) = change else {
        panic!("a draw")
    };
    assert_eq!(d.n, 64);
    let done = match drawn {
        Some(b) => Ok(bytes(b)),
        None => Err(NoRandomness::System),
    };
    let mut fx = step(state, answered(reply, session::Done::Draw(done)), cx);
    let made = match fx.jobs.pop() {
        Some(job) => {
            let (_, msg) = work(job);
            step(state, msg, cx)
        }
        None => fx,
    };
    let Some(Out::Made(back, made)) = made.outs.into_iter().next() else {
        panic!("the keys' answer")
    };
    assert!(back == tk(by));
    *made
}

/// The backup flow's `n`th mark for an ask, as its `Waiting` gives it.
fn tk(n: u32) -> faraday_kernel::Ticket {
    let mut wait = faraday_kernel::Waiting::default();
    let mut t = wait.begin();
    for _ in 1..n {
        t = wait.begin();
    }
    t
}

struct Shelf(OpenVaults, VaultId);

impl vaults::Read for Shelf {
    fn open(&self) -> &OpenVaults {
        &self.0
    }
    fn current(&self) -> Option<VaultId> {
        Some(self.1)
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

/// An open vault holding the made keys, and the subject that names them.
fn shelf() -> (Shelf, Subject) {
    let (mut store, id) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
    store.insert(id, &MADE.record).expect("kept");
    let owner: [u8; 16] = MADE.subject.clone().try_into().expect("a GUID");
    (Shelf(store, id), Subject { vault: id, owner })
}

/// The device with the keys in an open vault and the release's files in the Inbox.
fn device(files: &[(&str, FileKind)]) -> (TestView, Subject) {
    let (shelf, subject) = shelf();
    let mut view = TestView::device();
    for (name, kind) in files {
        view = view.with_inbox_file(name, *kind);
    }
    // The vaults after the files: a builder of the session rebuilds the vaults' reads.
    (view.with_vaults(Box::new(shelf)), subject)
}

const RELEASE: [(&str, FileKind); 3] = [
    ("BOOTX64.EFI", FileKind::EfiImage),
    ("SHA256SUMS", FileKind::Other),
    ("SHA256SUMS.asc", FileKind::Other),
];

/// The sheet up over the keys.
fn opened(cx: &Ctx<'_>, subject: &Subject, waits: bool) -> State {
    let mut state = started();
    // Keys that wait were made in a backup flow and written to none of their places.
    let backup = waits.then_some(crate::Backup {
        written: 0,
        places: 1,
        all: false,
    });
    let _ = step(&mut state, Msg::Open(subject.clone(), backup), cx);
    assert!(state.up());
    state
}

/// What an inbox file holds, by its place.
fn file(id: FileId) -> &'static [u8] {
    if id == image() {
        EFI
    } else if id == sums_file() {
        SUMS
    } else {
        panic!("no such file")
    }
}

/// Answers every taking of a Pick or a Sign with the files of the release, whichever is asked.
fn give_files(
    state: &mut State,
    cx: &Ctx<'_>,
    mut fx: Seen<Msg, Out>,
    asc: &'static [u8],
) -> Seen<Msg, Out> {
    let mut last = seen(faraday_kernel::Effects::none());
    while !fx.changes.is_empty() {
        let (change, reply) = next(&mut fx);
        let SessionChange::TakeFile(take) = change else {
            panic!("a file taken")
        };
        let body = if take.0 == asc_file() {
            asc
        } else {
            file(take.0)
        };
        let msg = answered(reply, session::Done::TakeFile(Ok(bytes(body))));
        last = step(state, msg, cx);
    }
    last
}

/// Invariant: Making keys does not draw until the time is asked: with the clock not set by the person, Set the time opens and the flow is told no keys were made.
/// Regression: Make drew and made keys with a clock the person never confirmed, so a certificate was dated from a guess (no `checked` read before the draw).
/// Owner: app
#[test]
fn making_keys_asks_for_the_time_before_it_draws() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started();
    let fx = step(
        &mut state,
        Msg::Make {
            by: tk(4),
            owner: Text::of("Ann"),
        },
        &cx,
    );
    assert!(fx.changes.is_empty());
    assert!(matches!(fx.outs[0], Out::SetTime));
    let Out::Made(by, made) = &fx.outs[1] else {
        panic!("the flow is told")
    };
    assert!(*by == tk(4));
    assert!(matches!(**made, Err(MakeRefusal::TimeAsked)));
}

/// Invariant: Practice makes no Secure Boot key: Make is refused there.
/// Regression: Make was offered in Practice, where a key made could be taken away (no Practice refusal on Make).
/// Owner: app
#[test]
fn practice_refuses_making_keys() {
    let view = TestView::demo();
    let state = started();
    let msg = Msg::Make {
        by: tk(1),
        owner: Text::of("Ann"),
    };
    let mut state = state;
    let fx = step(&mut state, msg, &view.ctx());
    assert_eq!(fx.refused.len(), 1);
    assert!(fx.changes.is_empty() && fx.outs.is_empty());
}

/// Invariant: Keys are made only from the system's randomness: a failed draw makes none and the flow is told so.
/// Regression: A failed draw went on with a zero seed, so keys were made from nothing (the draw's error ignored).
/// Owner: app
#[test]
fn keys_are_not_made_without_randomness() {
    let view = TestView::device();
    let cx = at(&view);
    let mut state = started();
    let made = make(&mut state, &cx, 2, "Ann", None);
    assert!(matches!(made, Err(MakeRefusal::NoRandomness)));
    // The failed draw leaves the sheet ready for the next Make.
    assert!(make(&mut state, &cx, 3, "Ann", Some(&[1; 64])).is_ok());
}

/// Invariant: The keys made are the owner's, named as typed with the spaces trimmed, or by the GUID when no name was typed; they come with the nine enrolment files, all public, and the subject is the owner GUID the record holds.
/// Regression: The name kept its spaces, a nameless owner had an empty name, or the files or the subject were not those of the record (the flow's answer built from the wrong parts).
/// Owner: app
#[test]
fn made_keys_come_named_with_their_enrolment_files() {
    let built = &*MADE;
    assert_eq!(built.name.as_str(), "Test owner");
    let guid = crate::guid_text(&built.subject);
    assert_eq!(built.record.view().public(1), Some(&built.subject[..]));
    assert_eq!(guid.as_str().len(), 36);
    let names: Vec<&str> = built.outbox.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "PK.auth", "KEK.auth", "db.auth", "PK.esl", "KEK.esl", "db.esl", "PK.cer", "KEK.cer",
            "db.cer"
        ]
    );
    let view = TestView::device();
    let cx = at(&view);
    let mut state = started();
    let nameless = make(&mut state, &cx, 3, "   ", Some(&[0x5a; 64])).expect("keys");
    assert_eq!(
        nameless.name.as_str(),
        crate::guid_text(&nameless.subject).as_str()
    );
}

/// Invariant: The answer to a draw or to the keys made carries the ask it came for: a late one, or one for another ask, makes no keys and says nothing, and a second Make takes the place of one given up, whose draw then makes none.
/// Regression: Any answer was taken as the one in flight, so a late draw made keys for an owner the person had since replaced (no ticket compared).
/// Owner: app
#[test]
fn a_late_answer_makes_no_keys() {
    let view = TestView::device();
    let cx = at(&view);
    let mut state = started();
    let mut first = step(
        &mut state,
        Msg::Make {
            by: tk(1),
            owner: Text::of("Old"),
        },
        &cx,
    );
    let (_, old) = next(&mut first);
    let mut second = step(
        &mut state,
        Msg::Make {
            by: tk(2),
            owner: Text::of("New"),
        },
        &cx,
    );
    assert!(second.refused.is_empty());
    let (_, new) = next(&mut second);
    let late = step(
        &mut state,
        answered(old, session::Done::Draw(Ok(bytes(&[1; 64])))),
        &cx,
    );
    assert!(late.jobs.is_empty() && late.outs.is_empty());
    let other = step(&mut state, Msg::Drew(99, Ok(bytes(&[1; 64]))), &cx);
    assert!(other.jobs.is_empty() && other.outs.is_empty());
    let on = step(
        &mut state,
        answered(new, session::Done::Draw(Ok(bytes(&[2; 64])))),
        &cx,
    );
    assert_eq!(on.jobs.len(), 1);
    let (_, msg) = work(on.jobs.into_iter().next().expect("job"));
    let Msg::Made(ticket, _) = msg else {
        panic!("made")
    };
    let stale = step(
        &mut state,
        Msg::Made(ticket.wrapping_sub(1), Box::new(Err(MakeRefusal::Clock))),
        &cx,
    );
    assert!(stale.outs.is_empty());
}

/// Invariant: A Make is always answered to the flow that asked: the sheet going down, or its Close, while the draw or the keys are in flight, does not drop the answer.
/// Regression: One slot held the Make and the sheet's asks, and a Close or the page being left cleared it, so the backup flow's Make waited for good.
/// Owner: app
#[test]
fn a_make_is_answered_though_the_sheet_goes_down() {
    for leave in [0, 1] {
        let (view, subject) = device(&[]);
        let cx = at(&view);
        let mut state = opened(&cx, &subject, false);
        let mut fx = step(
            &mut state,
            Msg::Make {
                by: tk(7),
                owner: Text::of("Ann"),
            },
            &cx,
        );
        let (_, reply) = next(&mut fx);
        if leave == 0 {
            let _ = step(&mut state, Msg::Close, &cx);
        } else {
            let _ = <SecureBoot as Feature>::notice(&mut state, &faraday_kernel::Notice::Left, &cx);
        }
        assert!(!state.up());
        let on = step(
            &mut state,
            answered(reply, session::Done::Draw(Ok(bytes(&[4; 64])))),
            &cx,
        );
        let (_, msg) = work(on.jobs.into_iter().next().expect("the keys are made"));
        let _ = <SecureBoot as Feature>::notice(&mut state, &faraday_kernel::Notice::Left, &cx);
        let done = step(&mut state, msg, &cx);
        assert!(matches!(done.outs[..], [Out::Made(t, _)] if t == tk(7)));
    }
}

/// Invariant: A draw's bytes are never kept by the sheet: while keys are being made and while the blinding is drawn, a lock has nothing of the sheet's to wipe.
/// Regression: The seed was kept in the state between the draw and the job, so a lock mid-make left a copy (a `Bytes` field held the draw).
/// Owner: app
#[test]
fn the_sheet_holds_no_secret_while_it_works() {
    let view = TestView::device();
    let cx = at(&view);
    let mut state = started();
    let mut fx = step(
        &mut state,
        Msg::Make {
            by: tk(1),
            owner: Text::of("Ann"),
        },
        &cx,
    );
    let (_, reply) = next(&mut fx);
    let on = step(
        &mut state,
        answered(reply, session::Done::Draw(Ok(bytes(&[3; 64])))),
        &cx,
    );
    assert_eq!(on.jobs.len(), 1);
    assert_eq!(state.holds(), Holds::NONE);
    state.at_lock();
    assert_eq!(state.holds(), Holds::NONE);
}

/// Invariant: Enrolment files and signing wait for the key's backup: a key not yet fully written opens its backup instead, the sheet going down, and nothing is drawn.
/// Regression: The hold wrote enrolment files, or signed, for a key whose only copy was not yet on any stick (no check of the wait).
/// Owner: app
#[test]
fn a_key_that_waits_for_its_backup_opens_the_backup() {
    let (view, subject) = device(&RELEASE);
    let cx = at(&view);
    let mut state = opened(&cx, &subject, true);
    assert!(!drawn(&state, &cx).contains(&Press::Enrol));
    let _ = press(&mut state, Press::Images, &cx);
    let shown = drawn(&state, &cx);
    assert!(shown.contains(&Press::BackUp));
    assert!(!shown.contains(&Press::Pick(image())));
    let fx = press(&mut state, Press::BackUp, &cx);
    assert!(
        fx.changes.is_empty()
            && matches!(fx.outs[..], [Out::BackUp(owner)] if owner == subject.owner)
    );
    // The backup flow's page opens in its place: the sheet does not stay over it.
    assert!(!state.up());
}

/// Invariant: Enrolment asks Set the time first when the person has not set it, and writes nothing.
/// Regression: Enrolment dated its certificates from an unconfirmed clock (no time-asked step before the draw).
/// Owner: app
#[test]
fn enrolment_asks_for_the_time_first() {
    let (view, subject) = device(&[]);
    let cx = view.ctx();
    let mut state = opened(&cx, &subject, false);
    let fx = press(&mut state, Press::Enrol, &cx);
    assert!(fx.changes.is_empty() && matches!(fx.outs[..], [Out::SetTime]));
}

/// The enrolment files of the keys, under the policy chosen.
fn enrolment(own_only: bool) -> Vec<(String, Vec<u8>)> {
    let (view, subject) = device(&[]);
    let cx = at(&view);
    let mut state = opened(&cx, &subject, false);
    let _ = press(&mut state, Press::OwnOnly(own_only), &cx);
    let mut fx = press(&mut state, Press::Enrol, &cx);
    let (change, reply) = next(&mut fx);
    let SessionChange::Draw(d) = change else {
        panic!("a draw")
    };
    assert_eq!(d.n, 32);
    let mut puts = step(
        &mut state,
        answered(reply, session::Done::Draw(Ok(bytes(&[9; 32])))),
        &cx,
    );
    let mut files = Vec::new();
    let mut notes = 0;
    while !puts.changes.is_empty() {
        let (change, reply) = next(&mut puts);
        let SessionChange::PutOutbox(put) = change else {
            panic!("a file put")
        };
        assert_eq!(
            put.admit,
            session::Admit::Public(session::PublicFile::Enrolment)
        );
        files.push((put.name.as_str().to_string(), put.bytes.expose().clone()));
        let msg = answered(reply, session::Done::PutOutbox(Ok(FileId::minted(1))));
        notes += step(&mut state, msg, &cx).notes.len();
        if files.len() < 9 {
            assert_eq!(notes, 0);
        }
    }
    assert_eq!(files.len(), 9);
    assert_eq!(notes, 1);
    files
}

/// Invariant: Hold for enrolment files draws the blinding, puts the nine public files in the Outbox and says so once, after the last is in.
/// Regression: The files were put without the draw, or the toast came after the first (the count not waited for).
/// Owner: app
#[test]
fn the_hold_writes_the_nine_enrolment_files() {
    let files = enrolment(false);
    let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names.len(), 9);
    assert!(names.contains(&"PK.auth") && names.contains(&"db.cer"));
}

/// Invariant: The sheet draws Enrol as a hold, which the runtime sends only when it is held to its end, never on a tap, Enter or Space.
/// Regression: Enrolment files, which can keep a computer whose cards Microsoft's third-party certificate signed from starting, were written on a tap (main 7e51da5a3).
/// Owner: app
#[test]
fn enrolment_files_are_written_only_through_a_hold() {
    let (view, subject) = device(&[]);
    let cx = at(&view);
    let state = opened(&cx, &subject, false);
    let holds = with_show(|show| {
        let model = SecureBoot::present(&state, &cx.view, show);
        holds_of((800, 2000), |ui| SecureBoot::draw(&model, ui))
    });
    assert!(holds.contains(&Press::Enrol));
}

/// Invariant: Own keys only writes the owner's keys alone: its KEK and db lists differ from Windows-compatible's, which add Microsoft's certificates.
/// Regression: The choice was ignored and every enrolment was Windows-compatible (the policy not read from the state).
/// Owner: app
#[test]
fn own_keys_only_changes_the_enrolment_lists() {
    let windows = enrolment(false);
    let own = enrolment(true);
    let list = |files: &[(String, Vec<u8>)], name: &str| {
        files
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, b)| b.len())
            .expect("a file")
    };
    assert!(list(&windows, "db.esl") > list(&own, "db.esl"));
    assert_eq!(list(&windows, "PK.esl"), list(&own, "PK.esl"));
}

/// Invariant: Enrolment is for the keys the sheet names, by their owner GUID, whatever place they are at in the vault and however many other owners' keys it holds.
/// Regression: The record was found by place or by kind alone, so another owner's keys were enrolled (the first Secure Boot record taken).
/// Owner: app
#[test]
fn enrolment_is_for_the_keys_named_not_the_first_in_the_vault() {
    let other = {
        let view = TestView::device();
        let cx = at(&view);
        let mut state = started();
        make(&mut state, &cx, 9, "Other owner", Some(&[0x6b; 64])).expect("keys")
    };
    let (mut store, id) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
    store.insert(id, &other.record).expect("kept");
    store.insert(id, &MADE.record).expect("kept");
    let owner: [u8; 16] = MADE.subject.clone().try_into().expect("a GUID");
    let view = TestView::device().with_vaults(Box::new(Shelf(store, id)));
    let cx = at(&view);
    let mut state = opened(&cx, &Subject { vault: id, owner }, false);
    let mut fx = press(&mut state, Press::Enrol, &cx);
    let (_, reply) = next(&mut fx);
    let mut puts = step(
        &mut state,
        answered(reply, session::Done::Draw(Ok(bytes(&[9; 32])))),
        &cx,
    );
    let mut certificate = None;
    while !puts.changes.is_empty() {
        let (change, _) = next(&mut puts);
        let SessionChange::PutOutbox(put) = change else {
            panic!("a file put")
        };
        if put.name.as_str() == "PK.cer" {
            certificate = Some(put.bytes.expose().clone());
        }
    }
    let pk = |built: &Built| {
        built
            .record
            .view()
            .public(3)
            .expect("PK certificate")
            .to_vec()
    };
    assert_eq!(certificate, Some(pk(&MADE)));
    assert_ne!(pk(&MADE), pk(&other));
}

/// What a Pick of the image and its files gives.
fn picked(files: &[(&str, FileKind)], asc: &'static [u8]) -> Judged {
    picked_by(files, asc, "0.9.0")
}

/// The same, with the Faraday of `running` checking.
fn picked_by(files: &[(&str, FileKind)], asc: &'static [u8], running: &'static str) -> Judged {
    let (view, subject) = device(files);
    let cx = at_running(&view, running);
    let mut state = opened(&cx, &subject, false);
    let _ = press(&mut state, Press::Images, &cx);
    let fx = press(&mut state, Press::Pick(image()), &cx);
    let _ = give_files(&mut state, &cx, fx, asc);
    let (file, judged) = state.picked().expect("the image is judged");
    assert_eq!(*file, image());
    assert_eq!(state.page(), Page::Sign(image()));
    judged.clone()
}

/// Invariant: An image is signable only as a Faraday release's own boot program: with the sums signed by a release key and listing the file it passes; with no sums, other signers' sums or a file that does not read as an image it is refused, each for its own reason.
/// Regression: Any EFI file was offered for signing, or the refusal named the wrong cause (the release check not run, or its answer misread).
/// Owner: app
#[test]
fn an_image_is_signable_only_as_a_releases_boot_program() {
    assert_eq!(picked(&RELEASE, ASC), Judged::Release(Text::of("0.9.0")));
    assert_eq!(picked(&RELEASE[..1], ASC), Judged::NoSums);
    assert_eq!(picked(&RELEASE, ASC_OTHER), Judged::NotSigned);
    let not_image = [("BOOTX64.EFI", FileKind::Other), RELEASE[1], RELEASE[2]];
    assert_eq!(picked(&not_image, ASC), Judged::NotImage);
}

/// Invariant: A boot program of a release older than the Faraday running is refused as older, naming both versions; the release the running Faraday is, or a pre-release build of it, is not refused.
/// Regression: The version compared was not the running one, so a release older than the Faraday checking passed.
/// Owner: app
#[test]
fn a_release_older_than_the_running_faraday_is_refused() {
    assert_eq!(
        picked_by(&RELEASE, ASC, "1.2.0"),
        Judged::Older(Text::of("0.9.0"), Text::of("1.2.0"))
    );
    assert_eq!(
        picked_by(&RELEASE, ASC, "0.9.0-rc1"),
        Judged::Release(Text::of("0.9.0"))
    );
}

/// Invariant: Hold to sign checks the Inbox as it is when held: sums taken away after the image was picked refuse the signing, with no draw.
/// Regression: The hold signed from the check made at the pick (the Inbox not read again at the hold).
/// Owner: app
#[test]
fn the_hold_checks_the_inbox_as_it_is_then() {
    let (view, subject) = device(&RELEASE);
    let cx = at(&view);
    let mut state = opened(&cx, &subject, false);
    let _ = press(&mut state, Press::Images, &cx);
    let fx = press(&mut state, Press::Pick(image()), &cx);
    let _ = give_files(&mut state, &cx, fx, ASC);
    let (bare, _) = device(&RELEASE[..1]);
    let cx = at(&bare);
    let fx = press(&mut state, Press::Sign, &cx);
    let end = give_files(&mut state, &cx, fx, ASC);
    assert!(end.changes.is_empty());
    assert_eq!(end.notes.len(), 1);
}

/// A release's boot program signed: the sheet after, the view and subject it ran over, and what
/// was put in the Outbox.
struct Signed {
    state: State,
    view: TestView,
    subject: Subject,
    bytes: Vec<u8>,
    name: String,
}

/// Signs the release's boot program through the pick, the hold, the draw and the put.
fn signed() -> Signed {
    let (view, subject) = device(&RELEASE);
    let (state, bytes, name) = {
        let cx = at(&view);
        let mut state = opened(&cx, &subject, false);
        let _ = press(&mut state, Press::Images, &cx);
        let fx = press(&mut state, Press::Pick(image()), &cx);
        let _ = give_files(&mut state, &cx, fx, ASC);
        let fx = press(&mut state, Press::Sign, &cx);
        let mut drawn = give_files(&mut state, &cx, fx, ASC);
        let (change, reply) = next(&mut drawn);
        let SessionChange::Draw(d) = change else {
            panic!("a draw")
        };
        assert_eq!(d.n, 32);
        let mut put = step(
            &mut state,
            answered(reply, session::Done::Draw(Ok(bytes(&[7; 32])))),
            &cx,
        );
        let (change, reply) = next(&mut put);
        let SessionChange::PutOutbox(out) = change else {
            panic!("the signed image put")
        };
        assert_eq!(
            out.admit,
            session::Admit::Public(session::PublicFile::EfiImage)
        );
        let done = step(
            &mut state,
            answered(reply, session::Done::PutOutbox(Ok(FileId::minted(5)))),
            &cx,
        );
        assert_eq!(done.notes.len(), 1);
        (
            state,
            out.bytes.expose().clone(),
            out.name.as_str().to_string(),
        )
    };
    Signed {
        state,
        view,
        subject,
        bytes,
        name,
    }
}

/// Invariant: A release's boot program signs under the key's db key and goes to the Outbox under its own name, and the sheet goes back to the keys; the signature checks as this key's.
/// Regression: The signed image was put under another name, the page stayed on the signed image, or the signature was not the db key's.
/// Owner: app
#[test]
fn a_release_boot_program_is_signed_and_put_under_its_own_name() {
    let s = signed();
    assert_eq!(s.name, "BOOTX64.EFI");
    assert_eq!(s.state.page(), Page::Keys);
    assert!(s.state.picked().is_none());
    let db = MADE
        .record
        .view()
        .public(7)
        .expect("db certificate")
        .to_vec();
    assert_eq!(faraday_sb::pe::check(&s.bytes, &db), Ok(Check::Valid));
}

/// Invariant: A blinding draw that is not the answer of the ask in flight signs nothing: only the answer of the signing waiting signs.
/// Regression: Any draw's answer signed with the stage in flight (no ticket compared at the draw), so one hold signed with another ask's blinding.
/// Owner: app
#[test]
fn a_late_draw_signs_nothing() {
    let (view, subject) = device(&RELEASE);
    let cx = at(&view);
    let mut state = opened(&cx, &subject, false);
    let _ = press(&mut state, Press::Images, &cx);
    let fx = press(&mut state, Press::Pick(image()), &cx);
    let _ = give_files(&mut state, &cx, fx, ASC);
    let fx = press(&mut state, Press::Sign, &cx);
    let mut asked = give_files(&mut state, &cx, fx, ASC);
    let (_, reply) = next(&mut asked);
    let late = step(&mut state, Msg::Drew(99, Ok(bytes(&[7; 32]))), &cx);
    assert!(late.changes.is_empty() && late.notes.is_empty());
    let on = step(
        &mut state,
        answered(reply, session::Done::Draw(Ok(bytes(&[8; 32])))),
        &cx,
    );
    assert_eq!(on.changes.len(), 1);
}

/// What a Check of the image in the Inbox says.
fn checked_line(body: &[u8], view: &TestView, subject: &Subject) -> Option<String> {
    let cx = at(view);
    let mut state = opened(&cx, subject, false);
    let _ = press(&mut state, Press::Images, &cx);
    let mut fx = press(&mut state, Press::Check(image()), &cx);
    let (change, reply) = next(&mut fx);
    assert!(matches!(change, SessionChange::TakeFile(_)));
    let done = step(
        &mut state,
        answered(reply, session::Done::TakeFile(Ok(bytes(body)))),
        &cx,
    );
    assert_eq!(done.notes.len(), 1);
    state.checked().map(|t| t.as_str().to_string())
}

/// Invariant: Check names the image and says whether the key's db signed it: signed here, not signed, or signed by another key.
/// Regression: Check said another's result, or said nothing and left the page's line empty (the result's words crossed).
/// Owner: app
#[test]
fn check_says_whether_this_key_signed_the_image() {
    let s = signed();
    let words = &faraday_strings::EN;
    let say = |what: &str| format!("BOOTX64.EFI: {what}");
    assert_eq!(
        checked_line(&s.bytes, &s.view, &s.subject),
        Some(say(words.secureboot_signed_by_vault))
    );
    assert_eq!(
        checked_line(EFI, &s.view, &s.subject),
        Some(say(words.secureboot_not_signed))
    );
}

/// Invariant: The vault that holds the keys closing, or its record going, takes the sheet down.
/// Regression: The sheet stayed over a vault that was closed and signed with keys it could no longer read (no notice of the vault changing).
/// Owner: app
#[test]
fn the_sheet_goes_down_with_its_keys() {
    let (view, subject) = device(&[]);
    let cx = at(&view);
    let mut state = opened(&cx, &subject, false);
    let vault = subject.vault;
    let other = TestView::device();
    let cx_other = at(&other);
    let _ = <SecureBoot as Feature>::notice(
        &mut state,
        &faraday_kernel::Notice::Shared(&Changed::Vaults(VaultsChanged::Edited(vault))),
        &cx_other,
    );
    assert!(!state.up());
    assert!(drawn(&state, &cx_other).is_empty());
}

/// Invariant: The images page lists only the Inbox's EFI images, any case of `.efi`, each with Sign and Check, and names the place files come from when there are none.
/// Regression: Every Inbox file was listed, or an upper-case `.EFI` was left out (the name compared in one case).
/// Owner: app
#[test]
fn the_images_page_lists_efi_images_only() {
    let files = [
        ("notes.txt", FileKind::Message),
        ("Shim.EFI", FileKind::EfiImage),
    ];
    let (view, subject) = device(&files);
    let cx = at(&view);
    let mut state = opened(&cx, &subject, false);
    let _ = press(&mut state, Press::Images, &cx);
    let shown = drawn(&state, &cx);
    assert!(shown.contains(&Press::Pick(FileId::minted(101))));
    assert!(shown.contains(&Press::Check(FileId::minted(101))));
    assert!(!shown.contains(&Press::Pick(FileId::minted(100))));
}

/// Invariant: What the person is told is worded as the strings say, with the medium named as it is: the files wait for the stick, or for the card or stick.
/// Regression: The toast named the stick on a card boot, or had its counts in the wrong places.
/// Owner: app
#[test]
fn what_is_said_names_the_medium() {
    let words = |said: Said| {
        with_show(|show| match said.words(show) {
            faraday_kernel::Line::Fixed(t) => t.to_string(),
            faraday_kernel::Line::Filled(t) => t.to_string(),
        })
    };
    assert_eq!(
        words(Said::Enrolled {
            n: 9,
            medium: faraday_port::values::Medium::Stick
        }),
        "9 enrolment files wait for the stick"
    );
    assert_eq!(
        words(Said::Signed {
            name: Text::of("BOOTX64.EFI"),
            medium: faraday_port::values::Medium::SdCard
        }),
        "BOOTX64.EFI, signed, waits for the card or stick"
    );
}

/// Invariant: No boot program is signed while this Faraday has no release version (empty or `0.0.0`, with or without a build ID): the Sign page says so and the hold draws nothing.
/// Regression: The running version was the crate's own `0.0.0`, which no release is older than, so every past release's boot program signed.
/// Owner: app
#[test]
fn no_boot_program_is_signed_while_the_version_is_unknown() {
    for running in ["", "0.0.0", "0.0.0+test"] {
        assert_eq!(picked_by(&RELEASE, ASC, running), Judged::NoVersion);
    }
    let (view, subject) = device(&RELEASE);
    let cx = at(&view);
    let mut state = opened(&cx, &subject, false);
    let _ = press(&mut state, Press::Images, &cx);
    let fx = press(&mut state, Press::Pick(image()), &cx);
    let _ = give_files(&mut state, &cx, fx, ASC);
    let unknown = at_running(&view, "0.0.0");
    let fx = press(&mut state, Press::Sign, &unknown);
    let end = give_files(&mut state, &unknown, fx, ASC);
    assert!(end.changes.is_empty());
    assert_eq!(end.notes.len(), 1);
}

/// Invariant: Nothing is put in the Outbox for an enrolment or a signing whose blinding draw failed: the person is told there was no randomness.
/// Regression: A failed draw went on with a zero blinding seed, so the enrolment or the signature was made from nothing.
/// Owner: app
#[test]
fn enrolment_and_signing_are_refused_without_randomness() {
    let (view, subject) = device(&RELEASE);
    let cx = at(&view);
    let mut state = opened(&cx, &subject, false);
    let mut fx = press(&mut state, Press::Enrol, &cx);
    let (_, reply) = next(&mut fx);
    let end = step(
        &mut state,
        answered(reply, session::Done::Draw(Err(NoRandomness::System))),
        &cx,
    );
    assert!(end.changes.is_empty());
    assert_eq!(end.notes.len(), 1);

    let _ = press(&mut state, Press::Images, &cx);
    let fx = press(&mut state, Press::Pick(image()), &cx);
    let _ = give_files(&mut state, &cx, fx, ASC);
    let fx = press(&mut state, Press::Sign, &cx);
    let mut drawn = give_files(&mut state, &cx, fx, ASC);
    let (_, reply) = next(&mut drawn);
    let end = step(
        &mut state,
        answered(reply, session::Done::Draw(Err(NoRandomness::System))),
        &cx,
    );
    assert!(end.changes.is_empty());
    assert_eq!(end.notes.len(), 1);
}

/// Invariant: While a signing waits for its draw, Back and Back to the keys are taken and forget the signing, so its late draw signs nothing; a press that would act on the page (Check) stays refused.
/// Regression: Back was refused while an ask waited, so the person could not leave the Sign page until the draw came (rules A25 and A26 take Back and forget).
/// Owner: app
#[test]
fn back_during_a_signing_forgets_it_and_a_check_is_refused() {
    let (view, subject) = device(&RELEASE);
    let cx = at(&view);
    let mut state = opened(&cx, &subject, false);
    let _ = press(&mut state, Press::Images, &cx);
    let fx = press(&mut state, Press::Pick(image()), &cx);
    let _ = give_files(&mut state, &cx, fx, ASC);
    let fx = press(&mut state, Press::Sign, &cx);
    let mut asked = give_files(&mut state, &cx, fx, ASC);
    let (_, reply) = next(&mut asked);
    let refused = step(&mut state, Press::Check(image()).into(), &cx);
    assert_eq!(refused.refused.len(), 1);
    assert!(refused.changes.is_empty() && refused.outs.is_empty());
    assert_eq!(state.page(), Page::Sign(image()));
    let back = press(&mut state, Press::Back, &cx);
    assert!(back.notes.is_empty());
    assert_eq!(state.page(), Page::Images);
    let late = step(
        &mut state,
        answered(reply, session::Done::Draw(Ok(bytes(&[7; 32])))),
        &cx,
    );
    assert!(late.changes.is_empty() && late.outs.is_empty());
}

/// Invariant: A lock that stops answers the backup flow's Make in flight with an error and frees its slot, so the next Make is taken.
/// Regression: Notice::LockStopped was ignored, the dropped job answer left the Make slot set, and every later Make was refused for good.
/// Owner: app
#[test]
fn a_make_is_answered_and_the_next_taken_after_a_lock_stops() {
    let (view, subject) = device(&[]);
    let cx = at(&view);
    let mut state = opened(&cx, &subject, false);
    let mut fx = step(
        &mut state,
        Msg::Make {
            by: tk(3),
            owner: Text::of("Ann"),
        },
        &cx,
    );
    let (_, reply) = next(&mut fx);
    let on = step(
        &mut state,
        answered(reply, session::Done::Draw(Ok(bytes(&[4; 64])))),
        &cx,
    );
    assert_eq!(on.jobs.len(), 1);
    let stopped = seen(<SecureBoot as Feature>::notice(
        &mut state,
        &faraday_kernel::Notice::LockStopped,
        &cx,
    ));
    assert!(matches!(
        stopped.outs[..],
        [Out::Made(t, ref made)] if t == tk(3) && matches!(**made, Err(MakeRefusal::Stopped))
    ));
    let again = step(
        &mut state,
        Msg::Make {
            by: tk(4),
            owner: Text::of("Ann"),
        },
        &cx,
    );
    assert!(again.notes.is_empty() && !again.changes.is_empty());
}
