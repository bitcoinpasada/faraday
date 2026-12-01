//! What a slot offers: the ways in to its key, and whether a key held is offered to it
//! (`main`'s `create_pick.rs`). No wording and no row: `present` draws what these say.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::Public;

use crate::draft::Source;
use crate::state::MakeWallet;

/// One way in to a slot's key.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum SlotWay {
    /// Scan its xpub.
    ScanXpub,
    /// New words, made on the card: a multisig's empty slot.
    NewWords,
    /// New key, made on the card: a slot already filled, or a single key's.
    NewKey,
    /// Type or paste an xpub.
    TypeXpub,
    /// Someone else adds it later.
    SomeoneLater,
}

/// What a slot says of a key the session holds.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Offer {
    /// The key is offered and not the slot's.
    Free,
    /// The key stands in this slot: it is chosen.
    Chosen,
    /// The key stands in another slot and stays, refused: that slot, from 0.
    Taken(u8),
}

impl MakeWallet {
    /// The ways in of slot `slot`, as the card offers them for its state: Scan its xpub and New
    /// words for an empty multisig slot not being made; New key for the others (a single key's
    /// only); Scan again for a slot left for later or being made; Type or paste an xpub for a
    /// multisig's empty or later slot; Someone else later for a multisig's empty slot.
    #[must_use]
    pub fn ways(&self, slot: usize) -> Vec<SlotWay> {
        let Some(src) = self.draft.slots.get(slot) else {
            return Vec::new();
        };
        let making = self
            .card
            .as_ref()
            .is_some_and(|c| usize::from(c.slot) == slot);
        let multi = self.draft.kind.multi();
        let mut rows = Vec::new();
        if multi && *src == Source::Empty && !making {
            rows.push(SlotWay::ScanXpub);
            rows.push(SlotWay::NewWords);
        } else if !making {
            rows.push(SlotWay::NewKey);
        }
        if multi && (*src == Source::Later || (*src == Source::Empty && making)) {
            rows.push(SlotWay::ScanXpub);
        }
        if multi && matches!(src, Source::Empty | Source::Later) {
            rows.push(SlotWay::TypeXpub);
        }
        if multi && *src == Source::Empty {
            rows.push(SlotWay::SomeoneLater);
        }
        rows
    }

    /// What slot `slot` says of the held key `fp`: chosen when it stands there; a key that
    /// stands in another slot stays, refused, with that slot named.
    #[must_use]
    pub fn offer(&self, slot: usize, fp: Fingerprint) -> Offer {
        if self.draft.slots.get(slot) == Some(&Source::Here(fp)) {
            return Offer::Chosen;
        }
        match self.draft.slot_of(fp) {
            Some(other) if other != slot => Offer::Taken(u8::try_from(other).unwrap_or(u8::MAX)),
            _ => Offer::Free,
        }
    }

    /// The slot of a multisig whose key is being picked: the one opened again, else the first
    /// empty one.
    #[must_use]
    pub fn pick_open(&self) -> Option<usize> {
        self.draft.pick_open()
    }
}
