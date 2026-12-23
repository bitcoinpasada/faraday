//! The round's **Copy the key** of a GPG key and of Secure Boot keys (`main`'s `flow_copy_key`):
//! from any open vault of the plan that holds the key, into the open ones that do not.

use faraday_app_test::{TestView, seen};
use faraday_crypto::Zeroizing;
use faraday_kernel::{Carried, Onward, StepFlow};
use faraday_keys::gpg;
use faraday_keys::vault::{VaultId, sb_field};
use faraday_port::bytes::Bytes;
use faraday_port::storage::Carry;
use faraday_testkit::open_vault_of;
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::kind;

use crate::kind::{Kind, Step};
use crate::make::{MakeWhy, hex};
use crate::tests::sealed_vaults::Owner;
use crate::{BackupFlow, Own, Refusal};

/// One vault open, holding the key of `of` where `held`: the view, the vault, its identifier and
/// what the key is known by.
fn vault(of: Kind, held: bool) -> (TestView, VaultId, [u8; 32], Vec<u8>) {
    let (mut open, id) = open_vault_of(Vec::new()).expect("a vault");
    let known = if of == Kind::Gpg {
        let (primary, subkey) = (Zeroizing::new([0x31; 32]), Zeroizing::new([0x42; 32]));
        let made = gpg::create(&primary, &subkey, 1_700_000_000, Text::of("Test"), 0);
        if held {
            assert!(open.insert(id, &made.key).is_some());
        }
        made.facts.fingerprint.to_vec()
    } else {
        let owner = [0x0c; 16];
        if held {
            let keys = Record::new(kind::SECURE_BOOT).with(sb_field::OWNER, &owner);
            assert!(open.insert(id, keys).is_some());
        }
        owner.to_vec()
    };
    let salt = open.vault_id(id).expect("its identifier");
    let owner = Owner {
        open,
        sealed: Vec::new(),
    };
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(owner));
    (view, id, salt, known)
}

/// The next start, `f`'s vault unlocked again.
fn after_a_lock(mut f: BackupFlow, view: &TestView, opened: ([u8; 32], VaultId)) -> BackupFlow {
    let mut carried = Carried::empty();
    f.carry(&mut carried);
    let mut f = BackupFlow::start(&mut carried, &view.ctx()).0;
    f.live.opened = vec![opened];
    f
}

/// Invariant: A key whose flow did not read after a lock, its hold alone kept, is not made again: Make is refused, and past a lock Copy the key finds it in a vault of the plan that holds it and goes on to the Lock card with nothing written twice, for a GPG key and for Secure Boot keys.
/// Regression: Copy the key asked for a vault to be unlocked every time, as the flow knew of none that held the key; and Make put new Secure Boot keys in the old ones' place, whose wait was gone.
/// Owner: app
#[test]
fn a_key_known_by_its_hold_alone_is_copied_and_not_made() {
    for of in [Kind::Gpg, Kind::SecureBoot] {
        let (view, id, salt, known) = vault(of, true);
        let line = format!("{}\t{}\tTest\t\t\n", of.code(), hex(&known).as_str());
        let carry = Carry {
            inbox: Vec::new(),
            outbox: Vec::new(),
            kept: vec![(Text::of("backup_flow.holds"), Bytes::new(line.into_bytes()))],
        };
        let mut carried = Carried::from_carry(carry, false).0;
        let mut f = BackupFlow::start(&mut carried, &view.ctx()).0;
        let _ = f.own(Own::Resume(of, known), &view.ctx());
        assert_eq!((f.kind, f.step, f.made), (of, Step::Where, true));
        // The plan's vault is one the person has, that holds the key, and its sticks are read.
        f.plan.vaults[0].existing = true;
        f.plan.vaults[0].salt = Some(salt);
        f.plan.vaults[0].file = Some(Text::of("a.kdbx"));
        f.live.opened = vec![(salt, id)];
        f.step = Step::Vaults;
        f.live.open = None;

        assert!(f.forward(&view.ctx()).is_ok());
        assert_eq!(f.step, Step::Make);
        let refused = f.onward(&view.ctx().view);
        assert!(matches!(refused, Onward::Refused(Refusal::Waiting)));
        assert!(f.forward(&view.ctx()).is_err());
        assert!(!f.live.wait.live(), "nothing is being made");

        let mut f = after_a_lock(f, &view, (salt, id));
        assert_eq!((f.step, f.adding), (Step::Vaults, true));
        assert!(f.forward(&view.ctx()).is_ok());
        let fx = seen(f.forward(&view.ctx()).expect("Copy the key goes"));
        assert!(fx.changes.is_empty(), "the vault holds the key");
        assert_eq!((f.step, f.adding), (Step::Lock, false));
        assert_eq!(f.made_in, vec![0]);
    }
}

/// Invariant: Copy the key with the key in no open vault of the plan writes nothing, stays on its card and asks for a vault to be unlocked.
/// Regression: The flow would go on to the lock as if the key were in the vault, and count a file without it as its backup.
/// Owner: app
#[test]
fn a_key_no_open_vault_holds_is_not_copied() {
    for of in [Kind::Gpg, Kind::SecureBoot] {
        let (view, id, salt, known) = vault(of, false);
        let mut f = BackupFlow::new(of);
        f.made = true;
        f.made_in = vec![0];
        f.adding = true;
        f.subject = Some(crate::sticks::Subject {
            id: hex(&known),
            name: Text::of("Test"),
        });
        f.plan.vaults[0].salt = Some(salt);
        f.live.opened = vec![(salt, id)];
        f.step = Step::Make;
        let fx = seen(f.forward(&view.ctx()).expect("the press is taken"));
        assert!(fx.changes.is_empty());
        assert_eq!((f.step, f.adding), (Step::Make, true));
        assert!(matches!(f.live.make_why, Some(MakeWhy::NoCopy)));
    }
}
