use faraday_kernel::session::Changed;
use faraday_kernel::shared::Changed as Shared;
use faraday_kernel::{
    AtLock, Back, CancelOffer, Carried, Ctx, Ending, FlowFx, Loss, Notice, Onward, StepFlow, Steps,
    View,
};
use faraday_key_making::Way;
use faraday_present::vault_first::Taken;

use crate::cards::{Opening, key_file};
use crate::draft::Source;
use crate::kept::{COSIGNER, Offered};
use crate::kind::{NewKind, backup_form};
use crate::msg::{Out, Own, Press};
use crate::refusal::{Reason, Refusal};
use crate::state::{MakeWallet, OnCard};
use crate::steps::{Answer, Step};
use crate::vault_keys::locked_vault;

/// The Lock sheet's line for a key made here and not yet kept, and Cancel's question.
const ENTRIES: Loss = Loss::new("create.entries", |s| s.flow_loss_create_entries);
const MAKING: Loss = Loss::new("create.making", |s| s.flow_loss_create_making);
const MADE_KEY: Loss = Loss::new("create.made_key", |s| s.flow_loss_create_made_key);
const ANSWERS: Loss = Loss::new("create.answers", |s| s.flow_loss_create_answers);

impl MakeWallet {
    /// Words so far's page (the Pi's) closes with its step.
    fn shut_words_page(&mut self) {
        if let Some(card) = self.card.as_mut() {
            card.making.set_words_page(false);
        }
    }

    /// The steps a kind lists: Vault (asked first, F351 point 10), Kind, then Quorum for a
    /// multisig or Backup form for a single key, then Keys and Check.
    fn list(&self) -> Vec<Step> {
        let second = if self.draft.kind.multi() {
            Step::Quorum
        } else {
            Step::BackupForm
        };
        vec![Step::Vault, Step::Kind, second, Step::Keys, Step::Check]
    }

    /// The step after `s` in this kind's list.
    fn after(&self, s: Step) -> Step {
        let list = self.list();
        list.iter()
            .position(|x| *x == s)
            .and_then(|i| list.get(i + 1))
            .copied()
            .unwrap_or(s)
    }

    /// Whether the step's answer stands. Kind, Quorum and the backup form carry a default:
    /// Quorum's stands as an answer. The Vault question has none.
    fn answered(&self, s: Step) -> bool {
        match s {
            Step::Vault => self.draft.vault.answer().is_some(),
            Step::Kind => !self.draft.unchosen,
            Step::Quorum => true,
            Step::BackupForm => self.draft.backup.is_some(),
            Step::Keys => self.draft.built(),
            Step::Check => self.draft.made.as_ref().is_some_and(|m| m.checked),
        }
    }

    /// Why Keys' Continue is refused: what the make checks without a derivation (`cheap_refusal`,
    /// the one function both read). The derivation's own refusal (a path or policy the keys
    /// cannot make, the same key at two origins) shows at the foot after the press (F338).
    pub(crate) fn keys_unready(&self, view: &View<'_>) -> Option<Refusal> {
        if self.draft.built() {
            return None;
        }
        self.cheap_refusal(view)
    }

    /// A press on a step the flow is not on, or that is not drawn there, is refused.
    fn on(&self, step: Step) -> Option<Refusal> {
        if self.at != step {
            Some(Refusal::NotOffered)
        } else if self.draft.built() {
            Some(Refusal::Made)
        } else {
            None
        }
    }

    pub(crate) fn slot_in(&self, k: u8) -> bool {
        usize::from(k) < self.draft.slots.len()
    }

