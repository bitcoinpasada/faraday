//! Backing up a key: the flow's slots, the figures' rules, the step list and what a lock leaves.

use faraday_app_test::TestView;
use faraday_kernel::{AtLock, StepFlow, Underway};
use faraday_port::bytes::Bytes;
use faraday_port::storage::StickMake;
use faraday_text::Text;

use crate::BackupFlow;
use crate::edit::Declined;
use crate::kind::{Kind, Step};
use crate::live::{Purpose, ReadFiles, Reading, Writing};
use crate::plan::{Plan, Target, VaultPlan};
use crate::sticks::{Bound, Confirm, Pick, Problem, Sealed, VaultRead, Written};

fn t(s: &str) -> Text {
    Text::of(s)
}

fn key() -> BackupFlow {
    BackupFlow::new(Kind::Gpg)
}

/// A flow of `n` places, each its own stick, all keeping vault 0.
fn places(n: usize) -> BackupFlow {
    let mut f = key();
    f.plan.places = vec![vec![0]; n];
    f.sync_slots();
    f
}

fn bound(label: &str) -> Bound {
    Bound {
        label: t(label),
        make: StickMake::default(),
        serial: Some(7),
        listing: Vec::new(),
        vaults: Vec::new(),
        free: None,
        at: None,
        confirm: Confirm::Tap,
        picks: Vec::new(),
        declined: Vec::new(),
        boot: false,
    }
}

fn written(label: &str, files: &[(&str, u8)]) -> Written {
    Written {
        stick: t("id"),
        label: t(label),
        serial: Some(7),
        time: None,
        files: files.iter().map(|(n, b)| (t(n), [*b; 32])).collect(),
    }
}

pub(crate) fn reading(
    slot: usize,
    label: &str,
    listing: &[&str],
    vault_sha: Option<u8>,
) -> Reading {
    let mut files = ReadFiles::default();
    if let Some(b) = vault_sha {
        files.push(
            VaultRead {
                name: t("a.kdbx"),
                len: 3,
                sha: [b; 32],
            },
            Bytes::new(vec![1, 2, 3]),
        );
    }
    Reading {
        id: t("s1"),
        slot,
        purpose: Purpose::Bind,
        label: t(label),
        make: StickMake::default(),
        serial: Some(7),
        listing: listing.iter().map(|n| (t(n), 1)).collect(),
        pending: Vec::new(),
        space_pending: false,
        free: None,
        files,
        problem: None,
        short: None,
        picks: Vec::new(),
        bound: false,
        hold: false,
        differs: None,
        declined: Vec::new(),
        boot: false,
        checked: false,
        first: false,
        chosen: false,
        under: Underway,
    }
}

pub(crate) fn writing(held: Vec<(Text, Bytes)>) -> Writing {
    Writing {
        id: t("s1"),
        slot: 0,
        target: Target::Place(0),
        pending: Vec::new(),
        done: Vec::new(),
        plain: Vec::new(),
        retried: Vec::new(),
        aliases: Vec::new(),
        qr: Vec::new(),
        vaults_open: Vec::new(),
        held,
        label: t("A"),
        serial: None,
        queue: Vec::new(),
        taken: None,
        under: Underway,
    }
}

/// Invariant: The flow ended by the person empties the codex32 string offered to be typed in place, in the flow and in the flows beside it, and leaves a write under way and the files it needs held.
/// Regression: The wish outlived the flow's ending, or the ending dropped the plain files a write under way still needs.
/// Owner: app
#[test]
fn a_flow_ended_empties_the_wish_and_keeps_a_write_under_way() {
    let mut f = places(2);
    f.live.wish = Some(Bytes::new(b"ms10".to_vec()));
    f.live.writing = Some(writing(vec![(t("x.txt"), Bytes::new(vec![9]))]));
    let mut beside = places(2);
    beside.live.wish = Some(Bytes::new(b"ms10".to_vec()));
    f.beside.push(beside);
    StepFlow::discard(&mut f);
    assert!(f.live.wish.is_none() && f.beside[0].live.wish.is_none());
    assert!(
        f.live.writing.is_some(),
        "the write under way keeps its files"
    );
}

