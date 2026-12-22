//! Making the wallet: the key texts of the slots, the policy they make, the session's answers,
//! Check, and taking the wallet back (`main`'s `create_keys`, `create_make`, `create_take_back`).

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::{WalletPolicy, repeated_key_texts};
use faraday_kernel::session::{
    AddRefusal, AddWallet, ConfirmWallet, MarkChecked, RemoveWallet, WalletSource,
};
use faraday_kernel::{Ctx, FlowFx, FlowMsg, View, WalletId};
use faraday_keys::Spec;
use faraday_present::confirm::WalletConfirm;
use faraday_text::Text;

use crate::draft::{Made, Paths, Source};
use crate::keyfile::CosignerRefusal;
use crate::msg::{Out, Own};
use crate::refusal::{Refusal, Told};
use crate::state::{MakeWallet, Standing};
use crate::steps::Step;

impl MakeWallet {
    /// Costs a key derivation for each slot held here. The key texts of the slots, or why they
    /// are not ready: a slot left empty or for later refuses with its own number, a chosen key no
    /// longer in the session refuses, and two slots with the same key are refused whatever their
    /// origins (disjoint derivations of one key stay allowed).
    pub(crate) fn key_texts(&self, cx: &Ctx<'_>) -> Result<Vec<Text>, Refusal> {
        if let Some(refusal) = self.cheap_refusal(&cx.view) {
            return Err(refusal);
        }
        let d = &self.draft;
        let mut out = Vec::new();
        for (i, s) in d.slots.iter().enumerate() {
            let slot = u8::try_from(i).unwrap_or(u8::MAX);
            match s {
                Source::Empty | Source::Later => return Err(Refusal::SlotEmpty(slot)),
                Source::Here(fp) => out.push(self.held_text(slot, *fp, cx)?),
                Source::Cosigner(text) => out.push(text.clone()),
            }
        }
        let mut seen = out.clone();
        seen.sort();
        seen.dedup();
        if seen.len() != out.len() || !repeated_key_texts(&out).is_empty() {
            return Err(Refusal::Cosigner(CosignerRefusal::SameKeyTwice));
        }
        Ok(out)
    }

    /// Costs a key derivation. The account key of the held key `fp` as slot `slot` takes it: at the
    /// kind's path, or at BIP-87's when that is chosen.
    pub(crate) fn held_text(
        &self,
        slot: u8,
        fp: Fingerprint,
        cx: &Ctx<'_>,
    ) -> Result<Text, Refusal> {
        let keys = cx.view.session.keys();
        let network = keys.network();
        let d = &self.draft;
        let place = keys.position(fp).ok_or(Refusal::KeyGone(slot))?;
        let spec = if d.at_bip87() {
            let path = d.kind.path_with(network, d.account, true);
            Spec::Path(
                path.parse()
                    .map_err(|e| Refusal::Derive(faraday_text::text!("{e}")))?,
            )
        } else {
            d.kind.spec(network, d.account).map_err(Refusal::Derive)?
        };
        keys.key_text(cx.compute, place, &spec)
            .ok_or(Refusal::KeyGone(slot))?
            .map_err(Refusal::Derive)
    }

