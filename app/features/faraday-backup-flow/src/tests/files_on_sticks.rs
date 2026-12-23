//! The files a wallet's plan keeps on its sticks (`docs/BACKUP-FLOW.md` §10.2, §17.12): each stick
//! counts as written only with every one of them, and no key is let go before.

use faraday_app_test::{TestView, changed, seen};
use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{self, WaitingItem};
use faraday_kernel::shared::{AnyChange, vaults};
use faraday_kernel::{Carried, FileId, StepFlow as _};
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_plan::{At, KeyForm, Medium, Piece, What, Writing, form};
use faraday_present::wallet_files::{ReadBack, StickFile};
use faraday_strings::EN;
use faraday_testkit::test_seeds;
use faraday_text::Text;

use super::plan_after_lock::{answers, change, past_the_lock, written};
use super::stick_fixture::{Desk, Fixture, sha};
use crate::flow_tests::reading;
use crate::kind::{Kind, Step};
use crate::plan::{PublicOn, Target};
use crate::sticks::{Problem, Sealed, Written};
use crate::{BackupFlow, Handed};

type Holds = (At, Vec<What>);

/// The wallet's sheet, as Public files names it.
const SHEET: &str = "savings-backup.pdf";

/// Seed 2's words file.
const SEED: &str = "savings-9a6a2580-words.txt";

pub(super) fn file(form: KeyForm, seed: usize, piece: Piece, writing: Writing) -> What {
    What::Written(faraday_plan::Written {
        form,
        seed,
        piece,
        writing,
        medium: Medium::File,
    })
}

/// A codex32 string of seed 1 as a text file.
fn string() -> What {
    file(KeyForm::Codex32, 0, Piece::Part(1), Writing::Codex32String)
}

/// Seed 2's words as a text file.
fn words() -> What {
    file(KeyForm::Words, 1, Piece::Whole, Writing::Words)
}

/// Seed 1 and the description in Vault 1, on a stick at Place 1 with `beside` on it; seed 2 on paper
/// at Place 2, with a stick of `files` there where there are any.
pub(super) fn plan(beside: &[What], files: &[What]) -> Vec<Holds> {
    let mut stick = vec![What::VaultStick(0)];
    stick.extend(beside);
    let mut map = vec![
        (At::Place(0), Vec::new()),
        (At::Stick(0, 0), stick),
        (At::Place(1), vec![What::words(1)]),
        (At::Vault(0), vec![What::Seed(0), What::Wallet]),
    ];
    if !files.is_empty() {
        map.push((At::Stick(1, 0), files.to_vec()));
    }
    map
}

/// The slot whose stick the flow says is owed a file.
fn owed(f: &BackupFlow, view: &TestView) -> Vec<usize> {
    let cx = view.ctx();
    (0..f.slots.len())
        .filter(|&k| matches!(f.sends(k, &cx.view), Err(Problem::Owes(_))))
        .collect()
}

/// Invariant: A stick on which the plan keeps a file the flow does not have (a codex32 string, seed words, a passphrase, the description; alone on it or beside a vault) is refused with that file's name when it is put in and confirmed, stays not written, and the key held for the backup is not let go.
/// Regression: Nothing was handed over for such a stick, its empty write counted as written, and with every stick written the key was let go: the codex32 string was on no stick.
/// Owner: app
#[test]
fn a_stick_owed_a_file_is_never_written() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_key(test_seeds()[0])
        .with_held_key();
    let cx = view.ctx();
    let key = cx.view.session.waiting().iter().find_map(|w| match w {
        WaitingItem::Held(id) => cx.view.session.key(*id).map(|k| k.fingerprint),
        WaitingItem::Psbt(_) => None,
    });
    let key = key.expect("a key is held");
    let alone = |w: What| plan(&[], &[w]);
    for (map, slot) in [
        (alone(string()), 1),
        (alone(words()), 1),
        (alone(What::PassphraseFile(1)), 1),
        (alone(What::WalletFile(1)), 1),
        (plan(&[string()], &[]), 0),
    ] {
        let mut f = past_the_lock(|h| {
            h.answers = answers(map);
            h.held = vec![key];
        });
        // Vault 1 as its lock sealed it.
        f.sealing.push(home());
        assert_eq!(owed(&f, &view), [slot]);
        let mut r = reading(slot, "B", &[], None);
        r.checked = true;
        f.live.reading = Some(r);
        let fx = seen(f.confirm_stick(&cx));
        assert!(fx.changes.is_empty() && fx.asks.is_empty(), "nothing asked");
        assert!(f.slots[slot].written.is_none());
        let said = f.live.reading.as_ref().and_then(|r| r.problem.clone());
        assert!(matches!(said, Some(Problem::Owes(Some(_)))));
        // Whatever the sticks say, the key waits.
        for s in &mut f.slots {
            s.written = Some(on_stick(&["home.kdbx"]));
        }
        assert!(!f.all_written() && f.waiting() && f.keeps(key));
        assert!(seen(f.release_written(&f, &cx)).changes.is_empty());
    }
}