/// Invariant: A lock leaves the flow holding none of the vault files read off a stick, the plain files waiting to be written or the codex32 wish; the lock is told they are there before it.
/// Regression: `Live` is cloned or kept across a lock with a read file still in it, or one of the three secrets is left out of what the lock wipes or reports.
/// Owner: app
#[test]
fn a_lock_leaves_no_file_read_no_file_waiting_and_no_wish() {
    for set in 0..3 {
        let mut f = places(2);
        match set {
            0 => f.live.reading = Some(reading(0, "A", &[], Some(1))),
            1 => f.live.writing = Some(writing(vec![(t("x.txt"), Bytes::new(vec![9]))])),
            _ => f.live.wish = Some(Bytes::new(b"ms10".to_vec())),
        }
        assert!(f.holds().typed, "held secret {set} is reported");
        f.at_lock();
        assert!(!f.holds().typed && !f.holds().session);
        assert!(f.live.reading.is_none() && f.live.writing.is_none() && f.live.wish.is_none());
    }
    // A write under way with nothing held is lost too, but is not a secret.
    let mut f = places(2);
    f.live.writing = Some(writing(Vec::new()));
    assert!(!f.holds().typed && f.holds().session);
    f.at_lock();
    assert!(f.live.writing.is_none());
}

/// Invariant: A lock puts a flow back on the card its step leaves it at: Lock goes to Write (Vaults if adding), Make to Write once made and not adding else to Vaults, a made flow at Write with a vault never sealed back to Vaults adding, and Write with no stick to Done.
/// Regression: The reset is dropped and a flow resumes at Lock or Make after the process restarts, or a plan changed after the sealing is written with no copy to write.
/// Owner: app
#[test]
fn a_lock_puts_the_flow_back_on_the_card_it_resumes_at() {
    let at = |step: Step, made: bool, adding: bool| {
        let mut f = places(2);
        f.step = step;
        f.made = made;
        f.adding = adding;
        f.sealing = vec![Sealed {
            vault: 0,
            name: t("v.kdbx"),
            len: 1,
            sha: [0; 32],
        }];
        f.reset_for_lock();
        (f.step, f.adding)
    };
    assert_eq!(at(Step::Lock, true, false), (Step::Write, false));
    assert_eq!(at(Step::Lock, true, true), (Step::Vaults, true));
    assert_eq!(at(Step::Make, true, false), (Step::Write, false));
    assert_eq!(at(Step::Make, false, false), (Step::Vaults, false));
    assert_eq!(at(Step::Sticks, false, false), (Step::Sticks, false));
    // A vault added after the sealing has no sealed copy.
    let mut f = places(2);
    f.step = Step::Write;
    f.made = true;
    f.made_in = vec![0];
    f.plan.vaults.push(VaultPlan::default());
    f.plan.places[1] = vec![1];
    f.reset_for_lock();
    assert_eq!((f.step, f.adding), (Step::Vaults, true));
    // Nothing to write.
    let mut f = BackupFlow::with_plan(Kind::Gpg, Plan::default());
    f.step = Step::Make;
    f.made = true;
    f.reset_for_lock();
    assert_eq!(f.step, Step::Done);
}

/// Invariant: A card the plan skips is not a step: no stick, no Bring in the sticks, Lock or Write; no used vault, no Vaults; the setup of a wallet's vaults is two cards.
/// Regression: A plan with no stick lists a Lock the person can never pass, or the setup lists the key's cards.
/// Owner: app
#[test]
fn a_card_the_plan_skips_is_not_a_step() {
    assert_eq!(key().steps().list, Step::ALL.to_vec());
    let none = BackupFlow::with_plan(Kind::Gpg, Plan::default());
    assert_eq!(none.steps().list, vec![Step::Where, Step::Make, Step::Done]);
    let setup = BackupFlow::new_setup(2);
    assert_eq!(setup.steps().list, vec![Step::Sticks, Step::Vaults]);
    assert_eq!(setup.slots.len(), 2);
}

