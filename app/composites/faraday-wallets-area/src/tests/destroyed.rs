//! I destroyed it on a kept old part, from the wallet's chart (F285): the vaults' plan and the
//! wallet's Backups record lose the part, and nothing else of the plan.

use faraday_app_test::{TestView, changed, seen};
use faraday_bip::keys::Network;
use faraday_kernel::shared::{AnyChange, Done};
use faraday_kernel::vaults::{self, PlanChange, PlanRefusal};
use faraday_kernel::{Carried, Edits, Feature, WalletId};
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_plan::{At, Edit, What};
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::{Msg, Wallets};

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

/// The first seed's words and an old part of it at the first place, and at the second the
/// passphrase of a key that is not loaded.
const PLAN: &str = "seeds 1000\nplaces 3\nsplit 1\nwallet 1000\nsoftware 01100\nform 10\nomit 1\nvault 0 100\nsticks 0 000\nxorold 0 09090909,08080808\npass 1 010\nspot place0 w0 xork0.09090909\nspot place1 p1 share1\nspot place2 share2\nspot files wallet\n";

/// Invariant: An old part destroyed on the chart leaves the plan asked of the vaults with its notes' drop, the passphrase kept for a key not loaded stays in it, and the wallet's Backups record follows only once a vault kept it.
/// Regression: The plan was saved as the loaded keys alone read it, so a passphrase's place was lost with the part; or the record lost the part though the vault refused (main ef8069a8c, 30b7a51f1).
/// Owner: app
#[test]
fn an_old_part_destroyed_on_the_chart_takes_nothing_else_off_the_plan() {
    let held = super::ticks_wait::savings(true);
    let policy = held.wallets[0].policy.clone();
    let record = Record::new(kind::PLAN)
        .with(
            field::PLAN_WALLET,
            policy.to_descriptor_checksummed().as_bytes(),
        )
        .with(field::PLAN_ANSWERS, PLAN.as_bytes());
    let (store, vault) = faraday_testkit::open_vault_of(vec![record]).expect("a vault");
    let view = TestView::device().with_vaults(Box::new(Shelf(store, vault)));
    let mut cx = view.ctx();
    cx.view.session = &held;
    cx.view.mode.network = Network::Testnet;
    let old = What::XorKept(0, [9; 4]);
    for (answer, goes) in [(Err(PlanRefusal::NoRoom), false), (Ok(()), true)] {
        let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
        let listed = faraday_backups_list::Record {
            id: Text::of(&policy.id().to_hex()),
            answers: Text::of(PLAN),
            ..Default::default()
        };
        state.backups_list.area_mut().set_records(vec![listed]);
        let mut fx = seen(Wallets::update(
            &mut state,
            Msg::Notes(
                WalletId::minted(0),
                faraday_wallets::NoteChange::Destroyed(old),
            ),
            &cx,
        ));
        let (request, reply) = changed(fx.changes.pop().expect("the plan is saved"));
        let AnyChange::Vaults(vaults::Change::Plan(vaults::Plan(change))) = request else {
            panic!("the vaults are asked");
        };
        let PlanChange::Save(save) = *change else {
            panic!("the plan is saved, not a note");
        };
        assert!(save.edits == [Edit::Drop(At::Place(0), old)]);
        let text = save.answers.to_text();
        assert!(!text.contains("xork0"));
        assert!(text.contains("w0") && text.contains("p1"));
        assert!(save.shape.seeds[1].passphrase, "its passphrase is kept");
        let done = reply(Done::Vaults(vaults::Done::Plan(answer))).0;
        let _ = Wallets::update(&mut state, done, &cx);
        let kept = &state.backups_list.area().records()[0].answers;
        assert_eq!(!kept.contains("xork0"), goes);
    }
}