/// Vault 1 as its lock sealed it.
pub(super) fn home() -> Sealed {
    Sealed {
        vault: 0,
        name: Text::of("home.kdbx"),
        len: 3,
        sha: [3; 32],
    }
}

/// What a stick was written with.
pub(super) fn on_stick(files: &[&str]) -> Written {
    Written {
        stick: Text::new(),
        label: Text::of("USB"),
        serial: Some(7),
        time: None,
        files: files.iter().map(|n| (Text::of(n), [4; 32])).collect(),
    }
}

/// The flow after another lock.
pub(super) fn locked_again(mut f: BackupFlow) -> BackupFlow {
    let view = TestView::device();
    let mut carried = Carried::empty();
    f.carry(&mut carried);
    BackupFlow::start(&mut carried, &view.ctx()).0
}

/// Invariant: A stick kept over a lock as written counts only with its files: with none, and for a stick the plan keeps a file on that the flow never had, it is to write again.
/// Regression: The carried line alone said a stick was written, so an empty one stayed written after every lock.
/// Owner: app
#[test]
fn a_kept_stick_with_too_few_files_is_not_written() {
    let count = |f: &BackupFlow| {
        f.slots
            .iter()
            .map(|s| s.written.is_some())
            .collect::<Vec<_>>()
    };
    let mut f = past_the_lock(|_| ());
    f.slots[0].written = Some(on_stick(&["home.kdbx"]));
    assert_eq!(count(&locked_again(f)), [true]);
    let f = written(past_the_lock(|_| ()));
    assert_eq!(count(&locked_again(f)), [false], "nothing on it");
    let mut f = past_the_lock(|h| h.answers = answers(plan(&[], &[string()])));
    for s in &mut f.slots {
        s.written = Some(on_stick(&["home.kdbx"]));
    }
    assert_eq!(count(&locked_again(f)), [true, false], "owed a string");
}

/// Invariant: A backup kept over a lock as done, on sticks that hold nothing, comes back at Write, not at Done, and asks for its stick.
/// Regression: The backup stayed done, so nothing told the person that a stick they had put away was empty.
/// Owner: app
#[test]
fn a_backup_done_on_empty_sticks_is_not_done() {
    let mut f = written(past_the_lock(|_| ()));
    f.sealing.push(home());
    f.step = Step::Done;
    let f = locked_again(f);
    assert_eq!(f.step, Step::Write);
    assert_eq!(f.write_slot(), Some(0));
}

/// A backup whose one stick still to write is that of the public files `public`: the flow, that
/// stick's slot and the key it keeps.
fn public_stick_left(public: &[&str]) -> (BackupFlow, usize, Fingerprint) {
    let key = "b2e35a7d".parse().expect("a fingerprint");
    let mut f = past_the_lock(|h| {
        let mut map = plan(&[], &[]);
        map[2].1.push(What::Sheet);
        h.answers = answers(map);
        h.public = handed(public);
        h.held = vec![key];
    });
    f.sealing.push(home());
    f.slots[0].written = Some(on_stick(&["home.kdbx"]));
    let k = f.slots.iter().position(|s| s.target == Target::Public);
    (f, k.expect("the public files' stick"), key)
}

