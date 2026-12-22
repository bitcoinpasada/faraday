use faraday_kernel::reveal::Reveal;
use faraday_kernel::{AtLock, Flow, Holds, Loss, Losses, WalletId};
use faraday_keys::Refusal as KeyRefusal;

use crate::draft::{Draft, Paths};
use crate::kept::Offered;
use crate::keyfile::{CosignerRefusal, XPUB_MOST};
use crate::refusal::{MadeOf, Reason, Refusal};
use crate::steps::Step;

/// The Lock sheet's line for a creation whose keys are kept nowhere (`main`'s `lock_held`).
pub(crate) const KEYS_KEPT_NOWHERE: Loss = Loss::new("create.keys", |s| s.flow_loss_key_nowhere);

/// A key being made on the Keys card, for one slot: the words, the passphrase pair and what the
/// session answered. Every secret of it is the making's, wiped at a lock.
pub(crate) struct OnCard {
    pub(crate) slot: u8,
    pub(crate) making: faraday_key_making::State,
    /// The session's answer to the key added is awaited.
    pub(crate) adding: bool,
    /// The session refused the key.
    pub(crate) failed: Option<KeyRefusal>,
    /// The passphrase pair was pressed: typing goes to it and the keyboard comes up for it, not
    /// before (Show words stands above it, uncovered).
    pub(crate) pass_focus: bool,
    /// A word count was pressed: the pad and the rest of the making are drawn only after it
    /// (F282, neither count chosen when the card opens).
    pub(crate) length: bool,
    /// Add a passphrase was pressed: the passphrase pair is drawn and takes keys.
    pub(crate) passphrase: bool,
    /// Other ways was pressed: the making's ways are drawn above the pad.
    pub(crate) other_ways: bool,
    /// Opened in place by the slot's rule (F282, Where), not by a press: it stands in place of
    /// New key, with no Change.
    pub(crate) in_place: bool,
}

impl OnCard {
    pub(crate) fn new(slot: u8) -> OnCard {
        // A key made for a wallet's slot asks a passphrase, and starts on the dice that name
        // the words (F282); the other ways are behind Other ways.
        OnCard {
            slot,
            making: faraday_key_making::State::new(true, faraday_pass_field::Where::MakeSlot),
            adding: false,
            failed: None,
            pass_focus: false,
            length: false,
            passphrase: false,
            other_ways: false,
            in_place: false,
        }
    }

    /// A card put on slot `slot` by the slot's rule, not by a press.
    pub(crate) fn placed(slot: u8) -> OnCard {
        OnCard {
            in_place: true,
            ..OnCard::new(slot)
        }
    }

    /// The passphrase pair is open and takes keys: Add a passphrase was pressed over the words
    /// made, and the key is not yet being added.
    pub(crate) fn pair_open(&self) -> bool {
        self.passphrase && !self.adding && self.making.made() && !self.making.locked()
    }
}

/// What the card's reveal opens: the words made.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shows {
    /// The words made.
    Words,
}