/// Invariant: Taking a place out takes its stick, moves the later places' sticks up, hands the public files to the first stick left and lets go of a stick read for it; a vault left in no place is told to the session by its salt and the picks follow the renumbering.
/// Regression: A removed place's public files are lost, a later stick keeps pointing at the old place, a dropped vault stays open, or a pick names the wrong vault.
/// Owner: app
#[test]
fn removing_a_place_keeps_the_sticks_and_the_files_that_stay() {
    let mut f = places(3);
    f.plan.public_at = 1;
    f.public = vec![t("pub.asc")];
    f.slots[1].files = vec![t("pub.asc")];
    f.slots[2].bound = Some(bound("C"));
    f.live.reading = Some(reading(1, "B", &[], None));
    let dropped = f.remove_place(1, false).expect("two places stay");
    assert!(dropped.vaults.is_empty());
    assert_eq!(f.slots.len(), 2);
    assert_eq!(f.slots[1].target, Target::Place(1));
    assert_eq!(
        f.slots[1].bound.as_ref().map(|b| b.label.as_str()),
        Some("C")
    );
    assert_eq!(f.slots[0].files, vec![t("pub.asc")], "to the first stick");
    assert_eq!(f.plan.public_at, 0);
    assert!(f.live.reading.is_none());
    // A written stick leaves only as destroyed.
    f.slots[0].written = Some(written("A", &[]));
    assert_eq!(f.remove_place(0, false), Err(Declined::WrongState));
    // A vault no place keeps any more is told by its salt, and the vault after it moves up.
    let mut f = key();
    f.plan.vaults = vec![VaultPlan::default(); 2];
    f.plan.vaults[0].salt = Some([5; 32]);
    f.plan.vaults[1].salt = Some([6; 32]);
    f.plan.places = vec![vec![0], vec![1], vec![1]];
    f.sync_slots();
    f.slots[2].bound = Some(Bound {
        picks: vec![(1, Pick::New)],
        ..bound("C")
    });
    let dropped = f.remove_place(0, false).expect("two places stay");
    assert_eq!(dropped.vaults.len(), 1);
    assert_eq!(dropped.vaults[0].1.salt, Some([5; 32]));
    assert_eq!(f.plan.places, vec![vec![0], vec![0]]);
    let b = f.slots[1].bound.as_ref().expect("bound");
    assert_eq!(b.picks, vec![(0, Pick::New)]);
}

/// Invariant: The public files go to the stick of the place chosen, only for a key flow, only to a place with a stick, and not once a stick that carries them is written; a Secure Boot key's go out in the last write instead.
/// Regression: The choice moves files already written, applies to a wallet, or a Secure Boot flow attaches its enrolment files to a place's stick.
/// Owner: app
#[test]
fn the_public_files_go_where_the_person_chose_until_written() {
    let mut f = places(2);
    f.public = vec![t("pub.asc")];
    f.slots[0].files = vec![t("pub.asc")];
    f.public_at(1);
    assert_eq!(f.plan.public_at, 1);
    assert!(f.slots[0].files.is_empty());
    assert_eq!(f.slots[1].files, vec![t("pub.asc")]);
    f.public_at(5);
    // A place that keeps no stick carries nothing.
    f.plan.places.push(Vec::new());
    f.public_at(2);
    assert_eq!(f.plan.public_at, 1, "no stick there");
    f.plan.places.pop();
    assert_eq!(f.plan.public_at, 1, "a place past the end is no choice");
    f.slots[1].written = Some(written("B", &[("pub.asc", 1)]));
    f.public_at(0);
    assert_eq!(f.plan.public_at, 1, "written files stay");

    let mut sb = BackupFlow::new(Kind::SecureBoot);
    sb.public = vec![t("PK.auth")];
    sb.public_at(1);
    assert!(sb.slots.iter().all(|s| s.files.is_empty()));
    assert_eq!(sb.last_write_files(0), Vec::<Text>::new());
    sb.slots[1].written = Some(written("B", &[]));
    assert_eq!(sb.last_write_files(0), vec![t("PK.auth")]);

    let mut w = BackupFlow::new(Kind::Wallet);
    w.public_at(1);
    assert_eq!(w.plan.public_at, 0);
}