/// Invariant: A stick of two public files pulled while the second is being written, or too full for the second, is not written and the key stays held; the next stick put in is given both files.
/// Regression: The stick counted with the first file alone, or the next one was given only what the first had not taken, so no stick held the backup's files.
/// Owner: app
#[test]
fn a_stick_of_plain_files_stopped_half_way_counts_nothing() {
    const SHARE: &str = "savings-share-1-of-3.pdf";
    for pulled in [true, false] {
        let (mut f, k, key) = public_stick_left(&[SHEET, SHARE]);
        let outbox = || {
            let view = TestView::device().with_outbox_named(SHEET);
            view.with_outbox_named(SHARE)
        };
        let files = || [SHEET, SHARE].map(|n| (n, n.as_bytes().to_vec())).to_vec();
        let mut stick = if pulled {
            Fixture::fat("s1", "USB", &[])
        } else {
            Fixture::one_file_left("s1", "USB")
        };
        let view = outbox().with_sticks(vec![stick.info()]);
        let cx = view.ctx();
        let mut d = Desk {
            stick,
            outbox: files(),
        };
        d.notice(&mut f, &cx);
        let fx = f.confirm_stick(&cx);
        if pulled {
            d.run_to_write(&mut f, fx, &cx, 2);
        } else {
            d.run(&mut f, fx, &cx);
        }
        assert!(d.stick.file(SHEET).is_some(), "the first file is on it");
        assert!(d.stick.writes.len() > 1, "the second was tried");
        assert_eq!(f.running(), pulled);
        // The stick out, the files still in the Outbox.
        let view = outbox();
        d.notice(&mut f, &view.ctx());
        assert_eq!(f.live.problem == Some(Problem::Pulled), pulled);
        assert!(!f.running() && f.slots[k].written.is_none());
        assert!(!f.all_written() && f.keeps(key));

        let mut stick = Fixture::fat("s2", "USB", &[]);
        let view = outbox().with_sticks(vec![stick.info()]);
        let cx = view.ctx();
        let mut d = Desk {
            stick,
            outbox: files(),
        };
        d.notice(&mut f, &cx);
        let fx = f.confirm_stick(&cx);
        d.run(&mut f, fx, &cx);
        for (name, bytes) in files() {
            assert!(d.stick.file(name) == Some(bytes), "{name}");
        }
        assert!(f.all_written() && !f.keeps(key));
    }
}

/// Invariant: A public file that does not read back from its stick leaves the stick not written and the key held; the same file is written to the next stick put in, and only then is every stick written.
/// Regression: The files were never given to the stick, so there was nothing to try again with.
/// Owner: app
#[test]
fn a_file_that_does_not_read_back_is_written_to_the_next_stick() {
    let (mut f, k, key) = public_stick_left(&[SHEET]);
    for flips in [true, false] {
        let mut stick = Fixture::fat(if flips { "s1" } else { "s2" }, "USB", &[]);
        stick.flips = flips;
        let view = TestView::device()
            .with_outbox_named(SHEET)
            .with_sticks(vec![stick.info()]);
        let cx = view.ctx();
        let mut d = Desk {
            stick,
            outbox: vec![(SHEET, SHEET.as_bytes().to_vec())],
        };
        d.notice(&mut f, &cx);
        let fx = f.confirm_stick(&cx);
        d.run(&mut f, fx, &cx);
        assert_eq!(f.slots[k].written.is_none(), flips);
        assert_eq!((f.all_written(), f.keeps(key)), (!flips, flips));
        if !flips {
            assert_eq!(d.stick.file(SHEET).as_deref(), Some(SHEET.as_bytes()));
        }
    }
}

/// The files each stick of the flow is to carry, by its target.
fn carried(f: &BackupFlow) -> Vec<(Target, Vec<&str>)> {
    f.slots
        .iter()
        .filter(|s| !s.files.is_empty())
        .map(|s| (s.target, s.files.iter().map(Text::as_str).collect()))
        .collect()
}

/// Public files as Back up hands them over: each one's bytes are its name, as in the view.
fn handed(all: &[&str]) -> Vec<(Text, [u8; 32])> {
    all.iter()
        .map(|n| (Text::of(n), sha(n.as_bytes())))
        .collect()
}

fn names(all: &[&str]) -> Vec<Text> {
    all.iter().map(|n| Text::of(n)).collect()
}

