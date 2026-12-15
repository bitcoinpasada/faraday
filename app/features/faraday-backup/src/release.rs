//! The hold on a key the plan keeps only on paper (`docs/BACKUP-FLOW.md` §10.2, F6): once every
//! item but Write to sticks is done, each key the session holds for this backup whose seed no
//! stick keeps is released; a key a stick keeps (in a vault, or as a file) waits for that stick's
//! write, which the wallet's backup flow releases (`main`'s `backup_settle`).

use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{Release, WaitingItem};
use faraday_kernel::{Ctx, FlowFx, FlowMsg, StepFlow};
use faraday_plan::Item;

use crate::state::Stage;
use crate::{BackUp, Own};

impl BackUp {
    /// The fingerprints of the seeds the plan keeps only on paper, once every item but Write to
    /// sticks is done; none before. A seed the plan keeps nowhere is never among them.
    pub(crate) fn paper_only_done(&self) -> Vec<Fingerprint> {
        if !self.begun() || self.stage() != Stage::Checklist {
            return Vec::new();
        }
        let rows = self.rows();
        if rows.is_empty() || rows.iter().any(|r| r.item != Item::Sticks && !r.done) {
            return Vec::new();
        }
        let Some(m) = self.mapped() else {
            return Vec::new();
        };
        let writes = rows.iter().any(|r| r.item == Item::Sticks);
        (0..self.shape().seeds.len())
            .filter(|&i| !(writes && m.seed_on_stick(i)))
            .filter(|&i| faraday_plan::kept_nowhere_on(self.shape(), m, &[i]).is_none())
            .filter_map(|i| self.fingerprint_of(i))
            .collect()
    }

    /// Releases each key the session holds whose seed [`BackUp::paper_only_done`] names: the
    /// session's `Release`, once for each such key.
    pub(crate) fn release_on_paper(&self, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        let mut fx = FlowFx::<BackUp>::none();
        let paper = self.paper_only_done();
        if paper.is_empty() {
            return fx;
        }
        let session = cx.view.session;
        for item in session.waiting() {
            let WaitingItem::Held(id) = item else {
                continue;
            };
            if session
                .key(*id)
                .is_some_and(|k| paper.contains(&k.fingerprint))
            {
                fx = fx.change(Release(*id), (), |(), ()| FlowMsg::Own(Own::Released));
            }
        }
        fx
    }
}