/// Invariant: A slot waits for a stick unless bound or put off; a stick may be put off only at Bring in the sticks, outside the setup, with nothing being read, where every vault it keeps is new; Continue is live when nothing waits and nothing is being read.
/// Regression: A stick holding an existing vault is put off and never read, or Continue goes on with a stick still waiting or one half read.
/// Owner: app
#[test]
fn a_stick_waits_until_bound_or_put_off() {
    let mut f = places(2);
    f.step = Step::Sticks;
    assert!(f.needs_bind(0) && f.needs_bind(1) && !f.sticks_ready());
    assert_eq!(f.wanted_to_bind(), Some(0));
    f.want(1);
    assert_eq!(f.wanted_to_bind(), Some(1), "the stick pressed last");
    f.slots[1].bound = Some(bound("B"));
    assert_eq!(f.wanted_to_bind(), Some(0), "not one already bound");
    f.slots[1].bound = None;
    assert!(f.ask_later(1));
    f.put_off_asked();
    assert!(f.is_later(1) && !f.needs_bind(1) && f.live.want.is_none());
    // Pressing a put-off figure makes it wait again.
    f.want(1);
    assert!(!f.is_later(1) && f.needs_bind(1));
    f.slots[0].bound = Some(bound("A"));
    f.slots[1].bound = Some(bound("B"));
    assert!(f.sticks_ready());
    assert!(f.want(0), "a checked figure opens its sheet");
    assert_eq!(f.live.stick_sheet, Some(0));
    f.live.reading = Some(reading(0, "A", &[], None));
    assert!(!f.sticks_ready());
    // An existing vault is read now.
    let mut g = places(2);
    g.step = Step::Sticks;
    g.plan.vaults[0].existing = true;
    assert!(!g.can_put_off(0) && !g.ask_later(0));
    g.plan.vaults[0].existing = false;
    g.setup = true;
    assert!(!g.can_put_off(0));
    g.setup = false;
    g.step = Step::Write;
    assert!(!g.can_put_off(0));
}

/// Invariant: A round that adds a vault after the key is made asks only for the sticks holding a vault the key goes into that is not found yet; a stick of files, of public files or any other target is never waited for.
/// Regression: The add round asks for every stick again, or a stick of files is asked for as if it held a vault.
/// Owner: app
#[test]
fn the_add_round_asks_only_for_the_sticks_of_a_vault_not_found() {
    let mut f = places(2);
    f.plan.files = true;
    f.sync_slots();
    assert!(f.slots.iter().any(|s| s.target == Target::Files));
    let files = f
        .slots
        .iter()
        .position(|s| s.target == Target::Files)
        .expect("files slot");
    assert!(!f.needs_bind(files));
    f.adding = true;
    assert!(!f.needs_bind(0));
    f.plan.vaults[0].existing = true;
    assert!(f.needs_bind(0));
    f.plan.vaults[0].file = Some(t("a.kdbx"));
    f.plan.vaults[0].salt = Some([1; 32]);
    assert!(f.plan.vaults[0].found());
    assert!(!f.needs_bind(0), "found already");
}

/// Invariant: A stick read that holds a file the flow wrote for another stick, under that stick's label and serial, is refused: with the first copy of the same vault, or with another place's files; a stick that reads otherwise is not.
/// Regression: The first written stick is taken for the next place's, or a stick that merely shares a name is refused.
/// Owner: app
#[test]
fn a_stick_the_flow_wrote_is_refused_for_another_place() {
    let mut f = places(2);
    f.slots[0].written = Some(written("A", &[("a.kdbx", 1)]));
    assert_eq!(
        f.holds_written(&reading(1, "A", &[], Some(1))),
        Some(Problem::HasFirst)
    );
    assert_eq!(
        f.holds_written(&reading(1, "B", &[], Some(1))),
        None,
        "another label"
    );
    assert_eq!(
        f.holds_written(&reading(1, "A", &[], Some(2))),
        None,
        "another vault file"
    );
    assert_eq!(
        f.holds_written(&reading(0, "A", &[], Some(1))),
        None,
        "its own slot"
    );
    // A file beside the vault is matched by its name, a `.kdbx` is not.
    f.plan.files = true;
    f.sync_slots();
    let files = f
        .slots
        .iter()
        .position(|s| s.target == Target::Files)
        .expect("files slot");
    f.slots[0].written = Some(written("A", &[("seed.txt", 1), ("b.kdbx", 2)]));
    assert_eq!(
        f.holds_written(&reading(files, "A", &["seed.txt"], None)),
        Some(Problem::HasFilesOf(Target::Place(0)))
    );
    assert_eq!(
        f.holds_written(&reading(files, "A", &["b.kdbx"], None)),
        None
    );
}