/// Invariant: The public files go to the one stick the plan names for them (the place's stick that keeps the wallet, the stick of files, or one of their own where the stick of files keeps a seed's words), the seeds' files to the stick of files, and no stick else gets any; each crosses the next lock; a stick whose file left the Outbox is refused with the file's name, and one whose public files were never handed over is owed them.
/// Regression: The handover dropped the names, so the sheets and public files the person made for their stick were written to none, and the stick read written.
/// Owner: app
#[test]
fn each_file_goes_to_the_stick_the_plan_names() {
    let sheet = |mut map: Vec<Holds>| {
        map[2].1.push(What::Sheet);
        map
    };
    let on_files = |holds: Vec<What>| {
        let mut map = plan(&[], &[]);
        map.push((At::Files, holds));
        map
    };
    let view = TestView::device().with_outbox_named(SHEET);
    let cx = view.ctx();
    type Row = (
        Vec<Holds>,
        &'static [&'static str],
        Vec<(Target, Vec<&'static str>)>,
    );
    let rows: [Row; 3] = [
        (
            sheet(plan(&[], &[])),
            &[],
            vec![(Target::Public, vec![SHEET])],
        ),
        (
            on_files(vec![What::Wallet]),
            &[],
            vec![(Target::Files, vec![SHEET])],
        ),
        (
            on_files(vec![What::Wallet, words()]),
            &[SEED],
            vec![(Target::Files, vec![SEED]), (Target::Public, vec![SHEET])],
        ),
    ];
    for (map, seeds, want) in rows {
        let given = |h: &mut Handed, public: &[&str]| {
            h.answers = answers(map.clone());
            h.public = handed(public);
            h.seed_files = names(seeds);
        };
        let f = past_the_lock(|h| given(h, &[SHEET]));
        assert_eq!(carried(&f), want);
        assert_eq!(owed(&f, &view), Vec::<usize>::new());
        let on = |f: &BackupFlow, t: Target| f.slots.iter().position(|s| s.target == t);
        let (public, _) = want.iter().find(|(_, n)| *n == [SHEET]).expect("a stick");
        let k = on(&f, *public).expect("its slot");
        let sends = f.sends(k, &cx.view).unwrap_or_default();
        assert_eq!(sends.len(), 1);
        let gone = TestView::device();
        assert!(matches!(
            f.sends(k, &gone.ctx().view),
            Err(Problem::FileGone(n)) if n.as_str() == SHEET
        ));
        assert_eq!(carried(&locked_again(f)), want);
        // Never handed over: owed.
        let f = past_the_lock(|h| given(h, &[]));
        assert_eq!(owed(&f, &view), [on(&f, *public).expect("its slot")]);
        assert!(!f.all_written());
    }
}

/// Invariant: A stick with nothing to write is refused whatever the flow is for.
/// Regression: An empty write counted the stick as written.
/// Owner: app
#[test]
fn a_stick_with_nothing_to_write_is_refused() {
    let mut f = BackupFlow::new(Kind::Gpg);
    f.made = true;
    f.plan.public = true;
    f.plan.public_on = PublicOn::Own;
    f.sync_slots();
    let k = f.slots.iter().position(|s| s.target == Target::Public);
    let view = TestView::device();
    let sent = f.sends(k.expect("its slot"), &view.ctx().view);
    assert!(matches!(sent, Err(Problem::Nothing)));
}

/// Invariant: Past the lock a change of the plan that puts a file on a stick, a vault's or one of its own, is refused as files that stay as made, and the plan, its sticks and what they carry stay as they were.
/// Regression: Nothing held that a file put on a vault's stick after the lock is refused as paper is: it would be owed for good, and the backup could never end.
/// Owner: app
#[test]
fn no_file_comes_or_goes_with_a_change_past_the_lock() {
    let given = |map: &[Holds]| {
        let mut f = past_the_lock(|h| {
            h.answers = answers(map.to_vec());
            h.public = handed(&[SHEET]);
        });
        f.sealing.push(home());
        written(f)
    };
    for (was, to) in [
        (plan(&[], &[]), plan(&[string()], &[])),
        (plan(&[], &[]), plan(&[], &[words()])),
    ] {
        let mut f = given(&was);
        let kept = (f.plan.clone(), f.slots.clone());
        assert_eq!(change(&mut f, to), [EN.backup_flow_files_after_lock]);
        assert!(f.plan == kept.0 && f.slots == kept.1);
    }
}

