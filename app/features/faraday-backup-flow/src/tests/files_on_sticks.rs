//! The files a wallet's plan keeps on its sticks (`docs/BACKUP-FLOW.md` §10.2, §17.12): each stick
//! counts as written only with every one of them, and no key is let go before.

use faraday_app_test::{TestView, seen};
use faraday_kernel::session::WaitingItem;
use faraday_kernel::{Carried, StepFlow as _};
use faraday_plan::{At, KeyForm, Medium, Piece, What, Writing};
use faraday_strings::EN;
use faraday_testkit::test_seeds;
use faraday_text::Text;

use super::plan_after_lock::{answers, change, past_the_lock, written};
use super::stick_fixture::{Desk, Fixture};
use crate::flow_tests::reading;
use crate::kind::{Kind, Step};
use crate::plan::{PublicOn, Target};
use crate::sticks::{Problem, Sealed, Written};
use crate::{BackupFlow, Handed};

type Holds = (At, Vec<What>);

/// The wallet's sheet, as Public files names it.
const SHEET: &str = "savings-backup.pdf";

fn file(form: KeyForm, seed: usize, piece: Piece, writing: Writing) -> What {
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
fn plan(beside: &[What], files: &[What]) -> Vec<Holds> {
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
        assert!(seen(f.release_written(&cx)).changes.is_empty());
    }
}

/// Vault 1 as its lock sealed it.
fn home() -> Sealed {
    Sealed {
        vault: 0,
        name: Text::of("home.kdbx"),
        len: 3,
        sha: [3; 32],
    }
}

/// What a stick was written with.
fn on_stick(files: &[&str]) -> Written {
    Written {
        stick: Text::new(),
        label: Text::of("USB"),
        serial: Some(7),
        time: None,
        files: files.iter().map(|n| (Text::of(n), [4; 32])).collect(),
    }
}

/// The flow after another lock.
fn locked_again(mut f: BackupFlow) -> BackupFlow {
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

/// Invariant: A public file that does not read back from its stick leaves the stick not written and the key held; the same file is written to the next stick put in, and only then is every stick written.
/// Regression: The files were never given to the stick, so there was nothing to try again with.
/// Owner: app
#[test]
fn a_file_that_does_not_read_back_is_written_to_the_next_stick() {
    let key = "b2e35a7d".parse().expect("a fingerprint");
    let mut f = past_the_lock(|h| {
        let mut map = plan(&[], &[]);
        map[2].1.push(What::Sheet);
        h.answers = answers(map);
        h.public = names(&[SHEET]);
        h.held = vec![key];
    });
    f.sealing.push(home());
    f.slots[0].written = Some(on_stick(&["home.kdbx"]));
    let k = f.slots.iter().position(|s| s.target == Target::Public);
    let k = k.expect("the public files' stick");
    for flips in [true, false] {
        let mut stick = Fixture::fat(if flips { "s1" } else { "s2" }, "USB", &[]);
        stick.flips = flips;
        let view = TestView::device()
            .with_outbox_named(SHEET)
            .with_sticks(vec![stick.info()]);
        let cx = view.ctx();
        let mut d = Desk {
            stick,
            outbox: vec![(SHEET, b"%PDF".to_vec())],
        };
        d.notice(&mut f, &cx);
        let fx = f.confirm_stick(&cx);
        d.run(&mut f, fx, &cx);
        assert_eq!(f.slots[k].written.is_none(), flips);
        assert_eq!((f.all_written(), f.keeps(key)), (!flips, flips));
        if !flips {
            assert_eq!(d.stick.file(SHEET).as_deref(), Some(&b"%PDF"[..]));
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

fn names(all: &[&str]) -> Vec<Text> {
    all.iter().map(|n| Text::of(n)).collect()
}

/// Invariant: The public files go to the one stick the plan names for them (the place's stick that keeps the wallet, the stick of files, or one of their own where the stick of files keeps a seed's words), the seeds' files to the stick of files, and no stick else gets any; each crosses the next lock; a stick whose file left the Outbox is refused with the file's name, and one whose public files were never handed over is owed them.
/// Regression: The handover dropped the names, so the sheets and public files the person made for their stick were written to none, and the stick read written.
/// Owner: app
#[test]
fn each_file_goes_to_the_stick_the_plan_names() {
    const SEED: &str = "savings-9a6a2580-words.txt";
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
            h.public = names(public);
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
            h.public = names(&[SHEET]);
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
        h.public = names(&[SHEET]);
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