    fn refuses_press(&self, p: &Press, view: &View<'_>) -> Option<Refusal> {
        let multi = self.draft.kind.multi();
        match p {
            // The Vault part says which of its answers stand now.
            Press::Vault(v) => self
                .on(Step::Vault)
                .or_else(|| self.draft.vault.refuses(v, view).map(Refusal::Vault)),
            Press::Kind(i) => self
                .on(Step::Kind)
                .or_else(|| NewKind::at(*i).is_none().then_some(Refusal::NotOffered)),
            Press::MoreKinds => self.on(Step::Kind),
            Press::Backup(i) => self
                .on(Step::BackupForm)
                .or_else(|| (multi || backup_form(*i).is_none()).then_some(Refusal::NotOffered)),
            Press::M(_) | Press::N(_) => self
                .on(Step::Quorum)
                .or_else(|| (!multi).then_some(Refusal::NotOffered)),
            Press::Account(_) => {
                if self.draft.account_card() != Some(self.at) || !self.draft.has_account() {
                    Some(Refusal::NotOffered)
                } else if self.draft.built() {
                    Some(Refusal::Made)
                } else {
                    None
                }
            }
            Press::PathChange | Press::Path(_) => self
                .on(Step::Quorum)
                .or_else(|| (!self.draft.kind.has_bip87()).then_some(Refusal::NotOffered)),
            Press::SharesInfo => self.on(Step::BackupForm),
            Press::PathInfo => self
                .on(Step::Quorum)
                .or_else(|| (!self.draft.kind.has_bip87()).then_some(Refusal::NotOffered)),
            Press::SlotHere(k, fp) => self.on(Step::Keys).or_else(|| {
                if !self.slot_in(*k) {
                    Some(Refusal::NotOffered)
                } else if view.session.keys().position(*fp).is_none() {
                    Some(Refusal::NotHeld)
                } else {
                    self.draft
                        .slot_of(*fp)
                        .filter(|other| *other != usize::from(*k))
                        .map(|other| Refusal::KeyTaken {
                            slot: *k,
                            other: u8::try_from(other).unwrap_or(u8::MAX),
                        })
                }
            }),
            Press::UnlockVault(file) => self.on(Step::Keys).or_else(|| {
                (locked_vault(view, *file).is_none() || self.pick_slot().is_none())
                    .then_some(Refusal::NotOffered)
            }),
            Press::SlotVault(k, fp) => self
                .on(Step::Keys)
                .or_else(|| self.vault_key_refusal(*k, *fp, view)),
            Press::MakingKeep | Press::MakingDiscard => self
                .card_on_keys()
                .or_else(|| self.asked.is_none().then_some(Refusal::NotOffered)),
            Press::SlotPick(k) | Press::SlotClear(k) => self
                .on(Step::Keys)
                .or_else(|| (!self.slot_in(*k)).then_some(Refusal::NotOffered)),
            Press::SlotLater(k) => self
                .on(Step::Keys)
                .or_else(|| (!multi || !self.slot_in(*k)).then_some(Refusal::NotOffered)),
            // A cosigner's slot, empty or left for later, has its xpub scanned, or opens the field
            // for a typed one; the field open again closes it.
            Press::Scan(k) | Press::XpubOpen(k) => self
                .on(Step::Keys)
                .or_else(|| (!self.draft.takes_cosigner(*k)).then_some(Refusal::NotOffered)),
            Press::SlotFile(k, id) => self.on(Step::Keys).or_else(|| {
                let offered = self.draft.takes_cosigner(*k)
                    && view
                        .session
                        .inbox()
                        .iter()
                        .any(|f| f.id == *id && key_file(f));
                (!offered).then_some(Refusal::NotOffered)
            }),
            Press::KeyOut(k, _) => self
                .on(Step::Keys)
                .or_else(|| self.out_key(*k).is_none().then_some(Refusal::NotOffered)),
            Press::XpubTake => self.on(Step::Keys).or_else(|| {
                self.draft
                    .xpub_slot
                    .is_none()
                    .then_some(Refusal::NotOffered)
            }),
            Press::KeyOnCard(k) => self.on(Step::Keys).or_else(|| {
                // Not on the slot whose making already stands: New key is not drawn there.
                if !self.slot_in(*k) || self.card.as_ref().is_some_and(|c| c.adding || c.slot == *k)
                {
                    Some(Refusal::NotOffered)
                } else if self.codex32_single() && self.pass_typed() {
                    // The worksheet's key takes the slot from the key a passphrase is typed for.
                    Some(Refusal::PassphraseTyped)
                } else if !multi {
                    // Words are made on this card; codex32 shares on the worksheet's cards.
                    self.draft
                        .backup
                        .is_none()
                        .then_some(Refusal::BackupFormUnanswered)
                } else {
                    None
                }
            }),
            // The card's own presses are drawn only at Keys. A making in place has no Change:
            // its own Clear and Make again drop what it holds.
            Press::CardAway => self.card_on_keys().or_else(|| match self.card.as_ref() {
                Some(c) if !c.adding && !c.in_place => None,
                _ => Some(Refusal::NotOffered),
            }),
            // The key locked in takes the slot from the key a passphrase is typed for.
            Press::Lock if self.pass_typed() => Some(Refusal::PassphraseTyped),
            Press::Lock => self.card_on_keys().or_else(|| match self.card.as_ref() {
                Some(c) => faraday_key_making::lock_refusal(&c.making, view).map(Refusal::Lock),
                None => Some(Refusal::NotOffered),
            }),
            // Make again and Add a passphrase stand under the words made, until the key is added;
            // Add a passphrase once.
            Press::MakeAgain => self.card_on_keys().or_else(|| match self.card.as_ref() {
                Some(c) if !c.adding && c.making.made() && !c.making.locked() => None,
                _ => Some(Refusal::NotOffered),
            }),
            Press::AddPassphrase => self.card_on_keys().or_else(|| match self.card.as_ref() {
                Some(c) if !c.adding && c.making.made() && !c.making.locked() && !c.passphrase => {
                    None
                }
                _ => Some(Refusal::NotOffered),
            }),
            // Other ways once a count is chosen, before the words are made.
            Press::OtherWays => self.card_on_keys().or_else(|| match self.card.as_ref() {
                Some(c)
                    if !c.adding
                        && c.length
                        && !c.making.made()
                        && !c.making.locked()
                        && !c.other_ways =>
                {
                    None
                }
                _ => Some(Refusal::NotOffered),
            }),
            Press::Making(p) => self.refuses_making(&faraday_key_making::Msg::Press(p.clone())),
            // A key typed into the rolls' box is taken as a key typed on the page.
            Press::EntryKey(_) | Press::XpubField(_) | Press::XpubKey(_) => None,
            // The passphrase pair is on the card once Add a passphrase was pressed over the words
            // made, until Lock in.
            Press::SlotPass(_) | Press::SlotPassKey(_) => self.refuses_slot_pass(),
            Press::SlotPassAdd => self.refuses_slot_pass_add(),
            Press::Pass(_) | Press::PassKey(_) => {
                self.card_on_keys().or_else(|| match self.card.as_ref() {
                    Some(c) if c.pair_open() => None,
                    _ => Some(Refusal::NotOffered),
                })
            }
            Press::TakeBack => {
                if self.at != Step::Check || !self.can_take_back(view) {
                    Some(Refusal::NotOffered)
                } else {
                    None
                }
            }
            Press::MoveMoney => {
                (self.at != Step::Check || self.draft.moving.is_none() || !self.draft.built())
                    .then_some(Refusal::NotOffered)
            }
            Press::Descriptor => {
                (self.at != Step::Check || !self.draft.built()).then_some(Refusal::NotOffered)
            }
            Press::Address(n) => (self.at != Step::Check
                || self.receive_held(view)
                || !self
                    .draft
                    .made
                    .as_ref()
                    .is_some_and(|m| usize::from(*n) < m.addresses.len()))
            .then_some(Refusal::NotOffered),
            Press::Confirm | Press::Decline | Press::Tick(_) => {
                self.confirm.is_none().then_some(Refusal::NotOffered)
            }
            Press::NoticeOk => {
                (!self.draft.made.as_ref().is_some_and(|m| m.notice)).then_some(Refusal::NotOffered)
            }
        }
    }