/// Invariant: A vault's stick added past the lock leaves the public files on the stick the plan names for them, which stays written, and owes nothing.
/// Regression: What each stick is owed was that of the plan before, so a changed plan's sticks could be owed a file they have, or none though they lack one.
/// Owner: app
#[test]
fn a_change_past_the_lock_keeps_the_public_files_where_they_are() {
    let mut sheet = plan(&[], &[]);
    sheet[2].1.push(What::Sheet);
    let view = TestView::device().with_outbox_named(SHEET);
    let mut f = past_the_lock(|h| {
        h.answers = answers(sheet.clone());
        h.public = handed(&[SHEET]);
    });
    let own = [(Target::Public, vec![SHEET])];
    assert_eq!(carried(&f), own);
    let k = f.slots.iter().position(|s| s.target == Target::Public);
    let k = k.expect("its slot");
    f.slots[k].written = Some(on_stick(&[SHEET]));
    sheet.push((At::Stick(1, 0), vec![What::VaultStick(1)]));
    sheet.push((At::Vault(1), vec![What::Seed(0)]));
    assert!(change(&mut f, sheet).is_empty());
    assert_eq!(carried(&f), own);
    assert_eq!(owed(&f, &view), Vec::<usize>::new());
    let public = f.slots.iter().find(|s| s.target == Target::Public);
    assert!(public.is_some_and(|s| s.written.is_some()));
}

/// Invariant: A change past the lock that moves the stick the plan names for the public files gives them to that stick, and the stick that had them, written, is to write again without them.
/// Regression: The files stayed on the stick Lock and write gave them, which the plan on show no longer names, and the stick it names was written without them.
/// Owner: app
#[test]
fn the_public_files_follow_a_plan_changed_past_the_lock() {
    let mut map = plan(&[], &[]);
    map[0].1 = vec![What::Wallet, What::Sheet];
    map[1] = (At::Stick(1, 0), vec![What::VaultStick(0)]);
    map[2].1.push(What::Wallet);
    let mut f = past_the_lock(|h| {
        h.answers = answers(map.clone());
        h.public = handed(&[SHEET]);
    });
    f.sealing.push(home());
    assert_eq!(carried(&f), [(Target::Place(1), vec![SHEET])]);
    f.slots[0].written = Some(on_stick(&["home.kdbx", SHEET]));
    map.push((At::Stick(0, 0), vec![What::VaultStick(0)]));
    assert!(change(&mut f, map).is_empty());
    assert_eq!(carried(&f), [(Target::Place(0), vec![SHEET])]);
    assert!(f.slots.iter().all(|s| s.written.is_none()));
}

/// A backup on the stick of files alone, which carries seed 2's words, made and at Write.
fn seeds_stick_left() -> (BackupFlow, usize) {
    let mut f = past_the_lock(|h| {
        let mut map = plan(&[], &[]);
        map.push((At::Files, vec![words()]));
        h.answers = answers(map);
        h.seed_files = names(&[SEED]);
        h.held = vec!["9a6a2580".parse().expect("a fingerprint")];
    });
    f.sealing.push(home());
    f.slots[0].written = Some(on_stick(&["home.kdbx"]));
    let k = f.slots.iter().position(|s| s.target == Target::Files);
    (f, k.expect("the stick of files"))
}