    /// Every check of the make that costs nothing, in one place: Keys' Continue is drawn from it
    /// and `make` runs it first. The Vault question unanswered (its vault closed), the backup
    /// form, a slot left empty or for later, a chosen key no longer in the session, what the person
    /// has begun for a slot and not finished (a passphrase typed, a key being made, a vault's key
    /// loading), which the make would drop, and the same key twice where the slots show it without
    /// a derivation (one key chosen twice, one cosigner key pasted twice).
    pub(crate) fn cheap_refusal(&self, view: &View<'_>) -> Option<Refusal> {
        let d = &self.draft;
        if d.vault.answer().is_none() {
            return Some(Refusal::VaultUnanswered);
        }
        if !d.kind.multi() && d.backup.is_none() {
            return Some(Refusal::BackupFormUnanswered);
        }
        let refused = d.slots.iter().enumerate().find_map(|(i, s)| {
            let slot = u8::try_from(i).unwrap_or(u8::MAX);
            match s {
                Source::Empty => Some(Refusal::SlotEmpty(slot)),
                Source::Later => Some(Refusal::SlotLater(slot)),
                Source::Here(fp) => view
                    .session
                    .keys()
                    .position(*fp)
                    .is_none()
                    .then_some(Refusal::KeyGone(slot)),
                Source::Cosigner(_) => None,
            }
        });
        if let Some(why) = refused.or_else(|| self.unfinished()) {
            return Some(why);
        }
        let here: Vec<Fingerprint> = d
            .slots
            .iter()
            .filter_map(|s| match s {
                Source::Here(fp) => Some(*fp),
                _ => None,
            })
            .collect();
        let cosigners: Vec<Text> = d
            .slots
            .iter()
            .filter_map(|s| match s {
                Source::Cosigner(text) => Some(text.clone()),
                _ => None,
            })
            .collect();
        let key_twice = here
            .iter()
            .enumerate()
            .any(|(i, fp)| here[..i].contains(fp));
        let mut texts = cosigners.clone();
        texts.sort();
        texts.dedup();
        (key_twice || texts.len() != cosigners.len() || !repeated_key_texts(&cosigners).is_empty())
            .then_some(Refusal::Cosigner(CosignerRefusal::SameKeyTwice))
    }

    /// What the person has begun for a slot that holds a key and not finished: the wallet waits for
    /// it, as it would be made of the key the slot holds and drop what is begun.
    fn unfinished(&self) -> Option<Refusal> {
        if self.pass_typed() {
            return Some(Refusal::PassphraseTyped);
        }
        let making = self.card.as_ref().map(|c| c.slot);
        if let Some(slot) = making.filter(|k| self.being_made(*k)) {
            return Some(Refusal::BeingMade(slot));
        }
        self.flight.load.as_ref().map(|l| Refusal::Loading(l.slot))
    }