/// Invariant: A file on a stick is the flow's own only under a name it writes there or a numbered copy of it (`stem-N` with the same extension).
/// Regression: A file that only starts with the same letters is taken for the flow's own and renamed or removed.
/// Owner: app
#[test]
fn a_file_is_the_flows_own_only_by_its_name_or_a_numbered_copy() {
    let files = [t("seed.txt"), t("vault")];
    assert!(crate::figures::own_name(&files, "seed.txt"));
    assert!(crate::figures::own_name(&files, "seed-2.txt"));
    assert!(crate::figures::own_name(&files, "vault-3"));
    assert!(!crate::figures::own_name(&files, "seeds.txt"));
    assert!(!crate::figures::own_name(&files, "seed-2.png"));
    assert!(!crate::figures::own_name(&files, "vault-3.txt"));
    assert!(!crate::figures::own_name(&files, "seed"));
}

/// Invariant: A stick's number is 1 where the boot stick holds it and otherwise counts from 2 in slot order skipping the boot stick's slots.
/// Regression: The boot stick takes a number from the others and two lines name one stick differently.
/// Owner: app
#[test]
fn the_boot_stick_is_stick_one_and_the_others_count_from_two() {
    let mut f = places(3);
    f.slots[1].bound = Some(Bound {
        boot: true,
        ..bound("BOOT")
    });
    assert_eq!(
        (f.stick_number(0), f.stick_number(1), f.stick_number(2)),
        (2, 1, 3)
    );
    assert_eq!(f.own_sticks(), 2);
}

/// Invariant: While a write is under way the plan does not change, Back and Cancel wait, and a press that is not the plan's still works; once it is over the plan edits again.
/// Regression: A place is removed under a write, or the way out of a write other than pulling the stick is open.
/// Owner: app
#[test]
fn nothing_of_the_plan_changes_under_a_write() {
    let mut f = places(3);
    assert!(!f.running());
    f.live.writing = Some(writing(Vec::new()));
    assert!(f.running());
    let v = TestView::device();
    let cx = v.ctx();
    let _ = f.own(crate::Own::RemovePlace(2), &cx);
    assert_eq!(f.plan.places.len(), 3);
    let _ = f.own(crate::Own::AddPlace, &cx);
    assert_eq!(f.plan.places.len(), 3);
    f.step = Step::Sticks;
    let _ = f.own(crate::Own::Want(1), &cx);
    assert_eq!(f.live.want, Some(1));
    f.live.writing = None;
    let _ = f.own(crate::Own::RemovePlace(2), &cx);
    assert_eq!(f.plan.places.len(), 2);
}

/// Invariant: Continue on the Where card goes on only with the fewest places the kind needs, and from Where it goes to Bring in the sticks; a key made and then given another vault goes back to the round that puts it in.
/// Regression: A key flow with one place goes on and the key is made with one copy, or a vault added after the key is made is skipped at the write.
/// Owner: app
#[test]
fn continue_needs_the_fewest_places_and_a_made_key_gets_its_new_vault() {
    let mut f = places(1);
    assert!(!f.continue_plan() && f.step == Step::Where);
    f.add_place().expect("a key flow adds a place");
    assert!(f.continue_plan());
    assert_eq!(f.step, Step::Sticks);
    // The key is made in vault 0; place 1 now keeps a new vault 1.
    f.made = true;
    f.made_in = vec![0];
    f.step = Step::Write;
    f.plan.vaults.push(VaultPlan::default());
    f.plan.places[1] = vec![1];
    f.sync_slots();
    f.made_plan_changed(true);
    assert!(f.adding);
    assert_eq!(f.step, Step::Vaults);
    // The same, with the vault on a stick not read: the stick comes first.
    f.plan.vaults[1].existing = true;
    f.made_plan_changed(true);
    assert_eq!(f.step, Step::Sticks);
}