/// Invariant: A seed's file goes to its stick only while the Outbox holds it as a secret; once written, what the flow keeps over a lock has no hash of it, and at Done every file the backup wrote, its vault among them, moves to Files, and no other file does.
/// Regression: The words of a seed stayed in the Outbox after the backup was done, so every later lock carried them on, and their hash was kept beside.
/// Owner: app
#[test]
fn a_seeds_file_leaves_nothing_behind() {
    let (mut f, k) = seeds_stick_left();
    let plain = TestView::device().with_outbox_named(SEED);
    let refused = f.sends(k, &plain.ctx().view);
    assert!(matches!(refused, Err(Problem::Replaced(n)) if n.as_str() == SEED));

    let mut stick = Fixture::fat("s1", "USB", &[]);
    let view = TestView::device()
        .with_outbox_named("other.pdf")
        .with_outbox_named("home.kdbx")
        .with_outbox_named(SEED)
        .with_secret_file(SEED)
        .with_sticks(vec![stick.info()]);
    let cx = view.ctx();
    let mut d = Desk {
        stick,
        outbox: vec![(SEED, SEED.as_bytes().to_vec())],
    };
    d.notice(&mut f, &cx);
    let fx = f.confirm_stick(&cx);
    d.run(&mut f, fx, &cx);
    assert_eq!(d.stick.file(SEED).as_deref(), Some(SEED.as_bytes()));
    let wrote = f.slots[k].written.as_ref().map(|w| w.files.clone());
    assert_eq!(wrote, Some(vec![(Text::of(SEED), [0; 32])]));
    assert!(f.all_written());

    let named = |id| {
        let mut out = cx.view.session.outbox().iter();
        out.find(|x| x.id == id).map(|x| x.name.as_str().to_owned())
    };
    let Ok(fx) = f.forward(&cx) else {
        panic!("every stick is written: on to Done");
    };
    assert_eq!(f.step, Step::Done);
    let moved: Vec<_> = (seen(fx).changes.into_iter().map(|c| changed(c).0))
        .map(|c| match c {
            AnyChange::Session(session::Change::ToFiles(session::ToFiles(id))) => named(id),
            _ => None,
        })
        .collect();
    let want = ["home.kdbx", SEED].map(|n| Some(n.to_owned()));
    assert_eq!(moved, want);
}

/// Invariant: A seed's words file gone from the Outbox before the backup is done is not written from a secret file of its name in Files: the stick is refused with the name and the key stays held; moved to Files by the backup itself at Done, it is written again from there.
/// Regression: Any secret file of the name in Files, an old copy that came in from a stick say, was written as the seed's, counted, and the key let go.
/// Owner: app
#[test]
fn a_seeds_file_is_taken_from_files_only_where_the_backup_moved_it() {
    let (mut f, k) = seeds_stick_left();
    let key = "9a6a2580".parse().expect("a fingerprint");
    let files = TestView::device()
        .with_inbox_file(SEED, session::FileKind::Words)
        .with_secret_file(SEED);
    let sent = f.sends(k, &files.ctx().view);
    assert!(matches!(sent, Err(Problem::FileGone(n)) if n.as_str() == SEED));
    assert!(!f.all_written() && f.keeps(key));
    // The one there now is the one the backup moved.
    f.live.moved.push(files.ctx().view.session.inbox()[0].id);
    assert!(f.sends(k, &files.ctx().view).is_ok());
}

/// The vault owner, who knows the Inbox's first vault for an older copy of the Outbox's.
struct Copies(OpenVaults);

impl vaults::Read for Copies {
    fn open(&self) -> &OpenVaults {
        &self.0
    }

    fn current(&self) -> Option<VaultId> {
        None
    }

    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }

    fn same_vault(&self, a: FileId, b: FileId) -> bool {
        (a, b) == (FileId::minted(100), FileId::minted(0))
    }
}

/// Invariant: At Done an older copy in Files of a vault the backup wrote goes, whatever its name, and another vault's file stays.
/// Regression: The older copy stayed in Files beside the new one, to be unlocked by mistake later.
/// Owner: app
#[test]
fn an_older_copy_of_a_written_vault_leaves_files() {
    let (open, _) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
    let (mut f, k) = seeds_stick_left();
    f.slots[k].written = Some(on_stick(&[SEED]));
    let view = TestView::device()
        .with_outbox_vault("home.kdbx")
        .with_inbox_file("before.kdbx", session::FileKind::Vault)
        .with_inbox_file("another.kdbx", session::FileKind::Vault)
        .with_vaults(Box::new(Copies(open)));
    let cx = view.ctx();
    let new = cx.view.session.outbox()[0].id;
    let old = cx.view.session.inbox()[0].id;
    assert!(cx.view.vaults.same_vault(old, new));
    let Ok(fx) = f.forward(&cx) else {
        panic!("every stick is written: on to Done");
    };
    let mut changes = seen(fx).changes.into_iter().map(|c| changed(c).0);
    assert!(matches!(
        changes.next(),
        Some(AnyChange::Session(session::Change::RemoveFile(session::RemoveFile(id)))) if id == old
    ));
    assert!(matches!(
        changes.next(),
        Some(AnyChange::Session(session::Change::ToFiles(session::ToFiles(id)))) if id == new
    ));
    assert!(changes.next().is_none());
}

