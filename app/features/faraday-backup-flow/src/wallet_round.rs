//! A wallet's round after the lock (`docs/BACKUP-FLOW.md` §15.8; `main`'s `flow_wallet_copy`):
//! **Copy the key** takes what the plan puts in each vault added since from the vaults that hold the
//! keys, all or none. The vault owner finds the records and writes them (`vaults::WalletCopy`); the
//! flow gives it public facts alone.

use faraday_bip::policy::WalletId;
use faraday_kernel::vaults::{CopyAsk, CopyStop, CopyVault, WalletCopied, WalletCopy};
use faraday_kernel::{Ctx, FlowFx, FlowMsg, Ticket, View};
use faraday_present::keep::KeepAsk;
use faraday_text::Text;

use crate::make::{Asked, MakeWhy};
use crate::msg::KeepPress;
use crate::wallet::WalletPart;
use crate::{BackupFlow, Own, Step};

/// The description of the wallet of `part` as the session has it: a loaded wallet's. None where
/// none is loaded, and a vault's own is copied.
fn description(part: &WalletPart, view: &View<'_>) -> Option<Text> {
    let sum = part.checksum.as_ref()?;
    let wallets = view.session.wallets().iter();
    wallets
        .map(|w| &w.policy)
        .find(|p| p.checksum() == sum.as_str())
        .map(|p| match p.silent() {
            Some(silent) => Text::of(&silent.to_text()),
            None => p.to_descriptor_checksummed(),
        })
}

impl BackupFlow {
    /// The copy asked of the vault owner. Nothing is asked where the plan does not read or a vault
    /// of it is not known.
    pub(crate) fn copy_wallet(&mut self, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        let Some(ask) = self.wallet_copy(&cx.view) else {
            self.live.make_why = Some(MakeWhy::NoCopy);
            return none;
        };
        let added = ask.vaults.iter().filter(|v| v.added);
        let into = added.map(|v| v.number).collect();
        let ticket = self.live.wait.begin();
        self.live.make_why = None;
        self.live.asked = Some(Asked {
            now: 0,
            user_id: Text::new(),
            expiry: 0,
            into,
            subject: None,
        });
        none.change(ask, ticket, |t, done| {
            FlowMsg::Own(Own::WalletCopied(t, done))
        })
    }

    fn wallet_copy(&self, view: &View<'_>) -> Option<WalletCopy> {
        let part = self.wallet.as_ref()?;
        let vaults: Option<Vec<CopyVault>> = self
            .plan
            .used_vaults()
            .into_iter()
            .map(|v| {
                Some(CopyVault {
                    number: v,
                    id: self.plan.vaults.get(v)?.salt?,
                    added: !self.made_in.contains(&v),
                })
            })
            .collect();
        Some(WalletCopy {
            checksum: part.checksum.clone()?,
            id: part.id.as_ref().and_then(|id| WalletId::from_hex(id)),
            same: part.same.clone(),
            name: part.name.clone(),
            vaults: vaults?,
            shape: part.shape.shape(),
            answers: part.answers()?,
            base: part.base.clone(),
            before: part.before.clone(),
            asked: self.live.copy_kept.clone(),
            description: description(part, view),
        })
    }

    /// The vault owner's answer: the round's vaults hold what the plan puts in them, and the flow
    /// goes on to the lock; or none was written, and the card says why or asks what the records of
    /// some seeds keep.
    pub(crate) fn wallet_copied(&mut self, ticket: Ticket, done: Result<WalletCopied, CopyStop>) {
        if !self.live.wait.take(ticket) {
            return;
        }
        let Some(asked) = self.live.asked.take() else {
            return;
        };
        let copied = match done {
            Ok(copied) => copied,
            Err(CopyStop::Asks(asks)) => {
                self.live.copy_asks = asks.into_iter().map(keep_ask).collect();
                return;
            }
            Err(why) => {
                self.live.make_why = Some(MakeWhy::Stopped(why));
                return;
            }
        };
        if let Some(part) = self.wallet.as_mut() {
            // What a vault held before the flow first wrote to it is never told over.
            for (salt, held) in copied.before {
                if part.before.iter().all(|(s, _)| *s != salt) {
                    part.before.push((salt, held));
                }
            }
            for (salt, keys) in copied.others {
                part.others.retain(|(s, _)| *s != salt);
                part.others.push((salt, keys));
            }
        }
        self.round_done(asked.into);
    }

    /// A press on the sheet that asks what the seeds' records keep: Save goes on with the copy,
    /// Cancel copies nothing.
    pub(crate) fn keep_press(&mut self, p: KeepPress, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        if self.live.copy_asks.is_empty() || self.step != Step::Make {
            return none;
        }
        match p {
            KeepPress::Tick(i, n) => {
                let ask = self.live.copy_asks.get_mut(i);
                if let Some(keep) = ask.and_then(|a| a.keeps.get_mut(n)) {
                    keep.1 = !keep.1;
                }
                none
            }
            KeepPress::Cancel => {
                self.live.copy_asks.clear();
                none
            }
            KeepPress::Save => {
                for a in core::mem::take(&mut self.live.copy_asks) {
                    let left = a.keeps.iter().filter(|(_, kept)| !kept);
                    let left = left.map(|(field, _)| *field).collect();
                    self.live.copy_kept.push((a.fp, left));
                }
                // The refusals of Copy the key hold for this way to it too.
                self.make(cx).unwrap_or(none)
            }
        }
    }

    /// The seed the last copy found on paper alone, by its name: the card names it and offers to
    /// add it from its copy.
    pub(crate) fn on_paper(&self) -> Option<&Text> {
        let Some(MakeWhy::Stopped(CopyStop::OnPaper(s))) = &self.live.make_why else {
            return None;
        };
        let part = self.wallet.as_ref()?;
        part.shape.seeds.get(*s).map(|seed| &seed.name)
    }
}

/// The question as the sheet asks it: each field kept until it is unticked.
fn keep_ask(ask: CopyAsk) -> KeepAsk {
    KeepAsk {
        fp: ask.fingerprint,
        label: ask.label,
        keeps: ask.fields.into_iter().map(|field| (field, true)).collect(),
    }
}