    pub(crate) fn refuses_making(&self, msg: &faraday_key_making::Msg) -> Option<Refusal> {
        use faraday_key_making::{CARD_COUNTS, Msg as M, Press as P, Way};
        match self.card.as_ref() {
            Some(c) if !c.adding && MakeWallet::card_takes(msg) => match msg {
                // The card is placed whatever the step but drawn only at Keys: what a person
                // presses on it is taken there alone. The generator's answer is not a
                // press and lands wherever the flow is.
                M::Press(_) | M::Pass(_) if self.at != Step::Keys => Some(Refusal::NotOffered),
                // Nor on a card whose slot is not the slot drawn.
                M::Press(_) | M::Pass(_) if self.pick_slot() != Some(usize::from(c.slot)) => {
                    Some(Refusal::NotOffered)
                }
                // The card offers 12 and 24 words (F282); a count is chosen before anything else.
                M::Press(P::Words(n)) if !CARD_COUNTS.contains(n) => Some(Refusal::NotOffered),
                // The count stands once the words are made: Make again keeps it.
                M::Press(P::Words(_)) if c.making.made() => Some(Refusal::NotOffered),
                M::Press(P::Words(_)) => None,
                M::Press(_) if !c.length => Some(Refusal::NotOffered),
                // The ways are drawn once Other ways is pressed; the way is chosen before the
                // words are made.
                M::Press(P::Way(i)) => match Way::at(*i) {
                    Some(_) if c.other_ways && !c.making.made() => None,
                    _ => Some(Refusal::NotOffered),
                },
                // Make the words only when there is enough to make them from.
                M::Press(P::Finish) if !c.making.ready() => Some(Refusal::NotOffered),
                // Show the words made, where they stand behind the eye.
                M::Press(P::Show) if !(c.making.made() && c.making.words_behind_eye()) => {
                    Some(Refusal::NotOffered)
                }
                // The passphrase pair takes keys once Add a passphrase opened it.
                M::Pass(_) if !c.pair_open() => Some(Refusal::NotOffered),
                _ => None,
            },
            _ => Some(Refusal::NotOffered),
        }
    }

    /// The card's presses are refused off Keys, where it is not drawn.
    fn card_on_keys(&self) -> Option<Refusal> {
        (self.at != Step::Keys).then_some(Refusal::NotOffered)
    }