/// Invariant: A vault's sticks are told by the plan: a place keeping one vault keeps it on one stick, a place keeping several apart has a stick each, and the copy number of a vault counts the earlier sticks that carry it.
/// Regression: The write sends a vault to the wrong stick, or numbers its second copy as its first.
/// Owner: app
#[test]
fn each_stick_carries_the_vaults_the_plan_gives_it() {
    let mut f = key();
    f.plan.vaults = vec![VaultPlan::default(); 2];
    f.plan.places = vec![vec![0, 1], vec![0]];
    f.sync_slots();
    assert_eq!(f.slots.len(), 3);
    assert_eq!(f.vaults_of(0), vec![0]);
    assert_eq!(f.vaults_of(1), vec![1]);
    assert_eq!(f.vaults_of(2), vec![0]);
    assert_eq!(
        (
            f.copy_number(0, 0),
            f.copy_number(0, 2),
            f.copy_number(1, 1)
        ),
        (0, 1, 0)
    );
    f.together(0).expect("two vaults at the place");
    assert_eq!(f.slots.len(), 2);
    assert_eq!(f.vaults_of(0), vec![0, 1]);
}

/// Invariant: A place that keeps one vault on a stick with another vault joined to it carries both on that stick, unless the person chose one stick for both, which is the place's own vaults.
/// Regression: A joined vault is written to a stick of its own, or lost from the stick the person chose.
/// Owner: app
#[test]
fn a_joined_vault_rides_the_place_stick() {
    let mut f = key();
    f.plan.vaults = vec![VaultPlan::default(); 2];
    f.plan.places = vec![vec![0], vec![0]];
    f.plan.joined = vec![(0, 0, 1)];
    f.sync_slots();
    assert_eq!(f.vaults_of(0), vec![0, 1]);
    f.plan.together = vec![0];
    assert_eq!(f.vaults_of(0), vec![0]);
}

/// Invariant: A way in to a kind resumes the flow of that kind where it is, only until its key is made: the one shown, else one beside swapped in with the shown one kept beside it; a shown flow not begun gives way to a new flow of the kind; each flow is begun once and kept once.
/// Regression: The Secure Boot keys tile started a fresh flow over one in progress, or lost the GPG flow it put aside.
/// Owner: app
#[test]
fn a_way_in_resumes_the_flow_of_its_kind() {
    let mut f = places(2);
    f.step = Step::Sticks;
    f.begin(Kind::SecureBoot);
    assert_eq!(
        (f.kind, f.step, f.beside.len()),
        (Kind::SecureBoot, Step::Where, 1)
    );
    assert_eq!(
        (f.beside[0].kind, f.beside[0].step),
        (Kind::Gpg, Step::Sticks)
    );
    f.step = Step::Sticks;
    f.begin(Kind::Gpg);
    assert_eq!(
        (f.kind, f.step),
        (Kind::Gpg, Step::Sticks),
        "the GPG flow resumes"
    );
    assert_eq!(
        (f.beside[0].kind, f.beside[0].step),
        (Kind::SecureBoot, Step::Sticks)
    );
    f.begin(Kind::Gpg);
    assert_eq!(
        (f.kind, f.beside.len()),
        (Kind::Gpg, 1),
        "the shown flow is kept"
    );
    assert!(f.on_screen);
    // A flow that made its key is left to that key's page: the way in begins another key's.
    f.made = true;
    f.begin(Kind::Gpg);
    assert_eq!((f.made, f.step, f.beside.len()), (false, Step::Where, 2));
    assert!(f.beside.iter().any(|b| b.kind == Kind::Gpg && b.made));
    f.begin(Kind::SecureBoot);
    f.made = true;
    f.begin(Kind::SecureBoot);
    assert_eq!((f.made, f.step), (false, Step::Where));
    assert!(
        f.beside
            .iter()
            .any(|b| b.kind == Kind::SecureBoot && b.made)
    );
    // A shown flow not begun is put away, not kept beside.
    let mut f = key();
    f.begin(Kind::SecureBoot);
    assert_eq!((f.kind, f.beside.len()), (Kind::SecureBoot, 0));
}

