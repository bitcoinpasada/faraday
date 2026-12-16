//! What becomes of the vaults a plan edit let go of once the key is made (`main`'s `flow_tidy`,
//! `docs/BACKUP-FLOW.md` §4, "Removing a place"): the vault owner takes the key out of each that
//! is open, or closes it where it was the plan's own and holds nothing else. A locked vault is
//! left as it is: its file stays in Files.

use faraday_kernel::vaults::{LetGo, LetGoVault};
use faraday_kernel::{FlowFx, FlowMsg, View};

use crate::flow::Dropped;
use crate::make::record_in;
use crate::{BackupFlow, Own};

impl BackupFlow {
    /// The vault owner is asked to see to the vaults of `dropped`, where an open vault still in
    /// the plan holds the key: the key is never taken out of the last open vault that holds it. A
    /// wallet's vaults hold what its plan puts in them, and are left alone.
    pub(crate) fn let_go(&self, dropped: Dropped, view: &View<'_>) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        let vaults: Vec<LetGoVault> = dropped
            .vaults
            .into_iter()
            .filter_map(|(_, vp)| {
                Some(LetGoVault {
                    id: vp.salt?,
                    existing: vp.existing,
                })
            })
            .collect();
        let (false, true, Some(subject)) = (
            vaults.is_empty(),
            self.made && !self.kind.is_wallet(),
            &self.subject,
        ) else {
            return none;
        };
        let open = view.vaults.open();
        let holder = self.plan.used_vaults().into_iter().find_map(|v| {
            let salt = self.plan.vaults.get(v)?.salt?;
            let id = open.ids().find(|&id| open.vault_id(id) == Some(salt))?;
            Some((id, record_in(open, id, self.kind, subject)?))
        });
        let Some((kept_in, record)) = holder else {
            return none;
        };
        none.change(
            LetGo {
                vaults,
                kept_in,
                record,
            },
            (),
            |(), ()| FlowMsg::Own(Own::LetGo),
        )
    }
}
