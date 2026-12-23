//! A GPG key restored from its paperkey by the flow (`docs/GPG-PAPERKEY.md` §4.2): which flow a
//! public key shows, how long the lines typed back are held, and what the restored key waits for.
//! Every test goes through `route`, from the press on the public key or from the flow a lock
//! carried, its vault unlocked and its lines typed.

use faraday_app_test::{TestView, changed, seen, with_show};
use faraday_kernel::session::Done as SessionDone;
use faraday_kernel::shared::AnyChange;
use faraday_kernel::vaults::{self, Change as VaultChange, Done as VaultDone};
use faraday_kernel::{
    AtLock, Carried, Done, Feature, FileId, Flow, FlowMsg, Notice, StepFlow, route,
};
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_organisms::content::Block;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_port::storage::Carry;
use faraday_present::ShowFlow;

use crate::kind::{Kind, Step};
use crate::test_support::kept_gpg_restore_at_vaults;
use crate::{BackupFlow, LinePress, Own};

pub(super) type Run = Flow<BackupFlow>;
pub(super) type Msg = FlowMsg<Step, Own>;
pub(super) type Seen = faraday_app_test::Seen<Msg, <BackupFlow as Feature>::Out>;

/// The vault owner with the test vault open.
struct Owner(OpenVaults);

impl vaults::Read for Owner {
    fn open(&self) -> &OpenVaults {
        &self.0
    }

    fn current(&self) -> Option<VaultId> {
        None
    }

    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }
}

/// The app as the flow sees it: one vault open, its file in the Outbox.
pub(super) struct Around {
    pub(super) view: TestView,
    vault: VaultId,
}

impl Around {
    pub(super) fn new() -> Around {
        let (open, vault) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
        let view = TestView::device()
            .with_selftest_passed()
            .with_outbox_vault("a.kdbx")
            .with_vaults(Box::new(Owner(open)));
        Around { view, vault }
    }

    fn send(&self, f: &mut Run, m: Msg) -> Seen {
        let fx = seen(route::<BackupFlow>(f, m, &self.view.ctx()));
        assert!(fx.refused.is_empty(), "the press is taken");
        fx
    }

    pub(super) fn own(&self, f: &mut Run, m: Own) -> Seen {
        self.send(f, FlowMsg::Own(m))
    }

    /// The public key pressed in Files, its file read as the key to restore's certificate.
    fn choose(&self, f: &mut Run) {
        let mut fx = self.own(f, Own::Restore(FileId::minted(7)));
        let (asked, reply) = changed(fx.changes.remove(0));
        assert!(matches!(
            asked,
            AnyChange::Session(faraday_kernel::session::Change::ReadFile(_))
        ));
        let (cert, _) = the_key();
        let read = reply(Done::Session(SessionDone::ReadFile(Ok(Bytes::new(cert)))));
        let _ = self.send(f, read.0);
    }

    /// The flow a lock carried `f` as, at the next start.
    pub(super) fn started(&self, carried: &mut Carried) -> Run {
        <BackupFlow as Feature>::start(carried, &self.view.ctx()).0
    }

    /// A restore a lock carried at its Vaults card.
    fn at_vaults(&self) -> Run {
        let carry = Carry {
            inbox: Vec::new(),
            outbox: Vec::new(),
            kept: vec![kept_gpg_restore_at_vaults(&the_key().0, 1)],
        };
        self.started(&mut Carried::from_carry(carry, false).0)
    }

    /// Vault `v` of the plan tried with the vault file and its passphrase: the vault owner answers
    /// with the open vault.
    pub(super) fn unlock(&self, f: &mut Run, v: usize) {
        let _ = self.own(f, Own::UseFile(v, FileId::minted(0)));
        for c in faraday_testkit::VAULT_PASSPHRASE.chars() {
            let _ = self.own(f, Own::Key(key(Key::Char(c))));
        }
        let mut fx = self.own(f, Own::Unlock(v));
        let (_, reply) = changed(fx.changes.remove(0));
        let opened = reply(Done::Vaults(VaultDone::FlowUnlock(Ok(self.vault))));
        let _ = self.send(f, opened.0);
    }

    /// The same with its vault unlocked, at its Make card, the first `n` lines typed back.
    fn typed(&self, n: usize) -> Run {
        let mut f = self.at_vaults();
        self.unlock(&mut f, 0);
        let _ = self.send(&mut f, FlowMsg::Forward);
        assert_eq!(f.inner().at(), Step::Make);
        for line in the_key().1.lines().take(n) {
            for c in line.chars() {
                let _ = self.own(&mut f, Own::Line(LinePress::Key(key(Key::Char(c)))));
            }
            let _ = self.own(&mut f, Own::Line(LinePress::Next));
        }
        f
    }

    /// How many lines the Make card says are checked; none where it takes no line.
    fn checked(&self, f: &Run) -> Option<usize> {
        let cx = self.view.ctx();
        with_show(|show| {
            let blocks = f.inner().card(&cx.view, show).0;
            let checked = blocks.iter().filter(|b| matches!(b, Block::Good(_)));
            let checked = checked.count();
            let takes = blocks.iter().any(|b| matches!(b, Block::Field(_)));
            takes.then_some(checked)
        })
    }
}