    /// A press of the flow's own.
    fn press(&mut self, p: Press, cx: &Ctx<'_>) -> FlowFx<MakeWallet> {
        match p {
            // An answer moves on to Kind by itself; the warning keeps the step.
            Press::Vault(v) => match self.draft.vault.take(v, &cx.view) {
                Taken::Answered => self.at = self.after(Step::Vault),
                Taken::Stays => {}
                Taken::Vaults => return FlowFx::<MakeWallet>::none().out(Out::Vaults),
            },
            Press::Kind(i) => {
                if let Some(kind) = NewKind::at(i) {
                    // Another kind drops what the card was making (F282, Leaving); the kind
                    // already ticked keeps it.
                    if kind != self.draft.kind {
                        self.close_card();
                    }
                    self.draft.choose_kind(kind);
                    self.close_card_past_slots();
                    // A kind moves on by itself, and so does the kind already ticked, pressed
                    // again: that is how the default is taken.
                    self.at = self.after(Step::Kind);
                }
            }
            Press::MoreKinds => self.draft.more_kinds = true,
            Press::Backup(i) => {
                if let Some(form) = backup_form(i) {
                    // Another backup form drops what the card was making (F282, Leaving).
                    if self.draft.backup != Some(form) {
                        self.close_card();
                    }
                    self.draft.choose_backup(form);
                    self.at = self.after(Step::BackupForm);
                }
            }
            Press::M(d) => self.draft.step_m(d),
            Press::N(d) => {
                self.draft.step_n(d);
                self.close_card_past_slots();
            }
            Press::Account(d) => self.draft.step_account(d),
            Press::PathChange => self.draft.open_path(),
            Press::Path(bip87) => self.draft.choose_path(bip87),
            Press::SharesInfo | Press::PathInfo => {}
            Press::SlotHere(k, fp) => {
                self.draft.set_slot(k, Source::Here(fp));
                self.close_card_of(k);
            }
            Press::UnlockVault(file) => {
                if let Some(vault) = locked_vault(&cx.view, file) {
                    let name = vault.name.clone();
                    return FlowFx::<MakeWallet>::none().out(Out::Unlock(file, name));
                }
            }
            Press::SlotVault(k, fp) => return self.load_vault_key(k, fp, &cx.view),
            Press::SlotPick(k) if self.asks_over_making(Opening::Pick(k)) => {}
            Press::SlotPick(k) => {
                self.close_card_of_other(k);
                self.close_xpub();
                self.draft.pick = Some(k);
            }
            Press::SlotLater(k) => {
                self.draft.set_slot(k, Source::Later);
                self.close_card_of(k);
            }
            Press::SlotClear(k) => {
                self.draft.set_slot(k, Source::Empty);
                if self.draft.xpub_slot == Some(k) {
                    self.close_xpub();
                }
            }
            Press::Scan(k) => return MakeWallet::scan(k),
            Press::SlotFile(k, id) => return MakeWallet::read_file(k, id),
            Press::KeyOut(k, how) => match self.key_out(k, how, cx) {
                Ok(fx) => return fx,
                Err(why) => self.refuse(why),
            },
            Press::XpubOpen(k) => {
                if self.draft.xpub_slot == Some(k) {
                    self.close_xpub();
                } else {
                    self.close_xpub();
                    self.draft.xpub_slot = Some(k);
                    // One field takes keys, the one pressed last: the making's passphrase pair
                    // on this slot gives them up to the field.
                    if let Some(card) = self.card.as_mut().filter(|c| c.slot == k) {
                        card.pass_focus = false;
                    }
                }
            }
            Press::XpubTake => return self.take_typed(cx),
            // A single key backed up as codex32 shares is made on the worksheet's cards, New
            // key's own, which the parent opens for the slot (`main`'s New key, F240).
            Press::KeyOnCard(_) if self.codex32_single() => {
                self.close_card();
                return FlowFx::<MakeWallet>::none().out(Out::Codex32);
            }
            Press::KeyOnCard(k) if self.asks_over_making(Opening::Card(k)) => {}
            Press::KeyOnCard(k) => self.open_card(k),
            Press::CardAway => self.close_card(),
            Press::MakingKeep => self.asked = None,
            Press::MakingDiscard => {
                if let Some(opening) = self.asked.take() {
                    self.close_card();
                    return self.press(opening.press(), cx);
                }
            }
            Press::Lock => return self.card_lock(cx),
            Press::MakeAgain => self.make_again(),
            Press::SlotPassAdd => return self.slot_pass_add(),
            // Turned into the fields' own message (`From<Press>`).
            Press::SlotPass(_) | Press::SlotPassKey(_) => {}
            Press::AddPassphrase => {
                if let Some(card) = self.card.as_mut() {
                    card.passphrase = true;
                }
            }
            Press::OtherWays => {
                if let Some(card) = self.card.as_mut() {
                    card.other_ways = true;
                }
            }
            Press::Making(p) => return self.making_msg(faraday_key_making::Msg::Press(p), cx),
            Press::Pass(p) => {
                if !matches!(p, faraday_pass_field::Press::Eye)
                    && let Some(card) = self.card.as_mut()
                {
                    card.pass_focus = true;
                    // The pair pressed takes keys from a typed-xpub field open on its slot,
                    // which closes, forgetting what was typed, as Escape does.
                    let slot = card.slot;
                    if self.draft.xpub_slot == Some(slot) {
                        self.close_xpub();
                    }
                }
                return self.making_msg(
                    faraday_key_making::Msg::Pass(faraday_pass_field::Msg::Press(p)),
                    cx,
                );
            }
            Press::EntryKey(t) => return self.typed(t.key, cx),
            Press::XpubField(p) => return self.xpub_msg(faraday_text_field::Msg::Press(p), cx),
            Press::XpubKey(t) => return self.xpub_msg(faraday_text_field::Msg::Key(t.key), cx),
            Press::PassKey(t) => {
                return self.making_msg(
                    faraday_key_making::Msg::Pass(faraday_pass_field::Msg::Key(t.key, t.by.into())),
                    cx,
                );
            }
            Press::TakeBack => return self.take_back(&cx.view),
            Press::MoveMoney => {
                if let Some(from) = self.draft.moving {
                    return FlowFx::<MakeWallet>::none().out(Out::MoveMoney { from });
                }
            }
            Press::Descriptor => {
                if let Some(w) = self
                    .draft
                    .made
                    .as_ref()
                    .and_then(|made| cx.view.session.wallet(made.wallet))
                {
                    let text = w.policy.to_descriptor_checksummed();
                    return FlowFx::<MakeWallet>::none()
                        .out(Out::Code(faraday_kernel::CodeOf::Descriptor(w.id), text));
                }
            }
            Press::Address(n) => {
                if let Some(a) = self
                    .draft
                    .made
                    .as_ref()
                    .and_then(|m| m.addresses.get(usize::from(n)))
                {
                    return FlowFx::<MakeWallet>::none()
                        .out(Out::Code(faraday_kernel::CodeOf::Address, a.clone()));
                }
            }
            Press::Confirm => return self.confirm_sheet(),
            Press::Decline => self.confirm = None,
            Press::Tick(n) => {
                if let Some(standing) = self.confirm.as_mut() {
                    standing.sheet.tick(usize::from(n));
                }
            }
            Press::NoticeOk => {
                if let Some(made) = self.draft.made.as_mut() {
                    made.notice = false;
                }
            }
        }
        FlowFx::<MakeWallet>::none()
    }

