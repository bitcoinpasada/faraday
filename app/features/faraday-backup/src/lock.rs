//! **Write to sticks**' foot, **Lock and write** (`docs/BACKUP-FLOW.md` §10.2, §4.5): once every
//! other item is done, the wallet's checklist (its shape, the answers, the marks and the keys the
//! session holds for this backup) is handed to the wallet's backup flow, which the lock carries
//! and which comes back on its Write card. Nothing secret is handed.

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletId;
use faraday_kernel::session::WalletView;
use faraday_kernel::vaults::{
    BackupLock, BackupRefusal, BackupRefused, LockRefused, LockVault, read_vault, vault_holds,
    vault_others, wallet_same,
};
use faraday_kernel::{Ctx, FlowFx, Public, View};
use faraday_plan::{Answers, At, Item, Shape, Spot, What};
use faraday_text::Text;

use crate::files::FILE_ITEMS;
use crate::plain_files::secret_file_seed;
use crate::state::Stage;
use crate::stick_files::made_here;
use crate::{BackUp, Out, Own, Page, Refusal};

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
    /// What tells the wallet in any order of its keys (`faraday_kernel::vaults::wallet_same`).
    pub same: Text,
    /// The wallet's name.
    pub name: Text,
    /// The keys the session holds for their backup, of this wallet's seeds.
    pub held: Vec<Fingerprint>,
    /// Each seed of the shape without its passphrase: the fingerprint of its words alone, the
    /// seed's name where it is not loaded here or has no words.
    pub base: Vec<Text>,
    /// The digest of each share of the description, by its number, where a vault keeps one.
    pub shares: Vec<Option<Text>>,
    /// The open vault each vault of the plan is.
    pub opens: Vec<HandedVault>,
    /// The wallet's sheets and public files the plan asks for, each in the Outbox: its name and its
    /// SHA-256.
    pub public: Vec<(Text, [u8; 32])>,
    /// The names of the seeds' files for the stick of files, each in the Outbox as a secret.
    pub seed_files: Vec<Text>,
    /// The files made for the sticks at places, each in the Outbox.
    pub stick_files: Vec<faraday_present::wallet_files::StickFile>,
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
    /// What it held before this backup first saved into it, by name
    /// (`faraday_kernel::vaults::Name::to_text`).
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
/// it leaves those items done. Not what was checked of a seed's codex32 strings: that stands for the
/// strings of the key it was typed beside, and nothing after a lock says that the key loaded then
/// has the same (`main` keeps none of it over a lock). Nor the vaults saved into: one is done while
/// it is open and holds what the plan puts there, so after a lock each is unlocked and read again.
/// Public values only, as [`Handover`] handed them.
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
    /// The items whose files were in the Outbox at the lock, kept for the sticks.
    pub files: Vec<Item>,
}