/// The key restored: its public certificate and its paperkey.
fn the_key() -> (Vec<u8>, String) {
    faraday_testkit::gpg_to_restore().expect("the key to restore")
}

fn key(key: Key) -> Typed {
    Typed {
        key,
        by: KeyBy::Hardware,
    }
}

/// Invariant: A public key whose restore is unfinished shows that restore on the card it was left at, also after another flow was shown.
/// Regression: A second press on the public key began the restore again at its first card, so the vaults opened for it and its place were lost.
/// Owner: app
#[test]
fn a_public_key_shows_its_unfinished_restore() {
    let around = Around::new();
    let mut f = around.at_vaults();
    around.choose(&mut f);
    assert_eq!(f.inner().at(), Step::Vaults);
    let _ = around.own(&mut f, Own::Begin(Kind::SecureBoot));
    assert_eq!(f.inner().at(), Step::Where, "another flow is shown");
    around.choose(&mut f);
    assert_eq!(f.inner().at(), Step::Vaults);
}

/// Invariant: Make a GPG key over an unfinished restore begins a flow of its own at Where, and the restore stays where it was.
/// Regression: The GPG key tile resumed a restore as if it made a key.
/// Owner: app
#[test]
fn make_a_gpg_key_begins_beside_a_restore() {
    let around = Around::new();
    let mut f = around.at_vaults();
    let _ = around.own(&mut f, Own::Begin(Kind::Gpg));
    assert_eq!(f.inner().at(), Step::Where);
    around.choose(&mut f);
    assert_eq!(f.inner().at(), Step::Vaults);
}

/// Invariant: A lock carries a restore with its public key: at the next start that key chosen again shows the restore on the card it resumes at.
/// Regression: The lock dropped the public key, so the flow came back as one that makes another key.
/// Owner: app
#[test]
fn a_lock_carries_a_restore_with_its_public_key() {
    let around = Around::new();
    let mut f = around.typed(1);
    let mut carried = Carried::empty();
    f.at_lock();
    <BackupFlow as Feature>::carry(&mut f, &mut carried);
    let mut f = around.started(&mut carried);
    // Not Where, at which a new restore of the key would begin.
    let at = f.inner().at();
    assert_ne!(at, Step::Where);
    around.choose(&mut f);
    assert_eq!(f.inner().at(), at);
}

/// Invariant: The paperkey's lines typed back are forgotten where another flow is shown, at a lock and at Cancel: nothing typed is held, and the restore shown again asks for line 1.
/// Regression: A line of a private key stayed in the state of a flow put away.
/// Owner: app
#[test]
fn a_restores_lines_are_forgotten_with_their_flow() {
    let around = Around::new();
    let typed = || {
        let f = around.typed(1);
        assert_eq!(around.checked(&f), Some(1));
        assert!(f.holds().typed, "line 1 is held");
        f
    };

    let mut f = typed();
    let _ = around.own(&mut f, Own::Begin(Kind::SecureBoot));
    assert!(!f.holds().typed, "another flow is shown");
    around.choose(&mut f);
    assert_eq!(around.checked(&f), Some(0));

    // A lock that stopped at the seal: the flow stays, its lines gone.
    let mut f = typed();
    f.at_lock();
    assert!(!f.holds().typed, "a lock");
    let _ = <BackupFlow as Feature>::notice(&mut f, &Notice::LockStopped, &around.view.ctx());
    assert_eq!(around.checked(&f), Some(0));

    let mut f = typed();
    let _ = around.send(&mut f, FlowMsg::Cancel);
    assert!(!f.holds().typed, "Cancel");
}

/// Invariant: Restore the key asks one write into the plan's vaults; answered as written, the flow is at its Lock card and holds none of the paperkey's lines.
/// Regression: The lines of a private key stayed in the flow's state once its key was in the vaults.
/// Owner: app
#[test]
fn a_restored_keys_lines_are_forgotten_once_it_is_kept() {
    let around = Around::new();
    let mut f = around.typed(usize::MAX);
    assert!(f.holds().typed);
    restore(&around, &mut f);
    assert_eq!(f.inner().at(), Step::Lock);
    assert!(!f.holds().typed);
}

/// Restore the key pressed and the vault owner's answer: written into every vault.
fn restore(around: &Around, f: &mut Run) {
    let mut fx = around.send(f, FlowMsg::Forward);
    let (asked, reply) = changed(fx.changes.remove(0));
    let AnyChange::Vaults(VaultChange::PutEvery(put)) = asked else {
        panic!("a write into the vaults")
    };
    assert_eq!(put.vaults, vec![around.vault]);
    let _ = around.send(f, reply(Done::Vaults(VaultDone::PutEvery(Ok(())))).0);
}

/// Invariant: A key restored from its paperkey waits for no backup, so it signs at once, and Cancel asks nothing first.
/// Regression: A key restored was refused its signing until its sticks were written, as a key just made is.
/// Owner: app
#[test]
fn a_restored_key_waits_for_no_backup() {
    let around = Around::new();
    let mut f = around.typed(usize::MAX);
    restore(&around, &mut f);
    assert!(f.inner().gpg_backups().is_empty());
    let fx = around.send(&mut f, FlowMsg::Cancel);
    assert_eq!(fx.outs.len(), 1, "the flow is left at once");
}