    /// Another slot opened puts away the card that was making a key for a different slot.
    fn close_card_of_other(&mut self, slot: u8) {
        if self.card.as_ref().is_some_and(|c| c.slot != slot) {
            self.close_card();
        }
    }

    /// A card whose slot the key count no longer reaches (fewer keys, or another kind) is put
    /// away as leaving it puts it away, so its making is held under no drawn slot.
    fn close_card_past_slots(&mut self) {
        if self
            .card
            .as_ref()
            .is_some_and(|c| usize::from(c.slot) >= self.draft.slots.len())
        {
            self.close_card();
        }
    }

    /// A card whose slot is no longer the slot being picked (another slot emptied before it, or
    /// none is picked) is put away and wiped, so its making is never held, and never takes a key,
    /// under a slot that is not drawn; the slot picked then stands its own making in place.
    fn close_card_off_pick(&mut self) {
        let picked = self.pick_slot();
        if self
            .card
            .as_ref()
            .is_some_and(|c| Some(usize::from(c.slot)) != picked)
        {
            self.close_card();
        }
    }

    /// The typed-xpub field is drawn only on the slot being picked, while it takes a cosigner's
    /// key. Off it the field closes, what was typed forgotten, so it never takes the keys typed for
    /// what is drawn.
    fn close_xpub_off_pick(&mut self) {
        let Some(slot) = self.draft.xpub_slot else {
            return;
        };
        if self.pick_slot() != Some(usize::from(slot)) || !self.draft.takes_cosigner(slot) {
            self.close_xpub();
        }
    }

    /// A slot filled another way puts away the card that was making its key.
    pub(crate) fn close_card_of(&mut self, slot: u8) {
        if self.card.as_ref().is_some_and(|c| c.slot == slot) {
            self.close_card();
        }
    }
}

