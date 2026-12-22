//! **Write to sticks**' foot, **Lock and write** (`docs/BACKUP-FLOW.md` §10.2, §4.5): once every
//! other item is done, the wallet's checklist (its shape, the answers, the marks and the keys the
//! session holds for this backup) is handed to the wallet's backup flow, which the lock carries
//! and which comes back on its Write card. Nothing secret is handed.

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletId;
use faraday_kernel::session::WalletView;
use faraday_kernel::vaults::{read_vault, vault_others};
use faraday_kernel::{Ctx, FlowFx, Public};
use faraday_keys::fp_text;
use faraday_plan::{Answers, Item, Shape};
use faraday_text::Text;

use crate::{BackUp, Out, Page, Refusal};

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
    /// Each seed of the shape without its passphrase: the fingerprint of its words alone, the
    /// seed's name where it is not loaded here or has no words.
    pub base: Vec<Text>,
    /// The open vault each vault of the plan is.
    pub opens: Vec<HandedVault>,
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
    /// The items whose files are each in the Outbox, which the lock keeps for the sticks: the
    /// wallet's sheets, the public files, the seeds' files.
    pub files: Vec<Item>,
}

/// The open vault that is one of the plan's, as Save into made it: public facts only.
pub struct HandedVault {
    /// The plan's vault.
    pub number: usize,
    /// Its identifier, by which the flow finds it after the lock.
    pub id: [u8; 32],
    /// The file it was opened from.
    pub file: Text,
    /// What it held before this backup first saved into it.
    pub before: Vec<Text>,
    /// The keys, by fingerprint, another wallet's record in it names.
    pub others: Vec<Text>,
}

impl core::fmt::Debug for Handover {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct(stringify!(Handover))
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// What the person marked done on the wallet's checklist before its Lock and write, as the
/// wallet's backup flow carried it across the lock (`docs/BACKUP-FLOW.md` §10.2): the unlock after
/// it leaves those items done. Public values only, as [`Handover`] handed them.
#[derive(Public, Default, PartialEq, Eq)]
pub struct Returned {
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
    /// The items whose files were in the Outbox at the lock, kept for the sticks.
    pub files: Vec<Item>,
}

/// Each of `from` not in `into` yet, put after what `into` holds.
fn joined<T: PartialEq + Copy>(into: &mut Vec<T>, from: &[T]) {
    for &x in from {
        if !into.contains(&x) {
            into.push(x);
        }
    }
}

impl BackUp {
    /// Begin on wallet `wallet`: the page opens, and the wallet's backup flow is told, with the
    /// wallet's checksum, so that a flow past its lock gives back its marks (`Own::MarksKept`).
    /// Nothing where the wallet is not loaded.
    pub(crate) fn begin_told(
        &mut self,
        wallet: faraday_kernel::WalletId,
        from: crate::From,
        cx: &Ctx<'_>,
    ) -> FlowFx<BackUp> {
        // Continue the backup: the quick paper backup under way on the wallet opens again on the
        // screen it was left at, with what was done (`docs/BACKUP-FLOW.md` §19.7); one ended on
        // its end card begins anew, as a finished backup does.
        if self.wallet() == Some(wallet)
            && self
                .quick()
                .is_some_and(|q| q.at != crate::quick::QuickAt::End)
            && cx.view.session.wallet(wallet).is_some()
        {
            self.quick_open(cx);
            return FlowFx::<BackUp>::none().out(Out::Open(Page::Backup));
        }
        if !self.begin(wallet, from, cx) {
            return FlowFx::<BackUp>::none();
        }
        let fx = FlowFx::<BackUp>::none().out(Out::Open(Page::Backup));
        match cx.view.session.wallet(wallet) {
            Some(w) => fx.out(Out::Begun {
                wallet,
                checksum: Text::of(w.policy.checksum()),
            }),
            None => fx,
        }
    }

    /// The flow's answer to `Out::Begun`, for the backup begun on `wallet` only: the marks it
    /// carried are kept, and the backup is past its lock (paper and files stay as made).
    pub(crate) fn marks_kept(
        &mut self,
        wallet: faraday_kernel::WalletId,
        marks: &Returned,
        cx: &Ctx<'_>,
    ) {
        if self.wallet() != Some(wallet) {
            return;
        }
        self.keep_marks(marks);
        self.set_past_lock(true);
        self.board_refresh(cx);
        if let Some(crate::From::Key(fp)) = self.begun_from() {
            self.open_seed(fp);
        }
    }

