//! Back up begun again on a wallet whose backup flow is past its lock: the flow answers with the
//! marks Back up handed it at Lock and write (`docs/BACKUP-FLOW.md` §10.2, §15.8).

use faraday_app_test::{TestView, seen};
use faraday_kernel::{StepFlow, WalletId};
use faraday_text::Text;

use crate::kept_tests::wallet_made;
use crate::kind::{Kind, Step};
use crate::sticks::Sealed;
use crate::{BackupFlow, Out, Own};

/// Vault `vault` of the plan, sealed whole.
fn sealed(vault: usize) -> Sealed {
    Sealed {
        vault,
        name: Text::of("home.kdbx"),
        len: 1,
        sha: [1; 32],
    }
}

fn begun(f: &mut BackupFlow, checksum: &str) -> Vec<Out> {
    let view = TestView::device();
    seen(f.own(
        Own::BackUpBegun {
            wallet: WalletId::minted(3),
            checksum: Text::of(checksum),
        },
        &view.ctx(),
    ))
    .outs
}

/// Invariant: The marks a flow past its lock gives back name the vaults the lock sealed whole, and not one sealed without something the plan puts in it.
/// Regression: The item of such a vault read done past the lock, and a done item has no Save into, so nothing put back the passphrase or the share the vault had lost.
/// Owner: app
#[test]
fn a_vault_sealed_without_something_is_to_do_again() {
    let mut f = wallet_made();
    let made = f.wallet.as_ref().map(|w| w.marks.vaults.clone());
    assert_eq!(made, Some(vec![0, 1]));
    f.sealing = vec![sealed(0)];
    let out = begun(&mut f, "qwer1234");
    let [Out::MarksKept { marks, .. }] = out.as_slice() else {
        panic!("the marks")
    };
    assert_eq!(marks.vaults, vec![0]);
}

/// Invariant: Back up begun on a wallet whose flow (shown or beside the one shown) is past its lock gets that flow's marks back, for that wallet; a flow of another wallet, or one written to the end, answers nothing, and the flow's step does not move.
/// Regression: The marks the flow carried across the lock were read by no one, so Back up begun after the lock asked again for every item done before Lock and write.
/// Owner: app
#[test]
fn the_flow_past_its_lock_gives_back_its_marks() {
    let mut f = wallet_made();
    f.sealing = [0, 1].map(sealed).into();
    let marks = f.wallet.as_ref().map(|w| w.marks.clone());
    assert!(matches!(
        begun(&mut f, "qwer1234").as_slice(),
        [Out::MarksKept { wallet, marks: m }]
            if *wallet == WalletId::minted(3) && Some(&**m) == marks.as_ref()
    ));
    assert_eq!(f.step, Step::Write);
    assert!(begun(&mut f, "zxcv5678").is_empty());
    // Beside a flow of another kind shown, it answers the same.
    let mut shown = BackupFlow::new(Kind::Gpg);
    shown.beside = vec![wallet_made()];
    assert!(matches!(
        begun(&mut shown, "qwer1234").as_slice(),
        [Out::MarksKept { .. }]
    ));
    // Written to the end, it is past nothing.
    let mut done = wallet_made();
    done.step = Step::Done;
    assert!(begun(&mut done, "qwer1234").is_empty());
}