/// What waits for the session's answer.
#[derive(Default)]
pub(crate) struct Flight {
    /// The wallet is being added.
    pub(crate) adding: bool,
    /// Slots a wallet made from another still wants from an open vault, each with its key.
    pub(crate) wanted: Vec<(u8, faraday_bip::keys::Fingerprint)>,
    /// A cosigner's key waits for the network `Follow` answers.
    pub(crate) following: bool,
    /// The keys ticked on the sheet whose hold is adding its wallet, and the wallet it listed.
    pub(crate) ticked: Option<(Box<faraday_bip::policy::WalletPolicy>, Vec<bool>)>,
    /// How many keys of the wallet the hold is adding nothing vouches for.
    pub(crate) unchecked: usize,
    /// The wallet is being marked checked.
    pub(crate) marking: bool,
    /// The wallet is being taken back.
    pub(crate) removing: bool,
    /// The wallets the session held before the make: the one added is not among them.
    pub(crate) known: Vec<WalletId>,
    /// What Check shows of the wallet being added, worked out when it is made.
    pub(crate) paths: Option<Paths>,
    /// The first addresses of the wallet being added, worked out when it is made.
    pub(crate) addresses: Vec<faraday_text::Text>,
    /// The first key of the wallet being added recorded as a BIP-85 child seed.
    pub(crate) child: Option<faraday_bip::keys::Fingerprint>,
    /// The open vault's key being loaded for a slot, as it was asked.
    pub(crate) load: Option<crate::vault_keys::VaultLoad>,
    /// The loads' tickets: kept over a lock and a Cancel, so an answer to a load asked before
    /// them never matches one asked after.
    pub(crate) loads: faraday_kernel::Waiting,
    /// The tickets of the slot's passphrase asks: kept as the loads' are.
    pub(crate) passes: faraday_kernel::Waiting,
    /// The key file scanned elsewhere that waits for `Follow`: its slot and its name, for the note.
    pub(crate) scanned: Option<(u8, faraday_text::Text)>,
    /// The key last made on the Keys card: a single key that is it is checked as it is made.
    pub(crate) card_key: Option<faraday_bip::keys::Fingerprint>,
}

/// The wallet confirmation sheet standing over Keys: the wallet held back, and the slots it was
/// made from. A slot changed since clears it.
pub(crate) struct Standing {
    pub(crate) sheet: faraday_present::confirm::WalletConfirm,
    pub(crate) slots: Vec<crate::draft::Source>,
    /// The keys the person ticked on the sheet, one flag per key.
    pub(crate) ticks: Vec<bool>,
}

/// The flow's own state: the wallet being made and the cards around it.
pub struct MakeWallet {
    pub(crate) draft: Draft,
    pub(crate) at: Step,
    /// A key being made on the Keys card.
    pub(crate) card: Option<OnCard>,
    /// The words' reveal on the card, for the words made behind the eye
    /// (`faraday_key_making::State::words_behind_eye`): on screen only once the device check
    /// answered its own ask.
    pub(crate) reveal: Reveal<Shows>,
    /// The xpub typed into the open slot's field.
    pub(crate) xpub: faraday_text_field::State,
    /// Why the last key typed or offered was refused.
    pub(crate) xpub_note: Option<Reason<CosignerRefusal>>,
    pub(crate) flight: Flight,
    /// The last refusal given: shown on the card the person is on, while what it was given for
    /// stands.
    pub(crate) failed: Option<Reason<Refusal>>,
    /// The wallet the session held back for its sheet (F254), while the slots hold what it
    /// lists.
    pub(crate) confirm: Option<Standing>,
    /// The session answered `Moves` to a cosigner's key: what the next build takes in again
    /// (05 §7.4, A36). Put at the lock that follows, never at a plain lock.
    pub(crate) moved: Option<Offered>,
    /// Add a passphrase to the single key in its slot, opened from Back up's passphrase line: its
    /// two fields, and whether the session's answer is awaited. Wiped at a lock.
    pub(crate) slot_pass: Option<crate::slot_pass::SlotPass>,
    /// Another slot pressed open over a making that holds rolls or words: what Discard opens,
    /// while the question asks.
    pub(crate) asked: Option<crate::cards::Opening>,
}

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<MakeWallet>;

impl MakeWallet {
    /// A flow on its first step, the Vault question (F351 point 10), with nothing answered.
    pub(crate) fn new() -> MakeWallet {
        MakeWallet {
            draft: Draft::new(),
            at: Step::Vault,
            card: None,
            reveal: Reveal::new(0),
            xpub: faraday_text_field::State::new(
                faraday_text_field::Rules::public().capped(XPUB_MOST),
            ),
            xpub_note: None,
            flight: Flight::default(),
            failed: None,
            confirm: None,
            moved: None,
            slot_pass: None,
            asked: None,
        }
    }