/// Invariant: A public key chosen to restore from shows its unfinished restore where it is, else a new one at Where; Make a GPG key begins a flow of its own over it; its public key is carried across a lock with it; and once its key is in the vaults it waits for no backup, so it signs at once.
/// Regression: The GPG key tile resumed a restore as if it made a key, a second press on the public key began the restore again, the lock dropped the public key so the flow made another key, or a key restored was refused its signing until its sticks were written.
/// Owner: app
#[test]
fn a_restore_is_resumed_by_its_public_key_alone() {
    let from = || {
        let (cert, _) = faraday_testkit::gpg_to_restore().expect("the key to restore");
        faraday_paperkey::RestoreFrom::read(cert.as_ref()).expect("a certificate")
    };
    let mut f = key();
    f.begin_restore(from());
    assert!(f.restore.is_some() && f.step == Step::Where);
    f.step = Step::Sticks;
    f.begin(Kind::Gpg);
    assert!(f.restore.is_none() && f.step == Step::Where);
    f.step = Step::Sticks;
    f.begin_restore(from());
    assert_eq!((f.step, f.beside.len()), (Step::Sticks, 1));
    assert!(f.restore.is_some(), "the restore itself, where it was");
    let (back, dropped) = crate::kept::Kept::of(&[&f]).flow(&[]);
    let mut back = back.expect("the flow carried");
    assert_eq!(dropped, 0);
    assert!(back.restore == Some(from()), "its public key is carried");
    back.made = true;
    back.subject = Some(crate::Subject {
        id: crate::make::hex(&from().fingerprint),
        name: t("Test"),
    });
    assert!(!back.waiting() && back.gpg_backups().is_empty());
    back.restore = None;
    assert!(back.waiting() && back.gpg_backups().len() == 1);
}

/// Invariant: The paperkey's lines typed back for a restore are forgotten where another flow is shown, at a lock, at Cancel, and once its key is in the vaults; the restore shown again asks for line 1.
/// Regression: A line of a private key stayed in the state of a flow put away, or of one whose key was already kept.
/// Owner: app
#[test]
fn a_restores_lines_are_forgotten_with_their_flow() {
    use crate::LinePress as L;
    use faraday_kernel::StepFlow;
    let (cert, paperkey) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let from = || faraday_paperkey::RestoreFrom::read(cert.as_ref()).expect("a certificate");
    let v = TestView::device();
    let checked = |f: &BackupFlow| f.live.restoring.as_ref().map(|l| l.checked());
    // The restore at its Make card, line 1 typed.
    let typed = || {
        let mut f = key();
        f.begin_restore(from());
        f.step = Step::Make;
        for c in paperkey.lines().next().unwrap_or_default().chars() {
            let key = faraday_port::event::Typed {
                key: faraday_port::event::Key::Char(c),
                by: faraday_port::event::KeyBy::Hardware,
            };
            f.line(L::Key(key), &v.ctx());
        }
        assert_eq!(checked(&f), Some(1), "line 1 is checked");
        f
    };
    let mut f = typed();
    f.begin(Kind::SecureBoot);
    assert!(f.beside.iter().all(|b| checked(b).is_none()));
    f.begin_restore(from());
    assert_eq!((f.step, checked(&f)), (Step::Make, Some(0)));

    let mut f = typed();
    faraday_kernel::AtLock::at_lock(&mut f);
    assert!(checked(&f).is_none(), "a lock");

    let mut f = typed();
    let _ = f.cancelled();
    assert!(checked(&f).is_none() && f.restore.is_none());

    let mut f = typed();
    let ticket = f.live.wait.begin();
    f.live.asked = Some(crate::make::Asked {
        now: 0,
        user_id: t("Test"),
        expiry: 0,
        into: vec![0],
        subject: None,
    });
    f.put_answer(ticket, Ok(()));
    assert!(f.made && checked(&f).is_none());
}

/// A flow of two places at Done, its first stick written to `a` and its second to `b`, each
/// holding `copy.asc`.
fn done_on(a: &str, b: &str) -> BackupFlow {
    let mut f = places(2);
    f.made = true;
    f.slots[0].written = Some(written(a, &[("copy.asc", 1)]));
    f.slots[1].written = Some(written(b, &[("copy.asc", 1)]));
    f.step = Step::Done;
    f
}

/// The flow's own message `m` taken, and how many notes it gave.
fn gone(f: &mut BackupFlow, m: crate::Own) -> usize {
    let v = TestView::device();
    faraday_app_test::seen(f.own(m, &v.ctx())).notes.len()
}

