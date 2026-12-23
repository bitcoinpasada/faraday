//! The cosigner offered, as a move carries it (05 §7.4, 03 A36): the draft's shape and slots,
//! the slot that asked and the key it was offered, and the step. Lines of tab-separated fields;
//! an entry that does not read whole is none, so a part of the person's work never comes back as
//! if it were all of it.

use faraday_kernel::{CarryName, CarryValue, Public};
use faraday_text::Text;

use crate::draft::{Draft, Source};
use crate::kind::{LEAST_KEYS, MOST_ACCOUNT, MOST_KEYS, NewKind};
use crate::steps::Step;

/// What a move carries of Make a new wallet: put only in the build that answered `Moves`.
pub const COSIGNER: CarryName = CarryName::new("create.cosigner", false, true);

/// A multisig's draft when its cosigner's key moved the session: public values only.
#[derive(Public, CarryValue, PartialEq, Eq)]
#[carry(check = sound)]
pub(crate) struct Offered {
    kind: NewKind,
    m: usize,
    n: usize,
    account: u32,
    bip87: bool,
    /// Each slot: none, left for later or a cosigner's key. A key held here is none: the session
    /// that moved held no key.
    slots: Vec<Source>,
    /// The step the flow was on.
    pub(crate) at: Step,
    /// The slot that asked.
    pub(crate) slot: u8,
    /// The key it was offered.
    pub(crate) key: Text,
}

impl Offered {
    /// What the draft and the offered key are, kept for the carry.
    pub(crate) fn of(draft: &Draft, at: Step, slot: u8, key: Text) -> Offered {
        let slots = draft
            .slots
            .iter()
            .map(|s| match s {
                Source::Cosigner(k) => Source::Cosigner(k.clone()),
                Source::Later => Source::Later,
                Source::Empty | Source::Here(_) => Source::Empty,
            })
            .collect();
        Offered {
            kind: draft.kind,
            m: draft.m,
            n: draft.n,
            account: draft.account,
            bip87: draft.bip87,
            slots,
            at,
            slot,
            key,
        }
    }

    /// The rules a multisig's draft keeps while its keys are picked, the only time a cosigner's key
    /// is taken: an entry past one of them is none.
    fn sound(self) -> Option<Offered> {
        let n_fits = (LEAST_KEYS..=MOST_KEYS).contains(&self.n) && self.slots.len() == self.n;
        let m_fits = (1..=self.n).contains(&self.m) && (!self.kind.all_sign() || self.m == self.n);
        let no_key = |s: &Source| match s {
            Source::Here(_) => true,
            Source::Cosigner(key) => key.is_empty(),
            Source::Empty | Source::Later => false,
        };
        let fits = self.kind.multi()
            && n_fits
            && m_fits
            && self.account <= MOST_ACCOUNT
            && (!self.bip87 || self.kind.has_bip87())
            && usize::from(self.slot) < self.n
            && matches!(self.at, Step::Quorum | Step::Keys)
            && !self.key.is_empty()
            && !self.slots.iter().any(no_key);
        fits.then_some(self)
    }

    /// The draft this entry is: the kind chosen, its quorum, account, path and slots.
    pub(crate) fn draft(&self) -> Draft {
        let mut draft = Draft::new();
        draft.kind = self.kind;
        draft.unchosen = false;
        draft.m = self.m;
        draft.n = self.n;
        draft.account = self.account;
        // The vault question was answered before a key was offered; nothing is open after the move.
        draft.vault = faraday_present::vault_first::VaultFirst::without();
        draft.bip87 = self.bip87;
        draft.slots = self
            .slots
            .iter()
            .map(|s| match s {
                Source::Cosigner(k) => Source::Cosigner(k.clone()),
                Source::Later => Source::Later,
                Source::Empty | Source::Here(_) => Source::Empty,
            })
            .collect();
        draft
    }
}

#[cfg(test)]
mod tests {
    use super::{Offered, Source, Step, Text};
    use crate::kind::{MOST_ACCOUNT, NewKind};
    use faraday_kernel::CarryValue;

    /// A 2-of-3 whose first slot is a cosigner's and whose second asked, each part changed by
    /// `change` before it is written.
    fn carried(change: impl FnOnce(&mut Offered)) -> bool {
        let mut offered = Offered {
            kind: NewKind::Multi,
            m: 2,
            n: 3,
            account: 0,
            bip87: false,
            slots: vec![
                Source::Cosigner(Text::of("k")),
                Source::Empty,
                Source::Later,
            ],
            at: Step::Keys,
            slot: 1,
            key: Text::of("offered"),
        };
        change(&mut offered);
        Offered::decode(offered.encode().expose()).is_some()
    }

    /// Invariant: A cosigner offered before a move comes back only as a draft the person could have made: its quorum, slots, account, path, step and keys each within what the steps allow.
    /// Regression: A rule was dropped from the check of the carried draft, and a wallet of a quorum or a slot no step offers was shown as the person's work.
    /// Owner: app
    #[test]
    fn a_carried_draft_no_step_could_make_is_none() {
        assert!(carried(|_| ()));
        assert!(carried(|o| o.at = Step::Quorum));
        assert!(carried(|o| (o.kind, o.m) = (NewKind::MuSig, 3)));
        assert!(carried(|o| o.bip87 = true));
        assert!(!carried(|o| o.kind = NewKind::NativeSegwit), "a single key");
        assert!(!carried(|o| o.m = 0) && !carried(|o| o.m = 4), "m");
        assert!(
            !carried(|o| o.kind = NewKind::MuSig),
            "MuSig2 signs with all"
        );
        assert!(!carried(|o| o.n = 2), "a slot for each key");
        assert!(
            !carried(|o| {
                o.n = 16;
                o.slots = (0..16).map(|_| Source::Empty).collect();
            }),
            "more keys than a wallet takes"
        );
        assert!(!carried(|o| o.account = MOST_ACCOUNT + 1), "the account");
        assert!(
            !carried(|o| (o.kind, o.m, o.bip87) = (NewKind::MuSig, 3, true)),
            "a path the kind has not"
        );
        assert!(!carried(|o| o.slot = 3), "the slot that asked");
        assert!(!carried(|o| o.at = Step::Kind), "a step that takes no key");
        assert!(!carried(|o| o.key = Text::new()), "no key offered");
        assert!(
            !carried(|o| o.slots[0] = Source::Cosigner(Text::new())),
            "a cosigner with no key"
        );
        assert!(
            !carried(|o| {
                o.slots[0] = Source::Here(faraday_bip::keys::Fingerprint([1; 4]));
            }),
            "a key held here, which a move lets go"
        );
    }
}
