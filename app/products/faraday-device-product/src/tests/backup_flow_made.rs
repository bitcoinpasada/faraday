//! A GPG key or Secure Boot keys made on the backup flow's Make card, and what stands around the
//! making (BACKUP-FLOW §4.4, §9): Lock and write comes back on Write, for the vaults that hold the
//! key; a plan changed under the making or before it puts the key into no vault taken out of it;
//! a stick in refuses Make; a vault that refuses the keys leaves nothing in the Outbox; and Cancel
//! or a lock while the keys are made leaves none behind. What is in a vault is read out of the
//! file the lock sealed, or off the stick.
//!
//! Each test makes keys through the whole app, so each takes over a second.

use std::cell::Cell;
use std::path::Path;

use faraday_backup_flow::test_support::{kept_gpg_at_vaults, kept_secure_boot_in};
use faraday_backup_flow::{Entry, Press as B, Step};
use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_port::bytes::Bytes;
use faraday_port::event::{Input, Key};
use faraday_port::storage::Carry;
use faraday_present::FlowPress;
use faraday_runtime::Workers;
use faraday_strings::EN;
use faraday_text::Text;

use super::backup_flow_make::{
    at_the_vaults_card, flow, forward, in_vault, is_own, keep_the_time, own, press,
    two_vault_files, type_in, unlock,
};
use super::backup_flow_way_in::{backup_flow_page, drawn, lock_now, started_given};
use super::backup_key_sticks::{
    Stick, every_stick_written, files_ending, holds, the_key, vault_on, vault_under, vaults_kept,
};
use super::secure_boot_keys::{reads, to_vaults, waits_in_the_outbox};
use super::{Contents, Run, contents, files_press, go_to, open_the_vault};
use crate::{AppPress, Press};

/// A flow of `vaults` vaults as a lock kept it at its Vaults card: a GPG key's, Secure Boot keys'.
type KeptFlow = fn(usize) -> (Text, Bytes);
pub(super) const KINDS: [KeptFlow; 2] = [kept_gpg_at_vaults, kept_secure_boot_in];

thread_local! {
    /// While set, a finished job's answer waits: the test acts as a person does while the keys
    /// are still being made.
    static HELD: Cell<bool> = const { Cell::new(false) };
}

/// Whether the answers of this test's jobs wait now.
pub(super) fn answers_wait() -> bool {
    HELD.get()
}

/// The vaults unlocked, then the Make card, ready to make the key.
fn at_make(run: &mut Run, vaults: usize) {
    for v in 0..vaults {
        unlock(run, v, v);
        until(run, "the vault is unlocked", |run| {
            !run.draws_where(is_own(|b| matches!(b, B::Unlock(_))))
                && !drawn(run, EN.backup_flow_unlocking)
        });
    }
    named(run);
}

/// From the Vaults card, every vault open: the key named "Test owner" and the time kept, at the
/// Make card, where Make makes the key.
fn named(run: &mut Run) {
    forward(run);
    type_in(run, Entry::Name, "Test owner");
    forward(run);
    keep_the_time(run);
}

/// The flow `kept` of `vaults` vaults at its Make card, ready to make the key.
pub(super) fn ready(kept: KeptFlow, vaults: usize) -> Run {
    let mut run = at_the_vaults_card(kept(vaults));
    at_make(&mut run, vaults);
    run
}