    /// Keys' Continue: the wallet the slots make, added to the session. The step runs until the
    /// session answers.
    pub(crate) fn make(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<MakeWallet>, Refusal> {
        let keys = self.key_texts(cx)?;
        let descriptor = self.draft.kind.descriptor(self.draft.m, &keys);
        let policy = WalletPolicy::parse_any(cx.compute, &descriptor).map_err(Refusal::Policy)?;
        self.flight.paths = Some(Paths::of(&policy));
        self.flight.addresses = first_addresses(cx, &policy);
        self.flight.known = cx.view.session.wallets().iter().map(|w| w.id).collect();
        self.flight.child = self.child_key(cx);
        self.flight.adding = true;
        self.failed = None;
        // The session checks the wallet against its keys and network.
        let add = AddWallet {
            policy,
            name: Some(self.draft.wallet_name(cx.view.session.wallets().len())),
            source: WalletSource::Made,
        };
        Ok(FlowFx::<MakeWallet>::none().change(add, false, |_, done| {
            FlowMsg::Own(Own::WalletAdded(done.map_err(Box::new)))
        }))
    }

    /// The first key of the slots recorded as a BIP-85 child seed (F166): what the child notice
    /// names.
    fn child_key(&self, cx: &Ctx<'_>) -> Option<Fingerprint> {
        let keys = cx.view.session.keys();
        self.draft.slots.iter().find_map(|s| match s {
            Source::Here(fp) => keys
                .find(*fp)
                .and_then(|k| k.child_of.is_some().then_some(*fp)),
            _ => None,
        })
    }

    /// The session answered the wallet added.
    pub(crate) fn wallet_added(
        &mut self,
        done: Result<WalletId, Box<AddRefusal>>,
        cx: &Ctx<'_>,
    ) -> FlowFx<MakeWallet> {
        self.flight.adding = false;
        match done.map_err(|boxed| *boxed) {
            Ok(id) => return self.made(id),
            // Held for its sheet: the hold there runs the make again. Its rows are worked out
            // once, here; the sheet stands only while the slots hold what it lists. No reason is
            // shown beside the sheet while the wallet waits for the hold.
            Err(AddRefusal::Unconfirmed(confirm)) => {
                self.failed = None;
                let sheet = WalletConfirm::of(cx, confirm);
                self.confirm = Some(Standing {
                    ticks: vec![false; sheet.keys().len()],
                    sheet,
                    slots: self.draft.slots.clone(),
                });
            }
            Err(other) => self.refuse(Refusal::Session(Box::new(other))),
        }
        FlowFx::<MakeWallet>::none()
    }

    /// The person confirmed the sheet: the session checks the wallet again.
    pub(crate) fn confirm_sheet(&mut self) -> FlowFx<MakeWallet> {
        let Some(standing) = self.confirm.take() else {
            return FlowFx::<MakeWallet>::none();
        };
        self.flight.adding = true;
        self.flight.unchecked = standing.sheet.unchecked(&standing.ticks);
        let confirm = standing.sheet.into_confirm();
        self.flight.ticked = standing
            .ticks
            .contains(&true)
            .then(|| (Box::new(confirm.policy.clone()), standing.ticks));
        FlowFx::<MakeWallet>::none().change(ConfirmWallet(confirm), false, |_, done| {
            FlowMsg::Own(Own::Confirmed(done))
        })
    }

    pub(crate) fn confirmed(
        &mut self,
        done: Result<WalletId, faraday_keys::Refusal>,
        cx: &Ctx<'_>,
    ) -> FlowFx<MakeWallet> {
        self.flight.adding = false;
        let ticked = self.flight.ticked.take();
        let unchecked = core::mem::take(&mut self.flight.unchecked);
        match done {
            Ok(id) => {
                let name = cx
                    .view
                    .session
                    .wallet(id)
                    .map(|w| w.name.clone())
                    .unwrap_or_default();
                let fx = self.made(id).note(Told::Added(name, unchecked));
                return match ticked {
                    Some((from, ticks)) => fx.out(Out::Ticked {
                        wallet: id,
                        from,
                        ticks,
                    }),
                    None => fx,
                };
            }
            Err(why) => self.refuse(Refusal::Keys(why)),
        }
        FlowFx::<MakeWallet>::none()
    }

    /// The wallet is in the session: Keys is done and Check opens. A single key made on the
    /// Keys card is checked as it is made (WALLETS, Make a new wallet): the wallet is marked
    /// checked at once, and Check opens with Back up now at its foot.
    fn made(&mut self, id: WalletId) -> FlowFx<MakeWallet> {
        let paths = self.flight.paths.take().unwrap_or(Paths::Empty);
        let added = !self.flight.known.contains(&id);
        self.flight.known.clear();
        self.draft.made = Some(Made {
            wallet: id,
            added,
            removed: Vec::new(),
            paths,
            addresses: core::mem::take(&mut self.flight.addresses),
            notice: self.flight.child.is_some(),
            child: self.flight.child.take(),
            checked: false,
            handed: false,
        });
        self.failed = None;
        self.confirm = None;
        self.card = None;
        self.close_xpub();
        self.at = Step::Check;
        let made_here = !self.draft.kind.multi()
            && self
                .flight
                .card_key
                .is_some_and(|fp| self.draft.slots.first() == Some(&Source::Here(fp)));
        if !made_here {
            return FlowFx::<MakeWallet>::none();
        }
        self.flight.marking = true;
        FlowFx::<MakeWallet>::none().change(MarkChecked(id), false, |_, done| {
            FlowMsg::Own(Own::Marked(done))
        })
    }

    /// Check's Continue. It matches marks the wallet checked this power-on and leaves Check open,
    /// its Continue now Back up now (and Move the money beside it where money is moved); Back up
    /// now begins Back up on it.
    pub(crate) fn check(&mut self) -> Result<FlowFx<MakeWallet>, Refusal> {
        let Some(made) = self.draft.made.as_mut() else {
            return Err(Refusal::NotOffered);
        };
        if made.checked {
            // Back up now.
            made.handed = true;
            return Ok(FlowFx::<MakeWallet>::none().out(Out::Checked {
                wallet: made.wallet,
            }));
        }
        self.flight.marking = true;
        Ok(
            FlowFx::<MakeWallet>::none().change(MarkChecked(made.wallet), false, |_, done| {
                FlowMsg::Own(Own::Marked(done))
            }),
        )
    }

    pub(crate) fn marked(&mut self, done: Result<(), faraday_keys::Refusal>) -> FlowFx<MakeWallet> {
        self.flight.marking = false;
        // Check stays open, its foot now Back up now (WALLETS, Make a new wallet).
        match (done, self.draft.made.as_mut()) {
            (Ok(()), Some(made)) => {
                made.checked = true;
                self.failed = None;
            }
            (Err(why), _) => self.refuse(Refusal::Keys(why)),
            (Ok(()), None) => {}
        }
        FlowFx::<MakeWallet>::none()
    }

    /// Whether Check's Path row offers Change: the kind has an account, the wallet was made here
    /// and nothing has used it yet: Back up has not begun, and a wallet this added is the last in
    /// the session.
    pub(crate) fn can_take_back(&self, view: &View<'_>) -> bool {
        let Some(made) = self.draft.made.as_ref() else {
            return false;
        };
        if !self.draft.has_account() || made.handed {
            return false;
        }
        if made.added {
            return view.session.wallets().last().map(|w| w.id) == Some(made.wallet);
        }
        true
    }

    /// Whether a key of the wallet made waits for its backup: no receive address of the wallet is
    /// shown or handed out as a code until it is written.
    pub(crate) fn receive_held(&self, view: &View<'_>) -> bool {
        self.draft
            .made
            .as_ref()
            .and_then(|made| view.session.wallet(made.wallet))
            .is_some_and(|w| {
                faraday_kernel::session::wallet_need(
                    w,
                    view.session.waiting(),
                    &faraday_kernel::session::held_fingerprints(view.session),
                ) == Some(faraday_kernel::session::Need::NotBackedUp)
            })
    }

    /// Check's Path Change: the made wallet is taken back and the card that carries the Account
    /// row opens with its stepper open. The keys stay in their slots; Keys' Continue makes the
    /// wallet again at the account chosen.
    pub(crate) fn take_back(&mut self, view: &View<'_>) -> FlowFx<MakeWallet> {
        if !self.can_take_back(view) {
            return FlowFx::<MakeWallet>::none();
        }
        let Some(made) = self.draft.made.as_ref() else {
            return FlowFx::<MakeWallet>::none();
        };
        if made.added {
            self.flight.removing = true;
            return FlowFx::<MakeWallet>::none().change(
                RemoveWallet(made.wallet),
                false,
                |_, done| FlowMsg::Own(Own::Removed(done)),
            );
        }
        self.taken_back();
        FlowFx::<MakeWallet>::none()
    }

    pub(crate) fn removed(
        &mut self,
        done: Result<(), faraday_keys::Refusal>,
    ) -> FlowFx<MakeWallet> {
        self.flight.removing = false;
        match done {
            Ok(()) => self.taken_back(),
            Err(why) => self.refuse(Refusal::Keys(why)),
        }
        FlowFx::<MakeWallet>::none()
    }

    /// The wallet is no longer made: Keys and Check are open again, and the step that carries the
    /// Account row is the one shown.
    pub(crate) fn taken_back(&mut self) {
        let _ = self.draft.take_back();
        self.failed = None;
        self.at = self.draft.account_card().unwrap_or(Step::Kind);
    }
}

/// Costs three address derivations. The wallet's first addresses as Check lists them: receive
/// 0/0 and 0/1, then change 1/0 (WALLETS, Make a new wallet). One that cannot be worked out ends
/// the list.
fn first_addresses(cx: &Ctx<'_>, policy: &WalletPolicy) -> Vec<Text> {
    [(false, 0), (false, 1), (true, 0)]
        .into_iter()
        .map_while(|(change, index)| {
            policy
                .address_at(cx.compute, cx.view.mode.network, change, index)
                .ok()
                .map(|a| Text::of(&a.to_string()))
        })
        .collect()
}