impl StepFlow for MakeWallet {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;
    const JOBS: &'static [faraday_kernel::JobKind] = &[];

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: self.list(),
            known: !self.draft.unchosen,
        }
    }

    fn at(&self) -> Step {
        self.at
    }

    fn guide_part(&self, s: Step) -> Option<&'static str> {
        Some(match s {
            Step::Vault => "create.vault",
            Step::Kind => "create.kind",
            Step::Quorum => "create.quorum",
            Step::BackupForm => "create.backup-form",
            // A key being made on the card by dice, flips or coins has the dice's own section,
            // which the strip's info button opens too.
            Step::Keys => match self.card.as_ref() {
                Some(c)
                    if !c.adding
                        && matches!(
                            c.making.pad_way(),
                            Way::DiceWords
                                | Way::DiceHashed
                                | Way::DiceSixAsZero
                                | Way::DiceFlips
                                | Way::Coins
                        ) =>
                {
                    "keygen.dice"
                }
                _ => "create.keys",
            },
            Step::Check => "create.check",
        })
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        if !self.answered(s) {
            return None;
        }
        let d = &self.draft;
        Some(match s {
            Step::Vault => Answer::Vault(d.vault.answer()?.clone()),
            Step::Kind => Answer::Kind(d.kind),
            Step::Quorum => Answer::Quorum { m: d.m, n: d.n },
            Step::BackupForm => Answer::Backup(d.backup?),
            Step::Keys => Answer::Keys {
                filled: d.filled(),
                of: d.slots.len(),
                waiting: d.waiting(),
            },
            Step::Check => Answer::Check(d.made.as_ref()?.wallet),
        })
    }

    /// The wallet made stays made: Back goes no further than Check.
    fn back_stop(&self) -> Option<Step> {
        self.draft.built().then_some(Step::Keys)
    }

    fn running(&self) -> bool {
        let f = &self.flight;
        f.adding
            || f.following
            || f.marking
            || f.removing
            || f.passes.live()
            || self
                .card
                .as_ref()
                .is_some_and(|c| c.adding || c.making.device_asked())
    }

    fn begun(&self) -> bool {
        let d = &self.draft;
        !d.unchosen || d.filled() > 0 || d.built()
    }

    /// Cancel asks on `main`'s rule (`cancel_loses`): while entries or a locked-in key made on
    /// the card are kept nowhere, once the wallet is made or handed to Back up, and once any card
    /// past Kind is answered.
    fn cancel(&self) -> CancelOffer {
        let card = self
            .card
            .as_ref()
            .is_some_and(|c| c.making.entered_any() || c.making.locked());
        if card {
            return CancelOffer::Ask(ENTRIES);
        }
        let d = &self.draft;
        let handed = d.made.as_ref().is_some_and(|m| m.handed);
        let answered = d.built()
            || handed
            || d.backup.is_some()
            || d.filled() > 0
            || matches!(self.at, Step::Keys | Step::Check)
            || d.m != 2
            || d.n != 3
            || d.account != 0
            || d.bip87;
        if answered {
            CancelOffer::Ask(ANSWERS)
        } else {
            CancelOffer::Now
        }
    }

    /// Only after `Moves`: the cosigner offered, for the build in the mode moved to.
    fn carry(&mut self, into: &mut Carried) {
        if let Some(offered) = self.moved.take() {
            into.put(COSIGNER, &offered);
        }
    }

    /// After a move, the cosigner it carried: the draft as it was, its page shown, and the key
    /// taken in again (03 §7.4, A36). Else a new flow.
    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (MakeWallet, FlowFx<MakeWallet>) {
        let mut flow = MakeWallet::new();
        let Some(offered) = carried.take::<Offered>(COSIGNER) else {
            return (flow, FlowFx::<MakeWallet>::none());
        };
        flow.draft = offered.draft();
        flow.at = offered.at;
        flow.place_card(&cx.view);
        let fx = FlowFx::<MakeWallet>::none().out(Out::Open);
        let again = flow.again(offered.slot, &offered.key, cx);
        (flow, fx.and(again))
    }

    /// Quorum holds several values, so it has Continue. Vault, Kind and the backup form are one
    /// choice each and move on by themselves. Keys is the act of making the wallet and Check's is
    /// the person's answer that it matches: each has its own word. While the make waits on its
    /// confirm sheet, the sheet's hold adds the wallet and Continue is not offered (F254).
    fn onward(&self, view: &View<'_>) -> Onward<Refusal> {
        match self.at {
            Step::Vault | Step::Kind | Step::BackupForm => Onward::Hidden,
            Step::Quorum => Onward::Ready,
            Step::Keys if self.confirm.is_some() => Onward::Hidden,
            Step::Keys => Onward::of(self.keys_unready(view)),
            Step::Check if self.draft.made.is_some() => Onward::Ready,
            Step::Check => Onward::Hidden,
        }
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<MakeWallet>, Refusal> {
        match self.at {
            Step::Vault => {
                if self.draft.vault.answer().is_none() {
                    return Err(Refusal::VaultUnanswered);
                }
                self.at = self.after(Step::Vault);
                Ok(FlowFx::<MakeWallet>::none())
            }
            Step::Kind => {
                if self.draft.unchosen {
                    return Err(Refusal::NoKind);
                }
                self.at = self.after(Step::Kind);
                Ok(FlowFx::<MakeWallet>::none())
            }
            Step::Quorum => {
                self.at = Step::Keys;
                Ok(FlowFx::<MakeWallet>::none())
            }
            Step::BackupForm => {
                if self.draft.backup.is_none() {
                    return Err(Refusal::BackupFormUnanswered);
                }
                self.at = Step::Keys;
                Ok(FlowFx::<MakeWallet>::none())
            }
            Step::Keys if self.confirm.is_some() => Err(Refusal::NotOffered),
            Step::Keys if self.draft.built() => {
                self.at = Step::Check;
                Ok(FlowFx::<MakeWallet>::none())
            }
            Step::Keys => self.make(cx),
            Step::Check => self.check(),
        }
    }

    /// Leaving the Keys step puts away the key being made on its card (its words and entries are
    /// wiped with it), so Back or a row of Your choices asks first, naming what goes (F351 point
    /// 8).
    fn loses(&self, to: Step) -> Option<Loss> {
        // Back over "Discard this key?" only puts the question away (`back`): nothing goes.
        if self.at != Step::Keys || to == Step::Keys || self.asked.is_some() {
            return None;
        }
        let card = self.card.as_ref().filter(|c| !c.adding)?;
        if card.making.locked() {
            Some(MADE_KEY)
        } else if card.making.entered_any() {
            Some(MAKING)
        } else {
            None
        }
    }

    fn drop_work(&mut self) {
        self.close_card();
    }

    fn back(&mut self) -> Back {
        // Back over "Discard this key?" puts the question away and keeps the making and the step.
        if self.asked.take().is_some() {
            return Back::Stepped;
        }
        // A step change takes the card's words, and the words so far and their page, off the
        // screen.
        self.reveal.hide();
        self.shut_words_page();
        // Back from the Vault question's warning returns to the question (F351 point 10).
        if self.at == Step::Vault && self.draft.vault.unwarn() {
            return Back::Stepped;
        }
        let list = self.list();
        match list.iter().position(|s| *s == self.at) {
            Some(n) if n > 0 => {
                self.at = list[n - 1];
                Back::Stepped
            }
            _ => Back::Leave,
        }
    }

    /// A row of Your choices opens its step when every step before it is answered.
    fn open(&mut self, s: Step) -> bool {
        if self.running() {
            return false;
        }
        let list = self.list();
        let Some(at) = list.iter().position(|x| *x == s) else {
            return false;
        };
        if !list[..at].iter().all(|e| self.answered(*e)) {
            return false;
        }
        self.reveal.hide();
        self.shut_words_page();
        self.at = s;
        true
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<MakeWallet> {
        let fx = self.own_msg(m, cx);
        self.settle(&cx.view);
        fx
    }

    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<MakeWallet> {
        let fx = self.notice_of(n, cx);
        self.settle(&cx.view);
        fx
    }
    /// The person ended the creation: the key-on-card's entries and passphrase pair empty and
    /// the words put away, unless the session's answer to a key is still awaited. A making in
    /// place stands again fresh.
    fn discard(&mut self) {
        if let Some(card) = self.card.as_mut()
            && !card.adding
        {
            AtLock::at_lock(&mut card.making);
            let again = card.in_place.then_some(card.slot);
            self.card = again.map(OnCard::placed);
        }
        if let Some(p) = self.slot_pass.as_mut() {
            AtLock::at_lock(&mut p.field);
        }
        self.reveal.forget();
        self.close_xpub();
    }

    fn refuses(&self, m: &Own, view: &View<'_>) -> Option<Refusal> {
        // The wallet confirmation sheet is modal: while it stands only its hold, its Cancel and the
        // ticks of its keys are live, so nothing under it changes the wallet it shows (F254).
        let under_sheet = match m {
            Own::Press(Press::Confirm | Press::Decline | Press::Tick(_)) => false,
            Own::Press(_)
            | Own::Making(_)
            | Own::Xpub(_)
            | Own::Offered(..)
            | Own::FileRead(..)
            | Own::From(_)
            | Own::FromKey(_)
            | Own::MultisigWith(_)
            | Own::AddPassphrase(_)
            | Own::OpenOn(_)
            | Own::SlotPass(_)
            | Own::Key(_) => true,
            _ => false,
        };
        if under_sheet && self.confirm.is_some() {
            return Some(Refusal::NotOffered);
        }
        match m {
            Own::Press(p) => self.refuses_press(p, view),
            Own::Making(msg) => self.refuses_making(msg),
            Own::Xpub(_) => self
                .draft
                .xpub_slot
                .is_none()
                .then_some(Refusal::NotOffered),
            // A slot filled since the scan or the file's read was asked is answered on the card (`offered`).
            Own::Offered(slot, _) | Own::FileRead(slot, ..) => {
                if self.draft.built() {
                    Some(Refusal::Made)
                } else if self.draft.takes_cosigner(*slot) || self.draft.holds_key(*slot) {
                    None
                } else {
                    Some(Refusal::NotOffered)
                }
            }
            Own::From(id) => view
                .session
                .wallet(*id)
                .and_then(|w| NewKind::of(&w.policy))
                .is_none()
                .then_some(Refusal::NotOffered),
            Own::FromKey(fp) | Own::MultisigWith(fp) | Own::AddPassphrase(fp) => view
                .session
                .keys()
                .position(*fp)
                .is_none()
                .then_some(Refusal::NotOffered),
            Own::SlotPass(_) => self.refuses_slot_pass(),
            // No slot waits any more: the key is filed all the same, and the note says where.
            Own::ScannedElsewhere(_)
            | Own::MoveFrom(_)
            | Own::Filed(_)
            | Own::FiledRead(..)
            | Own::SlotKey(..)
            | Own::KeyPlaced(_)
            | Own::OpenOn(_)
            | Own::Codex32Made(_)
            | Own::Codex32Typed(_)
            | Own::Followed(..)
            | Own::Added(..)
            | Own::VaultLoaded(..)
            | Own::Held
            | Own::SlotPassed(..)
            | Own::WalletAdded(_)
            | Own::Confirmed(_)
            | Own::Marked(_)
            | Own::Removed(_)
            | Own::BackUpBegun(_)
            | Own::BackedUp
            | Own::Reveal(_)
            | Own::Key(_) => None,
        }
    }

    /// Cancel ends the creation, as `main`'s flow end did: the words and entries are wiped and
    /// the state is a fresh one, so nothing stays begun and reopening starts on the Vault question.
    fn cancelled(&mut self) -> Ending {
        AtLock::at_lock(self);
        Ending::Cancelled
    }
}

impl MakeWallet {
    fn own_msg(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<MakeWallet> {
        match m {
            Own::Press(p) => self.press(p, cx),
            Own::Making(msg) => self.making_msg(msg, cx),
            Own::Xpub(msg) => self.xpub_msg(msg, cx),
            Own::Offered(slot, text) => self.offered(slot, &text, cx).unwrap_or_else(|why| {
                self.refuse(Refusal::Cosigner(why));
                FlowFx::<MakeWallet>::none()
            }),
            Own::FileRead(slot, id, read) => self.file_read(slot, id, read, cx),
            Own::ScannedElsewhere(bytes) => MakeWallet::scanned_elsewhere(bytes),
            Own::Filed(done) => self.filed(done),
            Own::FiledRead(slot, name, read) => self.filed_read(slot, name, read, cx),
            Own::SlotKey(slot, fp) => {
                self.slot_key(slot, fp, &cx.view);
                FlowFx::<MakeWallet>::none()
            }
            Own::KeyPlaced(done) => self.key_placed(done, cx),
            Own::From(id) => {
                self.begin_from(id, cx);
                self.load_wanted(&cx.view)
            }
            Own::FromKey(fp) => {
                self.begin_from_key(fp, 1, cx);
                FlowFx::<MakeWallet>::none().out(Out::Open)
            }
            Own::MultisigWith(fp) => {
                self.begin_from_key(fp, 2, cx);
                FlowFx::<MakeWallet>::none().out(Out::Open)
            }
            Own::AddPassphrase(fp) => {
                self.begin_add_passphrase(fp, cx);
                FlowFx::<MakeWallet>::none().out(Out::Open)
            }
            Own::SlotPass(msg) => self.slot_pass_msg(msg, cx),
            Own::SlotPassed(ticket, done) => self.slot_passed(ticket, done, cx),
            // A Tools tile of one kind of wallet: the kind is taken on its Kind card, and held
            // ticked under the Vault question, which moves on to it. A wallet already under way
            // keeps what it has.
            Own::OpenOn(kind) => {
                if self.at == Step::Kind {
                    return self.press(Press::Kind(kind.index()), cx);
                }
                if self.at == Step::Vault && !self.draft.built() {
                    self.draft.choose_kind(kind);
                }
                FlowFx::<MakeWallet>::none()
            }
            // A wallet still being made keeps what it has, as `main`'s did, and is the one the
            // money moves to; a finished one gives way to a new one.
            Own::MoveFrom(id) => {
                if self.draft.built() {
                    AtLock::at_lock(self);
                }
                self.draft.moving = Some(id);
                FlowFx::<MakeWallet>::none()
            }
            Own::Codex32Made(made) => self.codex32_made(made, cx),
            Own::Codex32Typed(fp) => self.codex32_typed(fp, cx),
            Own::Followed(slot, key, answer) => self.followed(slot, key, answer),
            Own::Added(slot, done) => self.card_added(slot, done, cx),
            Own::VaultLoaded(ask, done) => {
                self.vault_key_loaded(ask, done);
                self.load_wanted(&cx.view)
            }
            Own::Held => FlowFx::<MakeWallet>::none(),
            Own::WalletAdded(done) => self.wallet_added(done, cx),
            Own::Confirmed(done) => self.confirmed(done, cx),
            Own::Marked(done) => self.marked(done),
            Own::Removed(done) => self.removed(done),
            Own::Reveal(a) => self.revealed(a),
            Own::Key(key) => self.typed(key, cx),
            Own::BackUpBegun(wallet) => {
                if let Some(made) = self.draft.made.as_mut().filter(|m| m.wallet == wallet) {
                    made.handed = true;
                }
                FlowFx::<MakeWallet>::none()
            }
            Own::BackedUp => {
                // The creation ends with the checklist it handed the wallet to (`main`'s
                // `flow_finished_on`); the composite sends this only for the Back up begun from Create.
                if self.draft.made.as_ref().is_some_and(|m| m.handed) {
                    AtLock::at_lock(self);
                }
                FlowFx::<MakeWallet>::none().out(Out::Leave(Ending::Finished))
            }
        }
    }

    fn notice_of(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<MakeWallet> {
        match n {
            // A key removed from the session is taken out of the flow's slots (fix 083d29bc5).
            Notice::Shared(Shared::Session(Changed::KeyGone(_))) => {
                let keys = cx.view.session.keys();
                let gone: Vec<_> = self
                    .draft
                    .slots
                    .iter()
                    .filter_map(|s| match s {
                        Source::Here(fp) if keys.position(*fp).is_none() => Some(*fp),
                        _ => None,
                    })
                    .collect();
                for fp in gone {
                    self.draft.key_gone(fp);
                }
            }
            // The made wallet left the session: the creation is as after Change on Check.
            Notice::Shared(Shared::Session(Changed::WalletGone(id))) => {
                if self.draft.made.as_ref().is_some_and(|m| m.wallet == *id) {
                    self.flight.removing = false;
                    self.taken_back();
                }
            }
            // A page left keeps the creation as it was until a lock (A13); the words' ask is
            // dropped, so an answer after the page was left opens nothing.
            Notice::Left => self.reveal.forget(),
            // The move's lock stopped: the session stays on its network, and a plain lock later
            // carries no cosigner across.
            Notice::LockStopped => self.moved = None,
            Notice::Facts(_) | Notice::Hide | Notice::Shared(_) => {}
        }
        FlowFx::<MakeWallet>::none()
    }

    /// After every message and notice: a vault key's load whose slot changed since it was asked
    /// is void, and so is the wallet confirmation sheet once a slot no longer holds what the
    /// sheet lists, and why something was refused once what it was refused for has changed; a making on a slot that is no longer the one drawn is put away, wiped; the
    /// making stands in place on the slot that holds it (F282, Where).
    fn settle(&mut self, view: &View<'_>) {
        self.draft.vault.settle(view);
        self.void_stale_load();
        self.close_stale_slot_pass();
        self.close_card_off_pick();
        self.close_xpub_off_pick();
        self.place_card(view);
        if self
            .confirm
            .as_ref()
            .is_some_and(|standing| standing.slots != self.draft.slots)
        {
            self.confirm = None;
        }
        let now = self.made_of();
        Reason::settle(&mut self.failed, &now);
        Reason::settle(&mut self.xpub_note, &now);
    }
}