/// Waits for `is` while the jobs run on their threads.
pub(super) fn until(run: &mut Run, what: &str, is: impl Fn(&Run) -> bool) {
    for _ in 0..6_000 {
        run.rest();
        if is(run) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("{what}: {:?}", run.texts());
}

/// The flow `kept` of two vaults, Make pressed and the key still being made.
fn being_made(kept: KeptFlow) -> Run {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(480, 640, 286);
    fixtures.randomness([7; 32]);
    fixtures.carrying(two_vault_files(kept(2)));
    let mut run = Run::start_on(Workers::Threads, fixtures, 480, 640);
    run.watch_text();
    assert_eq!(run.page(), backup_flow_page(), "the kept flow opens");
    at_make(&mut run, 2);
    HELD.set(true);
    forward(&mut run);
    assert!(!at_lock(&run), "the key is still being made");
    run
}

/// From here on a finished job's answer waits, until [`the_answer_comes`].
pub(super) fn answers_are_held() {
    HELD.set(true);
}

/// The keys come, or what a lock or a Cancel left of them.
pub(super) fn the_answer_comes() {
    HELD.set(false);
}

/// The flow stands at its Lock card: the key is made and in the vaults.
fn at_lock(run: &Run) -> bool {
    drawn(run, EN.backup_flow_lock_and_write)
}

/// A card of Your choices pressed, as a person goes back to it.
fn open_card(run: &mut Run, step: Step) {
    let card = flow(FlowPress::Open(step));
    if !run.draws_where(|p| *p == card) {
        run.touch(&flow(FlowPress::ChoicesOpen));
        run.rest();
    }
    run.touch(&card);
    run.rest();
}

/// Back, until the flow is on the screen again.
fn back_to_the_flow(run: &mut Run) {
    for _ in 0..8 {
        if run.page() == backup_flow_page() {
            return;
        }
        run.input(Input::Back);
        run.rest();
    }
    panic!("Back leads to the flow: {:?}", run.texts());
}

/// How many vaults the plan has, by the rows of its Sticks and vaults card.
fn planned(run: &mut Run, n: usize) -> bool {
    reads(run, &EN.backup_flow_vault_n.replace("{}", &n.to_string()))
}

/// Invariant: After Lock and write a key's flow opens on its Write card at the next start and writes every stick of the plan: each vault file read off its stick holds the key just made, whole and the same in every vault, for a GPG key and for Secure Boot keys, in one vault at two places and in two. The GPG key's public key is on one stick; the three enrolment files are on the last stick, of these very keys, and on no other.
/// Regression: The flow did not know what the lock had sealed the vaults as, so the next start took it back to Vaults to add the key again; or the backup read Written with a vault sealed without the key, or with a public file on no stick.
/// Owner: app
#[test]
fn after_lock_and_write_every_stick_holds_the_key() {
    for (kind, vaults) in [(0, 2), (1, 1), (1, 2)] {
        let mut run = ready(KINDS[kind], vaults);
        forward(&mut run);
        assert!(at_lock(&run), "the key is made: {:?}", run.texts());
        forward(&mut run);
        let sticks = every_stick_written(&run, &["one", "two"]);
        if kind == 0 {
            the_gpg_key_is_on(&sticks);
        } else {
            the_secure_boot_keys_are_on(&sticks);
        }
    }
}

/// Invariant: A vault added to the plan once the key is made, and taken off again, leaves the backup as it was: Lock and write opens on Write at the next start and every stick is written with the key, for a GPG key and for Secure Boot keys.
/// Regression: The round begun for the vault went on with none to fill, so Lock and write led back to Vaults every time and no stick was ever written.
/// Owner: app
#[test]
fn a_vault_added_and_taken_off_again_leaves_the_backup_to_write() {
    for (kind, kept) in KINDS.into_iter().enumerate() {
        let mut run = ready(kept, 1);
        forward(&mut run);
        assert!(at_lock(&run), "the key is made: {:?}", run.texts());
        for more in [true, false] {
            open_card(&mut run, Step::Where);
            press(&mut run, B::Vaults(more));
            forward(&mut run);
            assert_eq!(at_lock(&run), !more, "{:?}", run.texts());
        }
        forward(&mut run);
        let sticks = every_stick_written(&run, &["one", "two"]);
        if kind == 0 {
            the_gpg_key_is_on(&sticks);
        } else {
            the_secure_boot_keys_are_on(&sticks);
        }
    }
}

/// The GPG key named "Test owner" is in the vault of each of `sticks`, and its public key on one.
fn the_gpg_key_is_on(sticks: &[Stick]) {
    let keys: Vec<String> = sticks
        .iter()
        .map(|s| {
            let vault = vault_on(s);
            let made: Vec<_> = vault.iter().filter(|l| l.contains(" Test owner")).collect();
            assert_eq!(made.len(), 1, "{vault:?}");
            made[0].clone()
        })
        .collect();
    assert_eq!(keys[0], keys[1], "one key in both vaults");
    let public: Vec<_> = sticks
        .iter()
        .flat_map(|s| files_ending(s, ".asc"))
        .collect();
    assert_eq!(public.len(), 1, "the public key is on one stick");
    let cert = faraday_pgp::Certificate::read(&public[0].1).expect("a public key");
    let print: String = cert
        .fingerprint()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let key = format!("gpg {print} Test owner");
    assert!(keys[0].starts_with(&key), "{keys:?} is not {key}");
}

/// The same Secure Boot keys are in the vault of each of `sticks`, and their enrolment files on the
/// last alone.
fn the_secure_boot_keys_are_on(sticks: &[Stick]) {
    let vaults: Vec<_> = sticks.iter().map(vault_on).collect();
    let keys = the_key(&vaults[0], "secure boot ");
    assert_eq!(keys, the_key(&vaults[1], "secure boot "), "the same keys");
    assert_eq!(
        files_ending(&sticks[0], ".auth").len(),
        0,
        "not before the last"
    );
    let certs = keys.trim_start_matches("secure boot ").split(' ');
    for (cert, name) in certs.zip(["PK.auth", "KEK.auth", "db.auth"]) {
        let file = files_ending(&sticks[1], name);
        assert_eq!(file.len(), 1, "{name} is on the last stick");
        assert!(holds(&file[0].1, cert), "{name} enrols this key");
    }
}

/// Invariant: A vault sealed by itself after the key went in (its passphrase changed) counts as sealed with the key: after Lock and write, which has nothing to seal, both its sticks are written, each with the vault under its new passphrase and the keys in it.
/// Regression: Only what the lock itself sealed was known, so a vault sealed before it sent the flow back to Vaults; or the sticks got the file from before the change.
/// Owner: app
#[test]
fn a_vault_sealed_before_the_lock_is_written() {
    let mut run = ready(kept_secure_boot_in, 1);
    forward(&mut run);
    assert!(at_lock(&run), "the keys are made: {:?}", run.texts());
    to_vaults(&mut run);
    open_the_vault(&mut run);
    run.rest();
    super::vault_rekey::changed(&mut run, false);
    back_to_the_flow(&mut run);
    assert!(at_lock(&run), "Back to the flow: {:?}", run.texts());
    forward(&mut run);
    for stick in every_stick_written(&run, &["one", "two"]) {
        // Under the new passphrase, which the old no longer opens.
        let vault = vault_under(&stick, "a new passphrase");
        let _ = the_key(&vault, "secure boot ");
    }
}

/// Invariant: While the keys are being made the plan does not change: Vaults − is refused, and the keys then go into the plan's two vaults, which the plan still has.
/// Regression: Vaults − was taken while the keys were being made, and the keys went into the vault taken out of the plan too, named as the plan's Vault 2.
/// Owner: app
#[test]
fn the_plan_does_not_change_while_the_keys_are_made() {
    let mut run = being_made(kept_secure_boot_in);
    open_card(&mut run, Step::Where);
    run.touch(&own(B::Vaults(false)));
    run.rest();
    assert!(
        reads(&mut run, EN.backup_flow_making),
        "the press says why: {:?}",
        run.texts()
    );
    the_answer_comes();
    until(&mut run, "the keys are made", at_lock);
    open_card(&mut run, Step::Make);
    assert!(
        reads(&mut run, &in_vault(1)) && reads(&mut run, &in_vault(2)),
        "the keys are in both: {:?}",
        run.texts()
    );
    open_card(&mut run, Step::Where);
    assert!(planned(&mut run, 2), "the plan has both: {:?}", run.texts());
}

/// Invariant: A vault taken out of the plan is not the one that takes its number: with Vaults − then Vaults + pressed at Make, the new Vault 2 is not open, so Make is refused until it is unlocked, and no key is made.
/// Regression: The new Vault 2 counted as open through the vault taken away, and Make wrote the private keys into that vault.
/// Owner: app
#[test]
fn a_new_vault_is_not_the_one_taken_away() {
    for kept in KINDS {
        let mut run = ready(kept, 2);
        open_card(&mut run, Step::Where);
        press(&mut run, B::Vaults(false));
        press(&mut run, B::Vaults(true));
        open_card(&mut run, Step::Make);
        forward(&mut run);
        assert!(
            reads(&mut run, EN.backup_flow_unlock_first),
            "Vault 2 is to be unlocked first: {:?}",
            run.texts()
        );
        assert!(!at_lock(&run), "nothing is made: {:?}", run.texts());
    }
}

/// How many GPG and Secure Boot keys a sealed vault holds.
fn keys_in(vault: &[String]) -> usize {
    let key = |l: &&String| l.starts_with("gpg ") || l.starts_with("secure boot ");
    vault.iter().filter(key).count()
}

/// How many keys of the contents' `kind` each of the `N` open vaults lists, in the order of their
/// tabs; one vault open alone has no tabs.
pub(super) fn keys_listed<const N: usize>(run: &mut Run, kind: usize) -> [usize; N] {
    to_vaults(run);
    open_the_vault(run);
    run.rest();
    core::array::from_fn(|v| {
        if N > 1 {
            run.touch_where(contents(move |c| matches!(c, Contents::Tab(t) if *t == v)));
            run.rest();
        }
        let of_kind = contents(move |c| matches!(c, Contents::Kind(k) if *k == kind));
        run.scroll_where(&of_kind);
        // A kind the vault holds nothing of has no row.
        if !run.draws_where(&of_kind) {
            return 0;
        }
        run.touch_where(&of_kind);
        run.rest();
        let mut items: Vec<Press> = Vec::new();
        run.down_the_page(24, |run| {
            for h in run.runtime.hits() {
                if contents(|c| matches!(c, Contents::Item(_)))(&h.press)
                    && !items.contains(&h.press)
                {
                    items.push(h.press.clone());
                }
            }
            false
        });
        items.len()
    })
}

/// Invariant: A vault taken out of the plan after the key was made in it no longer lists the key, nor does its file as the next lock seals it, and the vault still in the plan does both, for a GPG key and for Secure Boot keys; another key of the person's there stays.
/// Regression: The vault taken out kept the key until the next lock, which sealed a copy of it into that vault.
/// Owner: app
#[test]
fn a_vault_taken_out_after_the_key_is_made_loses_it() {
    // gpg.kdbx, the second vault, holds a GPG key of its own.
    for (kept, kind, own) in [(KINDS[0], 4, 1), (KINDS[1], 5, 0)] {
        let mut run = ready(kept, 2);
        forward(&mut run);
        assert!(at_lock(&run), "the key is made: {:?}", run.texts());
        assert_eq!(keys_listed(&mut run, kind), [1, 1 + own]);
        back_to_the_flow(&mut run);
        open_card(&mut run, Step::Where);
        press(&mut run, B::Vaults(false));
        assert_eq!(keys_listed(&mut run, kind), [1, own]);
        // And none is sealed into it.
        lock_now(&mut run);
        let sealed: Vec<_> = vaults_kept(&run).iter().map(|v| keys_in(v)).collect();
        assert_eq!(sealed, [1, 1], "gpg.kdbx holds its own key alone");
    }
}

/// Invariant: With a stick in, Make is refused by its button and by Enter in the owner's field, and says to pull the stick; once it is out, Make makes the key.
/// Regression: The private keys were made and written into the open vaults with a stick in the machine.
/// Owner: app
#[test]
fn make_waits_for_the_stick_to_be_pulled() {
    for kept in KINDS {
        let mut run = ready(kept, 1);
        stick(&mut run, true);
        if run.sheets() > 0 {
            run.touch(&Press::App(AppPress::Device(faraday_device::Press::Power(
                faraday_power::Press::Away,
            ))));
            run.rest();
        }
        forward(&mut run);
        assert!(
            reads(&mut run, EN.backup_flow_pull_to_unlock_toast),
            "the button says why: {:?}",
            run.texts()
        );
        assert!(!at_lock(&run), "nothing is made by the button");
        enter(&mut run);
        assert!(
            !at_lock(&run),
            "nothing is made by Enter: {:?}",
            run.texts()
        );
        stick(&mut run, false);
        forward(&mut run);
        assert!(at_lock(&run), "made with the stick out: {:?}", run.texts());
    }
}

/// A stick put in, or pulled.
fn stick(run: &mut Run, put_in: bool) {
    run.fixtures.input(&[Scripted::Unreadable(put_in)]);
    run.settle();
    run.rest();
}

/// Enter in the owner's field.
fn enter(run: &mut Run) {
    run.touch_where(is_own(|b| {
        matches!(b, B::Entry(Entry::Name) | B::EntryAt(Entry::Name, _))
    }));
    run.rest();
    run.input(Input::Key(Key::Enter));
    run.rest();
}

/// Whether Files lists `name` among what waits in Faraday.
fn in_files(run: &mut Run, name: &str) -> bool {
    go_to(run, faraday_device::Page::FILES, faraday_home::Place::Files);
    run.rest();
    let tab = files_press(|f| matches!(f, faraday_files_area::FilesPress::Tab(false)));
    if run.draws_where(&tab) {
        run.touch_where(&tab);
        run.rest();
    }
    reads(run, name)
}

/// Invariant: Where one vault of the plan takes no change, the Secure Boot keys go into none: the flow stays at Make, says which vault refused, and no enrolment file waits in the Outbox.
/// Regression: The enrolment files of keys that no vault holds were put in the Outbox, to be enrolled in a computer whose keys were gone.
/// Owner: app
#[test]
fn keys_a_vault_refuses_leave_nothing_in_the_outbox() {
    let file = |name: &str, bytes: Vec<u8>| (Text::of(name), Bytes::new(bytes));
    let carry = Carry {
        inbox: Vec::new(),
        outbox: vec![
            file(
                "test.kdbx",
                faraday_testkit::test_vault().unwrap_or_default(),
            ),
            file(
                "old.kdbx",
                faraday_testkit::read_only_vault().unwrap_or_default(),
            ),
        ],
        kept: vec![kept_secure_boot_in(2)],
    };
    let mut run = started_given(carry, Some([7; 32]));
    at_make(&mut run, 2);
    forward(&mut run);
    assert!(!at_lock(&run), "nothing is made: {:?}", run.texts());
    assert!(
        drawn(&run, EN.backup_flow_not_made),
        "the flow stays at Make: {:?}",
        run.texts()
    );
    // Off the field, whose keyboard stands over the navigation.
    run.input(Input::Back);
    run.rest();
    assert!(in_files(&mut run, "test.kdbx"), "Files lists the Outbox");
    for name in ["PK.auth", "KEK.auth", "db.auth"] {
        assert!(!in_files(&mut run, name), "{name}: {:?}", run.texts());
    }
    lock_now(&mut run);
    no_vault_holds_a_key(&run);
}

/// The lock of `run` kept the vaults, each whole, and no GPG or Secure Boot key in any.
fn no_vault_holds_a_key(run: &Run) {
    let vaults = vaults_kept(run);
    assert!(!vaults[0].is_empty(), "test.kdbx holds what it held");
    let keys: Vec<_> = vaults.iter().map(|v| keys_in(v)).collect();
    assert_eq!(keys, vec![0; keys.len()]);
}

/// Whether the flow on the screen offers Cancel, on its bar or in the ⋮ menu.
pub(super) fn cancel_offered(run: &mut Run) -> bool {
    let cancel = |p: &Press| *p == flow(FlowPress::Cancel);
    if run.draws_where(cancel) {
        return true;
    }
    let more = Press::App(AppPress::More);
    if !run.draws_where(|p| *p == more) {
        return false;
    }
    run.touch(&more);
    run.rest();
    let offered = run.draws_where(cancel);
    run.input(Input::Back);
    run.rest();
    offered
}

/// Invariant: A backup flow offers Cancel until its key is made, and none from then on: it ends only by finishing.
/// Regression: Cancel was offered for a made key and took the flow away, so nothing was left to write its sticks or to release it, and its vaults said the backup was done.
/// Owner: app
#[test]
fn a_flow_whose_key_is_made_offers_no_cancel() {
    let mut run = ready(kept_secure_boot_in, 2);
    assert!(cancel_offered(&mut run), "{:?}", run.texts());
    forward(&mut run);
    assert!(at_lock(&run), "{:?}", run.texts());
    assert!(!cancel_offered(&mut run), "{:?}", run.texts());
}

/// Invariant: Cancel while the keys are being made ends the flow: the keys that come after go into no vault and no enrolment file waits in the Outbox.
/// Regression: The answer of a making given up was taken by the flow begun after it, whose count of tickets started again from nothing.
/// Owner: app
#[test]
fn cancel_while_the_keys_are_made_leaves_none() {
    let mut run = being_made(kept_secure_boot_in);
    let cancel = flow(FlowPress::Cancel);
    if !run.draws_where(|p| *p == cancel) {
        run.touch(&Press::App(AppPress::More));
        run.rest();
    }
    run.touch(&cancel);
    run.rest();
    assert_ne!(run.page(), backup_flow_page(), "the flow is left");
    the_answer_comes();
    std::thread::sleep(std::time::Duration::from_millis(500));
    run.rest();
    assert!(in_files(&mut run, "test.kdbx"), "Files lists the Outbox");
    assert!(!in_files(&mut run, "PK.auth"), "{:?}", run.texts());
    assert_ne!(run.page(), backup_flow_page(), "nothing brings it back");
    lock_now(&mut run);
    until(&mut run, "the lock", |run| run.fixtures.kept().is_some());
    // gpg.kdbx holds a key of its own.
    let keys: Vec<_> = vaults_kept(&run).iter().map(|v| keys_in(v)).collect();
    assert_eq!(keys, [0, 1], "no key made after Cancel is in a vault");
}

/// Invariant: A lock while the keys are being made makes none: the next start is at the flow's Vaults card, with no enrolment file, and the keys can be made from there.
/// Regression: Untested: a lock in the middle could have left enrolment files of keys no vault holds, or a Make card that waits for an answer that never comes.
/// Owner: app
#[test]
fn a_lock_while_the_keys_are_made_makes_none() {
    let mut run = being_made(kept_secure_boot_in);
    lock_now(&mut run);
    the_answer_comes();
    for _ in 0..6_000 {
        run.settle();
        if run.fixtures.kept().is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let kept = run.fixtures.kept().expect("the lock kept the carry");
    assert!(
        kept.outbox.iter().all(|(n, _)| !n.ends_with(".auth")),
        "no enrolment file"
    );
    let keys: Vec<_> = vaults_kept(&run).iter().map(|v| keys_in(v)).collect();
    assert_eq!(keys, [0, 1], "no key half made is in a vault");
    let copy = |files: &[(Text, Bytes)]| -> Vec<(Text, Bytes)> {
        files
            .iter()
            .map(|(n, b)| (n.clone(), Bytes::new(b.expose().clone())))
            .collect()
    };
    let carry = Carry {
        inbox: copy(&kept.inbox),
        outbox: copy(&kept.outbox),
        kept: copy(&kept.kept),
    };
    let mut next = started_given(carry, Some([7; 32]));
    assert_eq!(next.page(), backup_flow_page(), "the flow comes back");
    for v in 0..2 {
        // The flow knows each vault's file since its first unlock.
        press(&mut next, B::Open(v));
        next.typed("test vault");
        press(&mut next, B::Unlock(v));
    }
    forward(&mut next);
    type_in(&mut next, Entry::Name, "Test owner");
    // The time the person kept came over the lock.
    forward(&mut next);
    assert!(at_lock(&next), "the keys are made: {:?}", next.texts());
    waits_in_the_outbox(&mut next, &["PK.auth"]);
}