/// Invariant: A public file put after the lock under the name of one handed over, with other bytes, is not written: the stick is refused with its name, over a later lock too, until this wallet's own Public files makes the file again; another wallet's making of one changes nothing.
/// Regression: The name alone was asked, so another wallet's sheet, or shares with other keys left off, were written and the stick counted.
/// Owner: app
#[test]
fn another_file_under_the_name_is_not_written() {
    let (mut f, k, key) = public_stick_left(&[SHEET]);
    let view = TestView::device().with_outbox_named(SHEET);
    let made = |f: &mut BackupFlow, checksum: &str, sha| {
        f.public_made(checksum, &Text::of(SHEET), sha);
    };
    let now = sha(SHEET.as_bytes());
    // The plan's file is another than the one in the Outbox now.
    made(&mut f, "qwer1234", [7; 32]);
    for _ in 0..2 {
        made(&mut f, "asdf5678", now);
        let sent = f.sends(k, &view.ctx().view);
        assert!(matches!(sent, Err(Problem::Replaced(n)) if n.as_str() == SHEET));
        assert!(!f.all_written() && f.keeps(key));
        f = locked_again(f);
    }
    made(&mut f, "qwer1234", now);
    for _ in 0..2 {
        assert!(f.sends(k, &view.ctx().view).is_ok());
        f = locked_again(f);
    }
}

const TEXT: &str = "savings-descriptor.txt";
pub(super) const PICTURE: &str = "savings-descriptor.png";
/// What the picture's code holds.
pub(super) const CODE: &[u8] = b"the savings' descriptor";

/// The description as text beside Vault 1, and its picture on a stick of its own at Place 2, handed over
/// as the `made` files; the stick of the vault is written.
pub(super) fn description_on_sticks(made: &[(What, &str)]) -> (BackupFlow, usize, Fingerprint) {
    let key = "b2e35a7d".parse().expect("a fingerprint");
    let mut f = past_the_lock(|h| {
        let on = [form::TEXT, form::QR].map(What::WalletFile);
        h.answers = answers(plan(&on[..1], &on[1..]));
        h.stick_files = made
            .iter()
            .map(|(what, name)| StickFile {
                what: *what,
                name: Text::of(name),
                sha: Some(sha(name.as_bytes())),
                reads: (*name == PICTURE).then(|| ReadBack::Codes(sha(CODE))),
            })
            .collect();
        h.held = vec![key];
    });
    f.sealing.push(home());
    f.slots[0].written = Some(on_stick(&["home.kdbx", TEXT]));
    let k = f
        .slots
        .iter()
        .position(|s| s.target == Target::PlaceFiles(1));
    (f, k.expect("the place's stick of files"), key)
}

/// Invariant: Each file made for a stick at a place goes to the stick the plan keeps it on, beside its vault or alone, and to no other, over the next lock too; written there whole, every stick is written and the key goes; one that was not made is owed.
/// Regression: Nothing handed the files over, so the stick at the place was put away empty and read written.
/// Owner: app
#[test]
fn a_file_at_a_place_goes_to_its_own_stick() {
    let made = [
        (What::WalletFile(form::TEXT), TEXT),
        (What::WalletFile(form::QR), PICTURE),
    ];
    let (f, k, key) = description_on_sticks(&made);
    let mut f = locked_again(f);
    let on: Vec<_> = f.slots.iter().map(|s| s.files.clone()).collect();
    assert_eq!(on, [names(&[TEXT]), names(&[PICTURE])]);
    let mut stick = Fixture::fat("s1", "USB", &[]);
    stick.codes = vec![vec![CODE.to_vec()]];
    let view = TestView::device()
        .with_outbox_named(PICTURE)
        .with_sticks(vec![stick.info()]);
    let cx = view.ctx();
    assert!(owed(&f, &view).is_empty() && !f.all_written() && f.keeps(key));
    let mut d = Desk {
        stick,
        outbox: vec![(PICTURE, PICTURE.as_bytes().to_vec())],
    };
    d.notice(&mut f, &cx);
    let fx = f.confirm_stick(&cx);
    d.run(&mut f, fx, &cx);
    assert_eq!(d.stick.file(PICTURE).as_deref(), Some(PICTURE.as_bytes()));
    assert!(f.slots[k].written.is_some() && f.all_written() && !f.keeps(key));

    let (f, k, key) = description_on_sticks(&made[..1]);
    assert_eq!(owed(&f, &view), [k]);
    assert!(!f.all_written() && f.keeps(key));
}

