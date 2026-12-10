//! **Write to sticks**' foot, **Lock and write** (`docs/BACKUP-FLOW.md` §10.2, §4.5): once every
//! other item is done, the wallet's checklist (its shape, the answers, the marks and the keys the
//! session holds for this backup) is handed to the wallet's backup flow, which the lock carries
//! and which comes back on its Write card. Nothing secret is handed.

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletId;
use faraday_kernel::{Ctx, FlowFx};
use faraday_plan::{Answers, Item, Shape};
use faraday_text::Text;

use crate::{BackUp, Out, Refusal};

/// The wallet's checklist as Lock and write hands it to the backup flow: public values only.
pub struct Handover {
    /// What the plan is for.
    pub shape: Shape,
    /// The plan's answers.
    pub answers: Answers,
    /// The wallet's descriptor checksum.
    pub checksum: Text,
    /// The wallet's id.
    pub id: WalletId,
    /// The wallet's name.
    pub name: Text,
    /// The keys the session holds for their backup, of this wallet's seeds.
    pub held: Vec<Fingerprint>,
    /// The blank templates are printed.
    pub printed: bool,
    /// The descriptor was shown as a code.
    pub shown: bool,
    /// One envelope per place is ready.
    pub envelopes: bool,
    /// The seeds whose words were typed back and matched.
    pub typed: Vec<usize>,
    /// The seeds whose SeedQR was scanned and matched.
    pub scanned: Vec<usize>,
    /// The seeds whose passphrase on paper was checked.
    pub phrased: Vec<usize>,
    /// The seeds whose Krux code was checked.
    pub kef: Vec<usize>,
    /// Each Seed XOR part typed back: the seed and the part.
    pub parts: Vec<(usize, usize)>,
    /// Each codex32 string checked or skipped past: the seed and the string.
    pub strings: Vec<(usize, usize)>,
    /// Those of them skipped past.
    pub skipped: Vec<(usize, usize)>,
    /// The plan vaults Save into wrote.
    pub vaults: Vec<usize>,
}

impl core::fmt::Debug for Handover {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct(stringify!(Handover))
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl BackUp {
    /// Why Lock and write is not offered: an item before it is still to do.
    pub(crate) fn lock_refusal(&self) -> Option<Refusal> {
        self.rows()
            .iter()
            .any(|r| r.item != Item::Sticks && !r.done)
            .then_some(Refusal::ItemsLeft)
    }

    /// Lock and write: the checklist goes to the backup flow, which asks the lock.
    pub(crate) fn lock_and_write(&self, cx: &Ctx<'_>) -> Result<FlowFx<BackUp>, Refusal> {
        if let Some(why) = self.lock_refusal() {
            return Err(why);
        }
        let wallet = self
            .wallet()
            .and_then(|id| cx.view.session.wallet(id))
            .ok_or(Refusal::NoWallet)?;
        let seeds: Vec<Fingerprint> = (0..self.shape().seeds.len())
            .filter_map(|i| self.fingerprint_of(i))
            .collect();
        let held = faraday_kernel::session::held_fingerprints(cx.view.session)
            .into_iter()
            .filter(|fp| seeds.contains(fp))
            .collect();
        let m = self.marks();
        let handover = Handover {
            shape: self.shape().clone(),
            answers: self.answers().clone(),
            checksum: Text::of(wallet.policy.checksum()),
            id: wallet.policy.id(),
            name: wallet.name.clone(),
            held,
            printed: m.printed,
            shown: m.shown,
            envelopes: m.envelopes,
            typed: m.typed.clone(),
            scanned: m.scanned.clone(),
            phrased: m.phrased.clone(),
            kef: m.kef.clone(),
            parts: m.parts.clone(),
            strings: m.strings.clone(),
            skipped: m.skipped.clone(),
            vaults: m.vaults.iter().map(|(v, _)| *v).collect(),
        };
        Ok(FlowFx::<BackUp>::none().out(Out::LockAndWrite(Box::new(handover))))
    }
}
