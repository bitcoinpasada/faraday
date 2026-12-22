//! Keys that reach a slot from a scan (`main`'s `create_scan_arrived`, `read_into_slot` and
//! `create_slot_took`): a cosigner's key file scanned at Home, for the slot that waits, and a seed
//! or a share scanned on a slot's Scan, whose key the session has loaded for that slot.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{Arrived, PutInbox, ReadFile};
use faraday_kernel::{Ctx, FileId, FlowFx, FlowMsg, View};
use faraday_port::bytes::Bytes;
use faraday_strings::EN;
use faraday_text::Text;

use crate::draft::Source;
use crate::keyfile::CosignerRefusal;
use crate::msg::{Out, Own};
use crate::refusal::{Refusal, Told};
use crate::state::MakeWallet;

impl MakeWallet {
    /// The slot a cosigner's key scanned elsewhere is for: one left for later, else the first with
    /// no key (`main`'s `create_waiting_slot`), a slot a key is being made for only where there is
    /// no other. A slot an open vault's key is being loaded for does not wait, and none does while
    /// another scanned key is on its way.
    pub(crate) fn waiting_slot(&self) -> Option<u8> {
        if self.confirm.is_some() || self.flight.following {
            return None;
        }
        let waits = |wanted: Source, made: bool| {
            (0..self.draft.slots.len())
                .filter_map(|k| u8::try_from(k).ok())
                .find(|&k| {
                    self.draft.takes_cosigner(k)
                        && self.draft.slots.get(usize::from(k)) == Some(&wanted)
                        && self.flight.load.as_ref().is_none_or(|l| l.slot != k)
                        && self.being_made(k) == made
                })
        };
        [false, true]
            .into_iter()
            .find_map(|made| waits(Source::Later, made).or_else(|| waits(Source::Empty, made)))
    }

    /// Whether a slot waits for a cosigner's key: Home's Scan then takes an account key.
    #[must_use]
    pub fn awaits_cosigner(&self) -> bool {
        self.waiting_slot().is_some()
    }

    /// Costs a read of the text's keys, and for a descriptor a parse. Whether `text` gives the slot
    /// that waits its key: a wallet's description that does not is loaded as a wallet instead.
    #[must_use]
    pub fn awaits_key_of(&self, text: &str, cx: &Ctx<'_>) -> bool {
        self.awaits_cosigner() && self.cosigner_for(text, cx).is_ok()
    }

    /// A key file scanned elsewhere: it is filed in the Inbox, then read for the slot that waits.
    pub(crate) fn scanned_elsewhere(bytes: Bytes) -> FlowFx<MakeWallet> {
        let name = Text::of(EN.scan_key_file);
        FlowFx::<MakeWallet>::none().change(
            PutInbox {
                name,
                bytes,
                scanned: true,
            },
            (),
            |(), done| FlowMsg::Own(Own::Filed(done.map(|a: Arrived| (a.file, a.name)))),
        )
    }

    /// The scanned key file is in Files: its slot is the one that waits now, and it is read for it.
    /// A slot a key is being made for takes none, and the note says why.
    pub(crate) fn filed(
        &mut self,
        done: Result<(FileId, Text), faraday_keys::Refusal>,
    ) -> FlowFx<MakeWallet> {
        match done {
            Ok((id, name)) => match self.waiting_slot() {
                // The rolls or words are kept: the key stays in Files.
                Some(slot) if self.being_made(slot) => FlowFx::<MakeWallet>::none()
                    .note(Told::NotInSlot(name, slot, CosignerRefusal::BeingMade))
                    .out(Out::Open),
                Some(slot) => FlowFx::<MakeWallet>::none().change(
                    ReadFile(id),
                    (slot, name),
                    |(slot, name), read| FlowMsg::Own(Own::FiledRead(slot, name, read)),
                ),
                None => FlowFx::<MakeWallet>::none().note(Told::InFiles(name)),
            },
            Err(why) => FlowFx::<MakeWallet>::none().note(Told::NotFiled(why)),
        }
    }

    /// The filed key read for slot `slot`: it fills it as a key scanned there does, and the flow's
    /// page shows; one that gives the slot no key stays in Files, and the note says why.
    pub(crate) fn filed_read(
        &mut self,
        slot: u8,
        name: Text,
        read: Result<Bytes, faraday_keys::Refusal>,
        cx: &Ctx<'_>,
    ) -> FlowFx<MakeWallet> {
        let not = |why: CosignerRefusal| Told::NotInSlot(name.clone(), slot, why);
        let Ok(bytes) = read else {
            let kind = self.draft.kind;
            return FlowFx::<MakeWallet>::none().note(not(CosignerRefusal::NoKey { kind }));
        };
        // Filled, or no longer a cosigner's, while the file was filed and read.
        if !self.draft.takes_cosigner(slot) {
            return FlowFx::<MakeWallet>::none().note(Told::InFiles(name));
        }
        let text = Text::from_utf8_lossy(bytes.expose());
        match self.offered(slot, &text, cx) {
            Ok(fx) => {
                self.flight.scanned = Some((slot, name));
                fx.out(Out::Open)
            }
            Err(why) => FlowFx::<MakeWallet>::none().note(not(why)).out(Out::Open),
        }
    }

    /// The key a seed or a share scanned on slot `slot`'s Scan made is in the session: it fills the
    /// slot pressed and no other. A slot filled since keeps its key and the card says so, and a key
    /// another slot holds is not put in twice; the key stays loaded either way.
    pub(crate) fn slot_key(&mut self, slot: u8, fp: Fingerprint, view: &View<'_>) {
        if self.draft.built() || view.session.keys().position(fp).is_none() {
            return;
        }
        if self.draft.holds_key(slot) {
            if self.draft.slots.get(usize::from(slot)) != Some(&Source::Here(fp)) {
                self.refuse(Refusal::SlotFilled(slot));
            }
        } else if self.draft.slot_of(fp).is_some() {
            self.refuse(Refusal::Cosigner(CosignerRefusal::SameKeyTwice));
        } else if self.draft.takes_cosigner(slot) {
            self.draft.set_slot(slot, Source::Here(fp));
            self.close_card_of(slot);
            self.failed = None;
        }
    }
}