/// Invariant: A description kept beside a vault and with the public files too stays on both sticks, written, when the plan changes past the lock; given a stick of its own at its place, it goes to that one, both sticks of the place are to write again, and nothing is owed.
/// Regression: A change of the plan took every public file's name off the sticks at places, so the place's stick was owed its file for good and the backup could never end.
/// Owner: app
#[test]
fn a_file_at_a_place_follows_a_plan_changed_past_the_lock() {
    let text = What::WalletFile(form::TEXT);
    let mut map = plan(&[text], &[]);
    map[2].1.push(What::Sheet);
    let mut f = past_the_lock(|h| {
        h.answers = answers(map.clone());
        h.public = handed(&[SHEET, TEXT]);
        h.stick_files = vec![StickFile {
            what: text,
            name: Text::of(TEXT),
            sha: Some(sha(TEXT.as_bytes())),
            reads: None,
        }];
    });
    f.sealing.push(home());
    let both = [
        (Target::Place(0), vec![TEXT]),
        (Target::Public, vec![SHEET, TEXT]),
    ];
    assert_eq!(carried(&f), both);
    for s in &mut f.slots {
        s.written = Some(on_stick(&["home.kdbx", SHEET, TEXT]));
    }
    let view = TestView::device();
    map.push((At::Stick(1, 0), vec![What::VaultStick(1)]));
    map.push((At::Vault(1), vec![What::Seed(0)]));
    assert!(change(&mut f, map.clone()).is_empty());
    assert_eq!(carried(&f), both);
    let written = |f: &BackupFlow, t| f.slots.iter().any(|s| s.target == t && s.written.is_some());
    assert!(written(&f, Target::Place(0)) && written(&f, Target::Public));

    let beside = map.iter_mut().find(|(at, _)| *at == At::Stick(0, 0));
    beside.expect("the vault's stick").1.retain(|w| *w != text);
    map.push((At::Stick(0, 1), vec![text]));
    assert!(change(&mut f, map).is_empty());
    let mut on = carried(&f);
    on.sort_by_key(|(t, _)| *t == Target::Public);
    let own = (Target::PlaceFiles(0), vec![TEXT]);
    assert_eq!(on, [own, both[1].clone()]);
    assert!(!written(&f, Target::Place(0)) && !written(&f, Target::PlaceFiles(0)));
    assert!(written(&f, Target::Public) && owed(&f, &view).is_empty());
}

/// Invariant: Another file under the name of one made for a place's stick is not written, over a later lock too, until this wallet's own Public files makes the file again.
/// Regression: The name alone was asked, so another wallet's description was written to the place's stick.
/// Owner: app
#[test]
fn another_file_under_the_name_of_a_places_file_is_not_written() {
    let made = [
        (What::WalletFile(form::TEXT), TEXT),
        (What::WalletFile(form::QR), PICTURE),
    ];
    let (mut f, k, key) = description_on_sticks(&made);
    let view = TestView::device().with_outbox_named(PICTURE);
    let now = sha(PICTURE.as_bytes());
    assert!(f.sends(k, &view.ctx().view).is_ok());
    f.public_made("qwer1234", &Text::of(PICTURE), [7; 32]);
    let mut f = locked_again(f);
    let sent = f.sends(k, &view.ctx().view);
    assert!(matches!(sent, Err(Problem::Replaced(n)) if n.as_str() == PICTURE));
    assert!(!f.all_written() && f.keeps(key));
    f.public_made("qwer1234", &Text::of(PICTURE), now);
    assert!(locked_again(f).sends(k, &view.ctx().view).is_ok());
}