/// The plan of a wallet's backup past its lock, as its flow keeps it (`Own::PlanNow`): public
/// values only.
pub struct PlanNow {
    /// The wallet's descriptor checksum.
    pub checksum: Text,
    /// What the plan is for: each seed with whether it was here and has a passphrase.
    pub shape: Shape,
    /// The plan's answers.
    pub answers: Answers,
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
                same: wallet_same(&w.policy),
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
        // The quick paper backup makes its checklist before the flow has answered: there is none past
        // the lock, and what is left to do is the flow's.
        if self.quick().is_some() {
            self.set_quick(None);
            self.set_stage(Stage::Plan);
        }
        self.board_refresh(cx);
        if let Some(crate::From::Key(fp)) = self.begun_from() {
            self.open_seed(fp);
        }
    }

    /// Costs what `set_answers` costs. The plan of the wallet's backup past its lock becomes the
    /// one shown, with what the flow knows of each seed whose key is not here. One of another
    /// wallet, or of this one with its keys in another order, is not this plan.
    pub(crate) fn plan_now(&mut self, now: PlanNow, cx: &Ctx<'_>) {
        if !self.past_lock() || self.checksum(&cx.view).as_ref() != Some(&now.checksum) {
            return;
        }
        self.take_shape(now.shape, &cx.view);
        self.set_flow_plan(true);
        self.set_answers(now.answers, cx);
        self.board_refresh(cx);
    }

    /// Costs what `set_answers` costs. The plan of a backup past its lock was changed here from
    /// `before`: it is the flow's to change, so the change is sent to it and the plan stays as it was
    /// until the flow says what it is now. With the wallet's keys in another order the flow's plan
    /// numbers its seeds otherwise, and nothing is sent.
    pub(crate) fn plan_to_flow(&mut self, before: Answers, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        let to = Box::new(self.answers().clone());
        self.set_answers(before, cx);
        self.board_refresh(cx);
        match self.checksum(&cx.view).filter(|_| self.flow_plan()) {
            Some(checksum) => none.out(Out::PlanChanged { checksum, to }),
            None => none.note(Refusal::OtherKeyOrder),
        }
    }

    /// The checksum of the wallet's description, as the flow knows it by.
    fn checksum(&self, view: &View<'_>) -> Option<Text> {
        let wallet = view.session.wallet(self.wallet()?)?;
        Some(Text::of(wallet.policy.checksum()))
    }

    /// The marks the wallet's backup flow carried across its lock, kept beside the ones made
    /// since. The rows are marked again.
    pub(crate) fn keep_marks(&mut self, r: &Returned) {
        let m = self.marks_mut();
        m.printed |= r.printed;
        m.shown |= r.shown;
        m.envelopes |= r.envelopes;
        joined(&mut m.typed, &r.typed);
        joined(&mut m.scanned, &r.scanned);
        joined(&mut m.phrased, &r.phrased);
        joined(&mut m.kef, &r.kef);
        joined(&mut m.parts, &r.parts);
        joined(&mut m.written, &r.files);
        self.remark();
    }

    /// The first file the plan keeps on a stick that is not written there: one neither an item of the
    /// checklist nor Lock and write makes for its stick, or the words of a seed that is not loaded; else a stick that
    /// carries nothing. Asked of the plan as it is handed over, at Make the
    /// checklist and at Lock and write, so that nobody stands past the lock with a stick that cannot
    /// be written.
    pub(crate) fn file_not_written(&self) -> Option<Refusal> {
        // The plan as it is handed over: a key removed since still counts there.
        let mapped = self.kept_mapped()?;
        let away = |w: &What| {
            let seed = secret_file_seed(*w).and_then(|i| self.shape().seeds.get(i));
            seed.is_some_and(|s| !s.here)
        };
        let mut others = mapped.files_not_made();
        if let Some((_, w)) = others.find(|&(at, w)| !made_here(at, w)) {
            return Some(Refusal::FileNotWritten(self.file_label(w)));
        }
        let on_a_stick = |s: &&Spot| matches!(s.at, At::Stick(..) | At::Files);
        let mut kept = mapped.map.iter().filter(on_a_stick);
        if let Some((w, _)) = kept.find_map(|s| s.holds.iter().find(|(w, _)| away(w))) {
            return Some(Refusal::FileNeedsKey(self.file_label(*w)));
        }
        let empty = |s: &Spot| matches!(s.at, At::Stick(..) | At::Files) && s.holds.is_empty();
        let empty = mapped.map.iter().any(empty);
        empty.then_some(Refusal::EmptyStick)
    }

    /// Why Lock and write is not offered: a vault keeps the plan for the other key order, the
    /// open vaults keep copies of the plan that differ, the plan keeps a file on a stick that is not
    /// written there, an item before it is still to do or its files are not in the Outbox as the
    /// plan asks for them now, or the plan keeps a seed or a passphrase nowhere.
    pub(crate) fn lock_refusal(&self, view: &View<'_>) -> Option<Refusal> {
        // Before any vault is asked for: no unlock helps a backup whose plan is already locked.
        if self.past_lock() {
            return Some(Refusal::PastLock);
        }
        if self.other_order() {
            return Some(Refusal::OtherKeyOrder);
        }
        if self.plans_differ() {
            return Some(Refusal::PlansDiffer);
        }
        if let Some(why) = self.file_not_written() {
            return Some(why);
        }
        let files = |i: Item| FILE_ITEMS.contains(&i) && self.files_out(i, view).is_none();
        if self
            .rows()
            .iter()
            .any(|r| r.item != Item::Sticks && (!r.done || files(r.item)))
        {
            return Some(Refusal::ItemsLeft);
        }
        // A key that came or went since Make the checklist has changed what the plan is to keep.
        self.kept_nowhere().or_else(|| self.string_not_here(view))
    }

    /// The plan's answers with what this Lock and write makes as the text file in a picture's place
    /// marked (`main`'s `marked.wrote`).
    fn answers_written(&self) -> Answers {
        let mut answers = self.answers().clone();
        answers.wrote(self.kept_shape());
        answers
    }

    /// Costs a PBKDF2 per key record of each vault of the plan. The open vault each vault of the
    /// plan is; `None` while one of them is not open, or is not a vault of its own.
    fn opens(&self, wallet: &WalletView, cx: &Ctx<'_>) -> Option<Vec<HandedVault>> {
        let vaults = cx.view.vaults;
        let store = vaults.open();
        let keys = cx.view.session.keys();
        let made = self.answers().vaults_made(self.kept_shape());
        let same = wallet_same(&wallet.policy);
        made.into_iter()
            .map(|number| {
                let saved = self
                    .saved_into()
                    .iter()
                    .find(|s| s.number == Some(number))?;
                let vault = store.ids().find(|&v| store.vault_id(v) == Some(saved.id))?;
                let read = read_vault(store, cx.compute, keys, vault, &|t| {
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
                    before: vault_holds(&read)
                        .iter()
                        .filter(|h| !saved.wrote.contains(&h.name))
                        .map(|h| h.name.to_text())
                        .collect(),
                    others: vault_others(&read, &|p| wallet_same(p) == same),
                })
            })
            .collect()
    }

    /// Lock and write: the vault owner is asked whether every vault of the plan holds what the plan
    /// puts in it now, and has the lock seal each. The checklist is handed over at its answer.
    pub(crate) fn lock_and_write(&self, cx: &Ctx<'_>) -> Result<FlowFx<BackUp>, Refusal> {
        if let Some(why) = self.lock_refusal(&cx.view) {
            return Err(why);
        }
        let wallet = self.wallet().and_then(|id| cx.view.session.wallet(id));
        let wallet = wallet.ok_or(Refusal::NoWallet)?;
        let made = self.answers().vaults_made(self.kept_shape());
        let vaults = made.into_iter().map(|number| {
            let saved = self.saved_into().iter();
            let saved = saved.into_iter().find(|s| s.number == Some(number))?;
            Some(LockVault {
                number,
                id: saved.id,
                needs: self.want(number).to_vec(),
                bars: self.barred(number).cloned().unwrap_or_default(),
                wrote: saved.wrote.clone(),
            })
        });
        let vaults = vaults.collect::<Option<Vec<_>>>();
        let mut plan = self.plan_save(wallet, cx);
        plan.answers = self.answers_written();
        let ask = BackupLock {
            vaults: vaults.ok_or(Refusal::UnlockFirst)?,
            plan,
        };
        Ok(FlowFx::<BackUp>::none().change(ask, false, |_, done| {
            faraday_kernel::FlowMsg::Own(Own::LockAnswered(done))
        }))
    }

    /// Costs what `opens` costs. The vaults' answer to Lock and write: the checklist goes to the
    /// backup flow, which asks the lock; or why not, and nothing is locked.
    pub(crate) fn lock_answered(
        &mut self,
        done: Result<(), LockRefused>,
        cx: &Ctx<'_>,
    ) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none;
        let handed = match done {
            // A second press asked too, before the first was answered: the first goes on.
            Ok(()) if self.putting() => return none(),
            Ok(()) => self.make_stick_files(cx),
            Err(why) => {
                self.vaults_reread(cx);
                Err(match why {
                    LockRefused::NotOpen(_) => Refusal::UnlockFirst,
                    LockRefused::Lacks(v, _) => Refusal::VaultLacks(v),
                    LockRefused::Holds(v) => Refusal::VaultHolds(v),
                    LockRefused::Vault(vault, why) => Refusal::VaultNotSaved(BackupRefused {
                        vault,
                        why: BackupRefusal::Put(why),
                    }),
                })
            }
        };
        match handed {
            Ok(fx) => fx,
            Err(why) => none().note(why),
        }
    }

    /// Costs what `opens` costs. The wallet's checklist, for the backup flow, as long as nothing has
    /// come to refuse Lock and write since it was pressed: a file may have left the Outbox.
    pub(crate) fn hand_over(&self, cx: &Ctx<'_>) -> Result<Handover, Refusal> {
        if let Some(why) = self.lock_refusal(&cx.view) {
            return Err(why);
        }
        let outbox = cx.view.session.outbox();
        let sha = |name: Text| {
            let id = outbox.iter().find(|f| f.name == name)?.id;
            Some((name, cx.view.session.file_sha(id)?))
        };
        let out = |i: Item| {
            let listed = self.index_of(i).and_then(|_| self.files_out(i, &cx.view));
            listed.unwrap_or_default()
        };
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
            .filter(|fp| {
                // The words alone of a seed with a passphrase go with it: the same copy holds them
                // (`main`'s `wallet_hold_move`).
                let name = faraday_text::text!("{}", fp);
                seeds.contains(fp) || self.bases().iter().any(|b| b.eq_ignore_ascii_case(&name))
            })
            .collect();
        let m = self.marks();
        Ok(Handover {
            shape: self.kept_shape().clone(),
            answers: self.answers_written(),
            checksum: Text::of(wallet.policy.checksum()),
            id: wallet.policy.id(),
            same: wallet_same(&wallet.policy),
            name: wallet.name.clone(),
            held,
            base: self.bases().to_vec(),
            shares: self
                .mapped()
                .map_or_else(Vec::new, |m| self.share_digests(m, cx)),
            opens,
            public: [Item::Sheets, Item::PublicFiles]
                .into_iter()
                .flat_map(out)
                .map(sha)
                .collect::<Option<_>>()
                .ok_or(Refusal::ItemsLeft)?,
            seed_files: out(Item::SeedFiles),
            stick_files: Vec::new(),
            printed: m.printed,
            shown: m.shown,
            envelopes: m.envelopes,
            typed: m.typed.clone(),
            scanned: m.scanned.clone(),
            phrased: m.phrased.clone(),
            kef: m.kef.clone(),
            parts: m.parts.clone(),
            files: m.out.clone(),
        })
    }
}
