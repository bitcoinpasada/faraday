//! Add a passphrase to a key loaded here, opened from Back up's passphrase line
//! (`docs/BACKUP-FLOW.md` §10.3): Create opens on Keys with the single key in its slot and the
//! passphrase's two fields open (the pass field part holds and filters what is typed); **Add a
//! passphrase** asks the session for the key the words and the passphrase make, which is another
//! key, and it takes the slot, so the wallet is another wallet. The passphrase leaves here in the
//! change and nothing of it stays.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{Hold, PassphraseThen, PassphrasedKey, WithPassphrase};
use faraday_kernel::{AtLock, Ctx, FlowFx, FlowMsg, Ticket};

use crate::draft::Source;
use crate::{MakeWallet, Own, Refusal};

/// The slot's passphrase fields while they are open.
pub(crate) struct SlotPass {
    /// The key the passphrase goes on.
    pub(crate) key: Fingerprint,
    /// The two fields.
    pub(crate) field: faraday_pass_field::State,
}

impl MakeWallet {
    /// Opens Create on Keys with key `fp` in a single key's slot and the passphrase's fields open.
    pub(crate) fn begin_add_passphrase(&mut self, fp: Fingerprint, cx: &Ctx<'_>) {
        self.begin_from_key(fp, 1, cx);
        self.slot_pass = Some(SlotPass {
            key: fp,
            field: faraday_pass_field::State::pair(
                faraday_pass_field::Kind::Bip39,
                faraday_pass_field::Where::MakeSlot,
            )
            .waiting_for_eye(),
        });
    }

    /// Why the slot's passphrase fields take nothing: none are open, or the answer is awaited.
    pub(crate) fn refuses_slot_pass(&self) -> Option<Refusal> {
        match self.slot_pass.as_ref() {
            Some(_) if !self.flight.passes.live() && !self.draft.built() => None,
            _ => Some(Refusal::NotOffered),
        }
    }

    /// A passphrase is typed in the slot's fields, in one or both, and not added.
    pub(crate) fn pass_typed(&self) -> bool {
        self.slot_pass.as_ref().is_some_and(|p| p.field.holds_any())
    }

    /// A key or a press on the fields.
    pub(crate) fn slot_pass_msg(
        &mut self,
        msg: faraday_pass_field::Msg,
        cx: &Ctx<'_>,
    ) -> FlowFx<MakeWallet> {
        let Some(p) = self.slot_pass.as_mut() else {
            return FlowFx::<MakeWallet>::none();
        };
        self.failed = None;
        faraday_pass_field::update(&mut p.field, msg, cx)
            .lift(|m| FlowMsg::Own(Own::SlotPass(m)), |never| match never {})
    }

    /// Why **Add a passphrase** does nothing: the two fields are empty or differ, or one typed
    /// with a hardware keyboard was not shown once.
    pub(crate) fn refuses_slot_pass_add(&self) -> Option<Refusal> {
        self.refuses_slot_pass().or_else(|| {
            self.slot_pass
                .as_ref()
                .is_some_and(|p| !p.field.ready() || p.field.waits())
                .then_some(Refusal::NotOffered)
        })
    }

    /// **Add a passphrase**: the session works out the key the slot's words and the passphrase
    /// make and adds it beside the loaded one.
    pub(crate) fn slot_pass_add(&mut self) -> FlowFx<MakeWallet> {
        if self.refuses_slot_pass_add().is_some() {
            return FlowFx::<MakeWallet>::none();
        }
        let Some(p) = self.slot_pass.as_mut() else {
            return FlowFx::<MakeWallet>::none();
        };
        let ticket = self.flight.passes.begin();
        let change = WithPassphrase {
            key: p.key.0,
            passphrase: p.field.take(),
            then: PassphraseThen::Add,
        };
        FlowFx::<MakeWallet>::none().change(change, ticket, |ticket, done| {
            FlowMsg::Own(Own::SlotPassed(ticket, done))
        })
    }

    /// The fields stand while the single key's slot holds the key they were opened on. Another key
    /// there, none, a multisig or the wallet made closes them, what was typed wiped, and an answer
    /// still out then fills nothing. Run after every message and notice.
    pub(crate) fn close_stale_slot_pass(&mut self) {
        let Some(p) = self.slot_pass.as_mut() else {
            return;
        };
        let stands = !self.draft.built()
            && !self.draft.kind.multi()
            && self.draft.slots.first() == Some(&Source::Here(p.key));
        if !stands {
            AtLock::at_lock(&mut p.field);
            self.slot_pass = None;
            self.flight.passes.forget();
        }
    }

    /// The session's answer: the key made takes the slot and the fields close; a refusal stays
    /// on the card, with the fields open again. An answer to an ask no longer out fills nothing.
    /// The passphrase exists nowhere else, so a key new to the session is held until its backup is
    /// written (WALLETS §13), whatever became of the ask.
    pub(crate) fn slot_passed(
        &mut self,
        ticket: Ticket,
        done: Result<PassphrasedKey, faraday_keys::Refusal>,
        cx: &Ctx<'_>,
    ) -> FlowFx<MakeWallet> {
        let mut fx = FlowFx::<MakeWallet>::none();
        if let Ok(PassphrasedKey {
            key: Some(id),
            new: true,
            ..
        }) = &done
        {
            fx = fx.change(Hold(*id), false, |_, ()| FlowMsg::Own(Own::Held));
        }
        if !self.flight.passes.take(ticket) || self.slot_pass.is_none() {
            return fx;
        }
        match done {
            Ok(PassphrasedKey {
                fingerprint: fp, ..
            }) => {
                self.slot_pass = None;
                if let Some(slot) = self.draft.slots.first_mut() {
                    *slot = Source::Here(fp);
                }
                // Another key: its wallet takes the first account free for it.
                self.draft.account =
                    crate::from::free_account(self.draft.kind, &[fp], cx.view.session.wallets());
                self.draft.refresh_from();
            }
            Err(why) => self.refuse(Refusal::Keys(why)),
        }
        fx
    }
}