    /// A flow past the Vault question, answered "Vault: none", on Kind with no row ticked: where
    /// a test begins when the vault is not what it is about.
    #[cfg(test)]
    pub(crate) fn past_vault() -> MakeWallet {
        let mut flow = MakeWallet::new();
        flow.draft.vault = faraday_present::vault_first::VaultFirst::without();
        flow.at = Step::Kind;
        flow
    }

    /// Something was refused: why is kept with what the wallet is made of once this message is done.
    pub(crate) fn refuse(&mut self, why: Refusal) {
        self.failed = Some(Reason::new(why));
    }

    /// What the wallet is made of now, and the slot whose key is asked for.
    pub(crate) fn made_of(&self) -> MadeOf {
        let d = &self.draft;
        MadeOf {
            kind: d.kind,
            quorum: (d.m, d.n),
            account: d.account,
            bip87: d.at_bip87(),
            slots: d.slots.clone(),
            asked: self.pick_slot(),
        }
    }

    /// The creation is under way and its keys are kept nowhere: a kind was chosen, a key was
    /// put in a slot or the wallet was made, and Back up has not finished (`main`'s `lock_held`
    /// holds until the checklist is done). Finishing Back up, or Cancel, ends the creation.
    fn keys_kept_nowhere(&self) -> bool {
        self.draft.built() || !self.draft.unchosen || self.draft.filled() > 0
    }
}

impl AtLock for MakeWallet {
    fn holds(&self) -> Holds {
        let card = self.card.as_ref().is_some_and(|c| c.making.entered_any());
        let slot = self.slot_pass.as_ref().is_some_and(|p| p.field.holds_any());
        let typed = card || slot || AtLock::holds(&self.xpub).typed;
        Holds {
            kept: false,
            typed,
            session: false,
            asks_first: Losses::when(self.keys_kept_nowhere(), KEYS_KEPT_NOWHERE),
            holds_idle_off: self.keys_kept_nowhere(),
        }
    }

    /// The words and the passphrase's eye come off the screen; what was entered stays.
    fn hide(&mut self) {
        if let Some(card) = self.card.as_mut() {
            AtLock::hide(&mut card.making);
        }
        if let Some(p) = self.slot_pass.as_mut() {
            AtLock::hide(&mut p.field);
        }
        self.reveal.hide();
    }

    /// Every passphrase box empties, and the words' ask is dropped: an answer that
    /// comes with the stick in, or after it, shows nothing. A cosigner's xpub is public and stays.
    fn stick_arrived(&mut self) {
        if let Some(card) = self.card.as_mut() {
            AtLock::stick_arrived(&mut card.making);
        }
        if let Some(p) = self.slot_pass.as_mut() {
            AtLock::stick_arrived(&mut p.field);
        }
        AtLock::stick_arrived(&mut self.xpub);
        AtLock::stick_arrived(&mut self.reveal);
    }

    /// Every entry, the words, the passphrase and the typed xpub are wiped; the whole state goes
    /// with them. The words' ask is dropped and its count goes on, so a late answer is never taken
    /// for a later ask's.
    fn at_lock(&mut self) {
        if let Some(card) = self.card.as_mut() {
            AtLock::at_lock(&mut card.making);
        }
        AtLock::at_lock(&mut self.xpub);
        if let Some(p) = self.slot_pass.as_mut() {
            AtLock::at_lock(&mut p.field);
        }
        self.reveal.forget();
        let reveal = core::mem::replace(&mut self.reveal, Reveal::new(0));
        let mut loads = core::mem::take(&mut self.flight.loads);
        AtLock::at_lock(&mut loads);
        let mut passes = core::mem::take(&mut self.flight.passes);
        AtLock::at_lock(&mut passes);
        *self = MakeWallet::new();
        self.reveal = reveal;
        self.flight.loads = loads;
        self.flight.passes = passes;
    }
}