fn deleted(stick: &str, label: &str, serial: Option<u32>, name: &str) -> crate::Own {
    crate::Own::Deleted {
        stick: faraday_port::storage::StickId(t(stick)),
        label: t(label),
        serial,
        name: t(name),
    }
}

/// Invariant: A file deleted from a stick undoes the written slots whose copy it was (the stick's label and serial, the file's name ignoring case), in the flow shown and in the flows beside, a flow at Done going back to its Write card with one note; another file, or a stick of another serial, undoes nothing; a stick emptied undoes every slot written to it; where the stick in the machine is the one written, only its slot goes.
/// Regression: Zeroing's Deleted and Emptied had no taker, so a backup read Done after a file it wrote was deleted or its stick emptied.
/// Owner: app
#[test]
fn a_copy_gone_from_its_stick_undoes_its_slot_here_and_beside() {
    let mut f = done_on("A", "B");
    f.beside = vec![done_on("A", "C")];
    assert_eq!(gone(&mut f, deleted("id", "A", Some(7), "other.txt")), 0);
    assert_eq!(gone(&mut f, deleted("id", "A", None, "copy.asc")), 0);
    assert_eq!(f.step, Step::Done, "another file or stick leaves it");
    assert_eq!(gone(&mut f, deleted("id", "A", Some(7), "COPY.ASC")), 1);
    assert!(f.slots[0].written.is_none() && f.slots[1].written.is_some());
    assert_eq!(f.step, Step::Write);
    assert_eq!(f.shown(), Step::Write, "its Write card opens");
    let beside = &f.beside[0];
    assert!(beside.slots[0].written.is_none() && beside.slots[1].written.is_some());
    assert_eq!(beside.step, Step::Write, "the flow beside goes back too");

    // The whole partition emptied: every copy on it, whatever its name.
    let emptied = crate::Own::Emptied {
        stick: faraday_port::storage::StickId(t("gone")),
        label: t("B"),
        serial: Some(7),
    };
    assert_eq!(gone(&mut f, emptied), 1);
    assert!(f.slots[1].written.is_none());
    assert!(f.beside[0].slots[1].written.is_some(), "another stick's");

    // Two sticks of one label: the one in the machine is the one undone.
    let mut f = done_on("A", "A");
    if let Some(w) = f.slots[1].written.as_mut() {
        w.stick = t("other");
    }
    assert_eq!(gone(&mut f, deleted("other", "A", Some(7), "copy.asc")), 1);
    assert!(f.slots[0].written.is_some() && f.slots[1].written.is_none());
}

fn listed(label: &str, serial: Option<u32>) -> faraday_port::storage::StickInfo {
    faraday_port::storage::StickInfo {
        id: faraday_port::storage::StickId(t(label)),
        label: t(label),
        boot: false,
        serial,
        files: Vec::new(),
        vaults: Vec::new(),
        make: StickMake::default(),
    }
}

/// Invariant: The stick pills read the flow on screen: it uses as many sticks as it has places, asks for the first one not yet brought in at Bring in the sticks, lights a pill once a stick in reads as the one brought in for it, and asks for none once it is done.
/// Regression: Nothing told the pills which sticks the flow waits for, so a device drew none.
/// Owner: app
#[test]
fn the_flow_tells_the_pills_which_sticks_it_waits_for_and_which_are_in() {
    use crate::pills::SticksWanted;
    let mut f = places(2);
    f.step = Step::Sticks;
    assert_eq!(
        f.sticks_wanted(),
        Some(SticksWanted {
            count: 2,
            now: Some(2)
        })
    );
    assert!(
        f.sticks_in(&[listed("ONE", Some(7))]).is_empty(),
        "nothing brought in"
    );
    f.slots[0].bound = Some(bound("ONE"));
    assert_eq!(f.sticks_in(&[listed("ONE", Some(7))]), vec![2]);
    assert!(
        f.sticks_in(&[listed("ONE", Some(8))]).is_empty(),
        "another stick of that name"
    );
    assert_eq!(
        f.sticks_wanted().and_then(|w| w.now),
        Some(3),
        "the next waits"
    );
    f.step = Step::Done;
    assert_eq!(f.sticks_wanted(), None);
}