    /// The marks the wallet's backup flow carried across its lock, kept beside the ones made
    /// since: a vault Save into wrote is done against what the plan puts in it now. The rows are
    /// marked again.
    pub(crate) fn keep_marks(&mut self, r: &Returned) {
        let vaults: Vec<(usize, crate::checklist::Want)> = r
            .vaults
            .iter()
            .filter_map(|&v| self.want(v).map(|w| (v, w.clone())))
            .collect();
        let m = self.marks_mut();
        m.printed |= r.printed;
        m.shown |= r.shown;
        m.envelopes |= r.envelopes;
        joined(&mut m.typed, &r.typed);
        joined(&mut m.scanned, &r.scanned);
        joined(&mut m.phrased, &r.phrased);
        joined(&mut m.kef, &r.kef);
        joined(&mut m.parts, &r.parts);
        joined(&mut m.strings, &r.strings);
        joined(&mut m.skipped, &r.skipped);
        joined(&mut m.written, &r.files);
        for (v, want) in vaults {
            if !m.vaults.iter().any(|(w, _)| *w == v) {
                m.vaults.push((v, want));
            }
        }
        self.remark();
    }

    /// Why Lock and write is not offered: a vault keeps the plan for the other key order, the
    /// open vaults keep copies of the plan that differ, or an item before it is still to do.
    pub(crate) fn lock_refusal(&self) -> Option<Refusal> {
        if self.other_order() {
            return Some(Refusal::OtherKeyOrder);
        }
        if self.plans_differ() {
            return Some(Refusal::PlansDiffer);
        }
        self.rows()
            .iter()
            .any(|r| r.item != Item::Sticks && !r.done)
            .then_some(Refusal::ItemsLeft)
    }

    /// Costs a PBKDF2 per seed with a passphrase. Each seed of the plan without its passphrase, by
    /// its number (`main`'s `wallet_seed_bases`).
    fn bases(&self, cx: &Ctx<'_>) -> Vec<Text> {
        let keys = cx.view.session.keys();
        let seeds = self.shape().seeds.iter().enumerate();
        seeds
            .map(|(i, seed)| {
                self.fingerprint_of(i)
                    .and_then(|fp| keys.position(fp))
                    .and_then(|k| keys.words_fingerprint(cx.compute, k))
                    .map_or_else(|| seed.name.clone(), fp_text)
            })
            .collect()
    }

    /// Costs a PBKDF2 per key record of each vault of the plan. The open vault each vault of the
    /// plan is; `None` while one of them is not open, or is not a vault of its own.
    fn opens(&self, wallet: &WalletView, cx: &Ctx<'_>) -> Option<Vec<HandedVault>> {
        let vaults = cx.view.vaults;
        let store = vaults.open();
        let network = cx.view.session.keys().network();
        let made = self.answers().vaults_made(self.shape());
        made.into_iter()
            .map(|number| {
                let saved = self
                    .saved_into()
                    .iter()
                    .find(|s| s.number == Some(number))?;
                let vault = store.ids().find(|&v| store.vault_id(v) == Some(saved.id))?;
                let read = read_vault(store, cx.compute, network, vault, &|t| {
                    faraday_intake::wallet::described(cx.compute, t)
                });
                let source = vaults.source_of(vault);
                let session = cx.view.session;
                let file = session
                    .inbox()
                    .iter()
                    .chain(session.outbox())
                    .find(|f| Some(f.id) == source)
                    .map(|f| f.name.clone())
                    .unwrap_or_default();
                Some(HandedVault {
                    number,
                    id: saved.id,
                    file,
                    before: saved.before.clone(),
                    others: vault_others(&read, &|p| p.id() == wallet.policy.id()),
                })
            })
            .collect()
    }

    /// Costs what `bases` and `opens` cost. Lock and write: the checklist goes to the backup flow,
    /// which asks the lock.
    pub(crate) fn lock_and_write(&self, cx: &Ctx<'_>) -> Result<FlowFx<BackUp>, Refusal> {
        if let Some(why) = self.lock_refusal() {
            return Err(why);
        }
        let wallet = self
            .wallet()
            .and_then(|id| cx.view.session.wallet(id))
            .ok_or(Refusal::NoWallet)?;
        let opens = self.opens(wallet, cx).ok_or(Refusal::UnlockFirst)?;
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
            base: self.bases(cx),
            opens,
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
            files: m.out.clone(),
        };
        Ok(FlowFx::<BackUp>::none().out(Out::LockAndWrite(Box::new(handover))))
    }
}
