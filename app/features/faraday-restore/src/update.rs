use faraday_kernel::shared::Changed;
use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Ending, FileId, FlowFx, FlowMsg, Notice, Onward, Public,
    StepFlow, Steps, View, WalletId, session,
};
use faraday_present::confirm::{self, WalletConfirm, given_checksum};
use faraday_present::vault_first::{Taken, VaultAnswer, VaultWhy};
use faraday_text::Text;
use faraday_ways_in::{Opening, Wants};

use crate::config::{Export, Unread};
use crate::follow::{Kept, Read};
use crate::kind::MAX_KEYS;
use crate::msg::{Count, Then};
use crate::state::{Cosigner, Described, MOST_ACCOUNT, Mark, Typing};
use crate::{Added, Kind, NotAdded, NotRead, Out, Own, Restore, Slot};
use faraday_present::account::Account;

/// The flow's steps, in order.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// The Vault question, asked first as Make a new wallet asks it (F351 point 11): a vault
    /// already open, or none.
    Vault,
    /// The step where the kind of wallet is chosen.
    Kind,
    /// A multisig's quorum.
    Quorum,
    /// The step where the wallet's description is given.
    Description,
    /// The seeds, one for each key of the wallet.
    Seeds,
    /// The step where the restored wallet is checked.
    Check,
    /// The step where the wallet is made.
    Done,
}

/// Why a step or a message is refused.
#[derive(Public, PartialEq, Eq)]
pub enum Refusal {
    /// Make the wallet with slots still empty: how many.
    SlotsOpen(u8),
    /// A seed's key at the kind's path, or the wallet over the keys, could not be worked out.
    Derive,
    /// The custom path typed is not a derivation path Restore takes.
    Path,
    /// The session refused the wallet.
    Session,
    /// The session refused the wallet confirmed, or the mark of it checked.
    Keys(faraday_keys::Refusal),
    /// A press the card does not draw now: a replayed message.
    NotOffered,
    /// A press on the Vault question its part refuses now.
    Vault(VaultWhy),
    /// The Vault question is not answered: nothing is made before it is.
    VaultUnanswered,
}

/// The value an answered step shows in Your choices.
#[derive(Public, PartialEq)]
pub enum Answer {
    /// The Vault question's answer: an open vault by its name, or none.
    Vault(VaultAnswer),
    /// The kind chosen.
    Kind(Kind),
    /// The signatures needed, of the keys, and the account where it is not 0.
    Quorum {
        /// The signatures needed.
        m: u8,
        /// The number of keys.
        n: u8,
        /// The account, where the path has one; it is shown where it is not 0.
        account: Option<u32>,
    },
    /// No description: the wallet comes from the seeds alone.
    NoDescription,
    /// The wallet's description was read.
    Described,
    /// Slots filled, of all.
    Filled {
        /// The slots filled.
        here: u8,
        /// The slots in all.
        all: u8,
    },
    /// Slots filled, of all, on a kind with no Quorum: the account where it is not 0.
    FilledAt {
        /// The slots filled.
        here: u8,
        /// The slots in all.
        all: u8,
        /// The account, where the path has one.
        account: Option<u32>,
    },
    /// Check was answered: true where the wallet matches, false where there was nothing to
    /// compare.
    Checked(bool),
}

impl Restore {
    /// A Kind row pressed: the kind, and the quorum a multisig starts at. A kind pressed moves
    /// on; one that is not in the list is ignored.
    fn choose_kind(&mut self, i: u8) {
        let Some(&kind) = Kind::ALL.get(usize::from(i)) else {
            return;
        };
        if self.holds_more_than(kind) {
            return;
        }
        // A kind chosen says the description read is not the wallet's, and its path is not the
        // one the cosigners' keys were taken at.
        self.forget_description();
        self.xpubs.clear();
        let was = self.kind;
        if was != kind {
            self.custom = None;
        }
        self.kind = kind;
        if was.multi() != kind.multi() || was.all_sign() != kind.all_sign() {
            self.n = (if kind.multi() { 3 } else { 1 }).max(self.least());
            self.m = Kind::majority(self.n);
        }
        if kind.all_sign() {
            self.m = self.n;
        }
        self.wallet_changed();
        self.next(crate::Step::Kind);
    }

    /// What the wallet is made of changed (its kind, quorum, account, path or a slot): a wallet
    /// waiting for its confirmation was made of what stood before, and so was why the last make or
    /// key was refused, so all go, and with them a field open for the xpub of the slot that was
    /// open. Called wherever one of them changes, so Make the wallet never
    /// confirms another wallet than the one shown.
    pub(crate) fn wallet_changed(&mut self) {
        self.confirm = None;
        self.failed = None;
        self.problem = None;
        if self.typing == Some(Typing::Xpub) {
            self.close_field();
        }
    }

    /// The fewest keys the wallet takes: as many as the seeds taken, and two for a multisig
    /// (`main`'s `least`).
    pub(crate) fn least(&self) -> u8 {
        let taken = u8::try_from(self.taken.len() + self.xpubs.len())
            .unwrap_or(MAX_KEYS)
            .min(MAX_KEYS);
        taken.max(if self.kind.multi() { 2 } else { 1 })
    }

    /// Whether `kind` is a single key while more than one seed is taken: refused, as the seeds
    /// would be more than its one key.
    pub(crate) fn holds_more_than(&self, kind: Kind) -> bool {
        !kind.multi() && self.taken.len() + self.xpubs.len() > 1
    }

    /// The keys stepped: a multisig has from 2 to 15, never fewer than the seeds taken, and a
    /// majority signs unless the person chose otherwise.
    fn step_keys(&mut self, by: Count) {
        let n = match by {
            Count::Fewer => self.n.saturating_sub(1),
            Count::More => self.n.saturating_add(1),
        }
        .clamp(self.least().max(2), MAX_KEYS);
        if n != self.n {
            if self.m == Kind::majority(self.n) || self.m > n || self.m == 0 {
                self.m = Kind::majority(n);
            }
            self.n = n;
        }
        if self.kind.all_sign() {
            self.m = self.n;
        }
        self.wallet_changed();
    }

    /// The signatures stepped: from 1 to the keys; every key for MuSig2.
    fn step_signatures(&mut self, by: Count) {
        if self.kind.all_sign() {
            return;
        }
        self.m = match by {
            Count::Fewer => self.m.saturating_sub(1),
            Count::More => self.m.saturating_add(1),
        }
        .clamp(1, self.n.max(1));
        self.wallet_changed();
    }

    /// The seeds make the wallet: nothing comes from a description. The seeds taken so far go
    /// with the answer being chosen again.
    fn seeds_alone(&mut self) {
        self.forget_description();
        self.taken.clear();
        self.xpubs.clear();
        self.wallet_changed();
        self.done[crate::Step::Seeds.index()] = false;
        self.next(crate::Step::Description);
    }

    /// Open Add a key for the open slot, on `form` where one was pressed.
    fn open_slot(&self, form: Option<u8>) -> FlowFx<Restore> {
        self.slot_from(form, None)
    }

    /// Open Add a key for the open slot, on `form` or with the file its seed is in.
    pub(crate) fn slot_from(&self, form: Option<u8>, file: Option<FileId>) -> FlowFx<Restore> {
        FlowFx::<Restore>::none().out(Out::Slot(Slot {
            opening: Opening::RestoreSlot,
            form,
            wants: self.wants(),
            file,
        }))
    }

    /// Costs a key derivation for each seed taken, one at each of the description's paths of the
    /// seed's fingerprint, and one more. A key of the session for the open slot: Add a key's
    /// answer, one picked in Your choices or one sent from This session. The slots take it or say
    /// why not (`main`'s `restore_took`), a described slot only where its whole key at the slot's
    /// path is the slot's, never by its fingerprint alone; and a key a cosigner's key in hand
    /// already is (by its fingerprint or by its key at the kind's path) is refused.
    fn took(&mut self, fp: faraday_bip::keys::Fingerprint, cx: &Ctx<'_>) -> FlowFx<Restore> {
        let keys = cx.view.session.keys();
        // The wallet is made of the seeds it took: a key that comes in after is none of them.
        let (None, Some(i)) = (&self.made, keys.position(fp)) else {
            return FlowFx::<Restore>::none();
        };
        let key_at =
            |path: &faraday_bip::bitcoin::bip32::DerivationPath| keys.xpub_at(cx.compute, i, path);
        if let Some(why) = self.wants().refusal(fp, Some(&key_at)) {
            self.problem = Some(why);
            return FlowFx::<Restore>::none();
        }
        if self.described.is_none()
            && !self.xpubs.is_empty()
            && !self.taken.contains(&fp)
            && let Some(slot) = self.seed_in_hand(fp, cx)
        {
            return FlowFx::<Restore>::none().note(NotRead::InHand(slot));
        }
        // A described wallet's seed fills every slot whose key it gives, Not here or empty; one
        // that fills none is refused, though it is the key of a slot filled before.
        if let Some(d) = self.described.as_mut() {
            let mut fills = false;
            for (slot, mark) in d.slots.iter().zip(d.marks.iter_mut()) {
                let its = Wants::Described(vec![slot.clone()]);
                if *mark != Mark::Seed && its.refusal(fp, Some(&key_at)).is_none() {
                    *mark = Mark::Seed;
                    fills = true;
                }
            }
            if !fills {
                self.problem = Some(faraday_ways_in::SlotRefusal::NotAKey);
                return FlowFx::<Restore>::none();
            }
        }
        if !self.taken.contains(&fp) {
            self.taken.push(fp);
            self.wallet_changed();
        }
        self.problem = None;
        self.slot_forms = false;
        FlowFx::<Restore>::none()
    }

    /// Costs a key derivation for each seed taken, and one more. The slot a cosigner's key of
    /// seed `fp` already fills: its fingerprint, or its key at the kind's path whatever its
    /// origin.
    fn seed_in_hand(&self, fp: faraday_bip::keys::Fingerprint, cx: &Ctx<'_>) -> Option<u8> {
        let keys = cx.view.session.keys();
        let path = self.derivation(keys.network())?;
        match keys
            .position(fp)
            .and_then(|i| keys.xpub_at(cx.compute, i, &path))
        {
            Some(xpub) => self.in_hand(Some(fp), &xpub, cx),
            None => self
                .xpubs
                .iter()
                .position(|c| c.fingerprint == fp)
                .and_then(|j| u8::try_from(self.taken.len() + j + 1).ok()),
        }
    }

    /// A way in over the open slot pressed: a form opens Add a key on it (the words on their own
    /// form), Other forms shows or hides the rest. The ways the card does not draw do nothing.
    fn way(&mut self, p: faraday_ways_in::Press) -> FlowFx<Restore> {
        use faraday_ways_in::Press as W;
        match p {
            W::Form(code) => {
                self.problem = None;
                self.slot_forms = false;
                let form = (code != faraday_forms::Form::Words.code()).then_some(code);
                return self.open_slot(form);
            }
            W::OtherForms => self.slot_forms = !self.slot_forms,
            W::Scan | W::SeedQr | W::AddAKey | W::Aezeed | W::Grid(_) | W::Field(_) => {}
        }
        FlowFx::<Restore>::none()
    }

    /// The description and the pieces of one are dropped: the slots are the kind's again.
    fn forget_description(&mut self) {
        if self.described.take().is_some() {
            self.taken.clear();
            self.done[Step::Description.index()] = false;
        }
        self.from_vaults = Default::default();
        self.stood = None;
        self.pieces = faraday_codec::pieces::Pieces::new();
    }

    /// Not here: the first empty slot of the description is filled without its seed.
    fn not_here(&mut self) {
        if let Some(d) = self.described.as_mut()
            && let Some(mark) = d.marks.iter_mut().find(|m| **m == Mark::Empty)
        {
            *mark = Mark::Away;
            self.wallet_changed();
        }
    }

    /// A slot marked Not here, pressed: it is empty again.
    fn reopen(&mut self, k: u8) {
        if let Some(mark) = self
            .described
            .as_mut()
            .and_then(|d| d.marks.get_mut(usize::from(k)))
            .filter(|m| **m == Mark::Away)
        {
            *mark = Mark::Empty;
            self.wallet_changed();
        }
    }

    /// Costs a read of the text as a piece, a base58 decode of each of its keys and, once the
    /// pieces say all of it, a parse of the wallet. The scan's text: a piece of the session's
    /// network is kept until the pieces say the whole wallet; the whole
    /// wallet fills Kind, Quorum and a slot for each of its keys, and Seeds opens. What is no
    /// description is refused with its reason, and what was in hand stays.
    pub(crate) fn scanned(&mut self, text: &str, cx: &Ctx<'_>) -> FlowFx<Restore> {
        self.read_text(text, None, cx)
    }

    /// Costs what [`Restore::scanned`] costs, and for a Coldcard export a read of both its
    /// accounts. A text read for a description, `name` the file it came in: with no piece of a
    /// wallet in hand a Coldcard export is the wallet it holds, and one of a single-sig and a
    /// silent payments account waits for the account sheet (nothing is read until the person
    /// chooses); any other text is read as a scan's.
    pub(crate) fn read_text(
        &mut self,
        text: &str,
        name: Option<faraday_text::Text>,
        cx: &Ctx<'_>,
    ) -> FlowFx<Restore> {
        self.read_given(text, name, given_checksum(text), cx)
    }

    /// Costs what [`Restore::read_text`] costs. `given` is the checksum the setup gave: none for a
    /// text Faraday wrote.
    fn read_given(
        &mut self,
        text: &str,
        name: Option<faraday_text::Text>,
        given: Option<Text>,
        cx: &Ctx<'_>,
    ) -> FlowFx<Restore> {
        let descriptor;
        let text = if self.pieces.format().is_none() {
            match crate::config::export(cx.compute, name.as_ref(), text) {
                Err(why) => return FlowFx::<Restore>::none().note(NotRead::from(why)),
                Ok(Some(Export::Ask(ask))) => {
                    self.account_ask = Some(*ask);
                    return FlowFx::<Restore>::none();
                }
                Ok(Some(Export::Wallet(d))) => {
                    descriptor = d;
                    descriptor.as_str()
                }
                Ok(None) => text,
            }
        } else {
            text
        };
        match self.read_description(text, given, cx) {
            Ok(Read::Taken) => {
                self.ask_vaults(cx);
                FlowFx::<Restore>::none()
            }
            Ok(Read::Elsewhere(net, kept)) => self.follow(net, kept),
            Err(why) => FlowFx::<Restore>::none().note(NotRead::from(why)),
        }
    }

    /// A piece of another network is refused as it arrives, never kept and counted; a whole
    /// description of another network, read alone with no piece in hand, is `Read::Elsewhere`
    /// once it would be read whole on its own network.
    pub(crate) fn read_description(
        &mut self,
        text: &str,
        given: Option<Text>,
        cx: &Ctx<'_>,
    ) -> Result<Read, Unread> {
        let c = cx.compute;
        let network = cx.view.session.keys().network();
        let piece = crate::config::read(c, text)?;
        let elsewhere = piece.keys().iter().find_map(|k| {
            faraday_bip::slip132::decode(k.xpub())
                .ok()
                .map(|d| faraday_intake::wallet::network_of_kind(d.xpub.network, network))
                .filter(|net| *net != network)
        });
        if let Some(net) = elsewhere {
            return self.whole_elsewhere(c, piece, net, given);
        }
        let mut pieces = self.pieces.clone();
        match pieces.add(piece.clone()) {
            // The wallet the page stands on is the vaults': a sheet of another than the pieces it
            // was made whole from is the person's word against it, and begins them anew.
            Err(faraday_codec::pieces::Refusal::OtherWallet) if self.on_the_vaults() => {
                pieces = faraday_codec::pieces::Pieces::new();
                pieces.add(piece)?;
            }
            added => added?,
        }
        let Some(whole) = pieces.whole() else {
            self.pieces = pieces;
            self.let_go();
            // The Vault question comes first, the description kept; its answer goes on.
            if self.vault.answer().is_some() {
                self.at = Step::Description;
            }
            self.done[Step::Kind.index()] = true;
            return Ok(Read::Taken);
        };
        let policy = faraday_intake::wallet::read_wallet(c, &whole)
            .map_err(|why| Unread::NotAWallet(why.text()))?;
        let mut described = Described::of(policy, pieces.name(), network)?;
        described.given = given;
        self.stand_on(described)?;
        self.pieces = faraday_codec::pieces::Pieces::new();
        self.from_vaults = Default::default();
        self.stood = None;
        Ok(Read::Taken)
    }

    /// The page stands on this description, whoever gave it: Kind, Quorum and the account are its,
    /// each of its slots is empty, matched to no seed taken before (`main`'s `restore_added`), and
    /// Seeds opens once the Vault question is answered.
    ///
    /// # Errors
    /// A wallet of a kind Restore does not make.
    pub(crate) fn stand_on(&mut self, described: Described) -> Result<(), Unread> {
        let kind = Kind::of(&described.policy).ok_or(Unread::Kind)?;
        let (m, n) = Kind::quorum_of(&described.policy);
        self.kind = kind;
        self.m = u8::try_from(m).unwrap_or(MAX_KEYS);
        self.n = u8::try_from(n).unwrap_or(MAX_KEYS);
        self.account = Kind::account_of(&described.policy);
        self.described = Some(described);
        // The description says its paths: no custom path stands for them.
        self.custom = None;
        self.close_field();
        self.taken.clear();
        self.xpubs.clear();
        self.wallet_changed();
        self.account_open = false;
        self.more_kinds = false;
        self.go_to_seeds();
        Ok(())
    }

    /// The steps before Seeds are done, the Vault question only once it is answered: a description
    /// read first waits for it, kept, and its answer goes on to Seeds.
    pub(crate) fn go_to_seeds(&mut self) {
        let asked = self.vault.answer().is_some();
        for s in self.steps_list() {
            if s.index() < Step::Seeds.index() && (asked || s != Step::Vault) {
                self.done[s.index()] = true;
            }
        }
        self.done[Step::Seeds.index()] = false;
        if asked {
            self.at = Step::Seeds;
        }
    }

    /// Whether the page stands on a wallet the open vaults made whole, not on the person's own
    /// description.
    pub(crate) fn on_the_vaults(&self) -> bool {
        self.described.as_ref().is_some_and(|d| d.from_vaults)
    }

    /// The person gave another sheet: a wallet the vaults made whole is let go until they are asked
    /// again, with the seeds put in its slots. Those stay keys of the session and count for no
    /// other wallet; they come back only with the same one.
    fn let_go(&mut self) {
        if !self.on_the_vaults() {
            return;
        }
        let taken = core::mem::take(&mut self.taken);
        self.stood = self.described.take().map(|d| (d, taken));
        self.done[Step::Description.index()] = false;
        self.done[Step::Seeds.index()] = false;
        self.wallet_changed();
    }

    /// Costs a parse of the wallet. A piece of `net`, another network than the session's: a whole
    /// description on its own, with no piece in hand, whose every key is of `net` and that
    /// Restore would read whole there, is kept for `Follow`; anything else is refused.
    fn whole_elsewhere(
        &self,
        c: &faraday_crypto::work::Compute,
        piece: faraday_codec::pieces::Piece,
        net: faraday_bip::keys::Network,
        given: Option<Text>,
    ) -> Result<Read, Unread> {
        if !self.pieces.keys().is_empty() {
            return Err(Unread::Network);
        }
        let mut alone = faraday_codec::pieces::Pieces::new();
        alone.add(piece)?;
        let whole = alone.whole().ok_or(Unread::Network)?;
        let policy = faraday_intake::wallet::read_wallet(c, &whole)
            .map_err(|why| Unread::NotAWallet(why.text()))?;
        Kind::of(&policy).ok_or(Unread::Kind)?;
        let descriptor = policy.to_descriptor_checksummed();
        // Every key must be of `net`: `Described::of` refuses one of any other.
        let described = Described::of(policy, alone.name(), net)?;
        Ok(Read::Elsewhere(
            net,
            Kept {
                descriptor,
                name: described.name,
                given,
            },
        ))
    }

    /// Costs a key parse and a key derivation for each seed taken. Its xpub's scan: a cosigner's
    /// account key with its origin, at the kind's path and account, in a SLIP-132 spelling of the
    /// kind's script and no key already in hand, takes the open slot; anything else is refused
    /// with its reason.
    fn its_xpub(&mut self, text: &str, cx: &Ctx<'_>) -> FlowFx<Restore> {
        match self.cosigner(text, cx) {
            Ok(key) => {
                self.xpubs.push(key);
                self.wallet_changed();
                FlowFx::<Restore>::none()
            }
            Err(why) => FlowFx::<Restore>::none().note(why),
        }
    }

    pub(crate) fn cosigner(&self, text: &str, cx: &Ctx<'_>) -> Result<Cosigner, NotRead> {
        let network = cx.view.session.keys().network();
        let t = text.trim();
        let t = t
            .strip_suffix("/<0;1>/*")
            .or_else(|| t.strip_suffix("/0/*"))
            .unwrap_or(t);
        // A bare key says neither whose it is nor at what path: refused, never given a guessed
        // origin.
        let Some(end) = t.find(']') else {
            return Err(NotRead::NoOrigin);
        };
        let (origin, key) = t.split_at(end + 1);
        // Any of SLIP-132's spellings, written as BIP-32's own; the script its version names is
        // kept, to be the kind's.
        let decoded = faraday_bip::slip132::decode(key).map_err(|_| NotRead::NotAKey)?;
        let k = faraday_bip::policy::PolicyKey::parse(&faraday_text::text!(
            "{origin}{}",
            decoded.plain.as_str()
        ))
        .map_err(|_| NotRead::NotAKey)?;
        let (Some(fingerprint), Some(path)) = (k.fingerprint(), k.path()) else {
            return Err(NotRead::NoOrigin);
        };
        if faraday_intake::wallet::network_of_key(&k, network) != network {
            return Err(NotRead::KeyNetwork);
        }
        // The custom path where one is set: every slot's key is at the one path.
        if self.derivation(network).as_ref() != Some(path) {
            return Err(NotRead::OtherPath(
                faraday_text::text!("m/{path}"),
                self.path(network),
            ));
        }
        // A version that names another script than the kind's says the key is not this slot's:
        // which of the two is meant is a guess (`faraday-create`'s `OtherScript`).
        if !faraday_bip::slip132::agrees(decoded.named, self.kind.script()) {
            return Err(NotRead::WrongScript(faraday_text::text!("{fingerprint}")));
        }
        if let Some(slot) = self.in_hand(Some(fingerprint), k.xpub(), cx) {
            return Err(NotRead::InHand(slot));
        }
        Ok(Cosigner {
            fingerprint,
            key: k.key_text(),
            xpub: *k.xpub(),
        })
    }

    /// Costs a key derivation for each seed taken. The slot, counted from 1 as Seeds' rows count
    /// it (the seeds, then the cosigners' keys), that already holds a key of fingerprint `fp` or
    /// the key `xpub` whatever its origin: one seed never fills two of a wallet's slots
    /// (`faraday-create`'s `SameKeyTwice`).
    fn in_hand(
        &self,
        fp: Option<faraday_bip::keys::Fingerprint>,
        xpub: &faraday_bip::bitcoin::bip32::Xpub,
        cx: &Ctx<'_>,
    ) -> Option<u8> {
        let same = |x: &faraday_bip::bitcoin::bip32::Xpub| {
            x.public_key == xpub.public_key && x.chain_code == xpub.chain_code
        };
        let keys = cx.view.session.keys();
        let path = self.derivation(keys.network());
        let seed = self.taken.iter().position(|t| {
            fp == Some(*t)
                || path.as_ref().is_some_and(|path| {
                    keys.position(*t)
                        .and_then(|i| keys.xpub_at(cx.compute, i, path))
                        .is_some_and(|x| same(&x))
                })
        });
        let at = seed.or_else(|| {
            self.xpubs
                .iter()
                .position(|c| fp == Some(c.fingerprint) || same(&c.xpub))
                .map(|j| self.taken.len() + j)
        })?;
        Some(u8::try_from(at + 1).unwrap_or(u8::MAX))
    }

    /// The Account row: Change opens its stepper, a step moves the account by one, from 0.
    fn step_account(&mut self, by: Option<Count>) {
        match by {
            None => self.account_open = true,
            Some(Count::Fewer) => self.account = self.account.saturating_sub(1),
            Some(Count::More) => {
                self.account = self.account.saturating_add(1).min(MOST_ACCOUNT);
            }
        }
        // The cosigners' keys were taken at the account's path.
        if by.is_some() {
            self.xpubs.clear();
            self.wallet_changed();
        }
    }

    /// Whether every slot holds its seed; the slots still empty otherwise.
    pub(crate) fn slots_open(&self) -> Option<Refusal> {
        let (here, all) = self.filled();
        (here < all).then(|| Refusal::SlotsOpen(u8::try_from(all - here).unwrap_or(u8::MAX)))
    }

    /// Costs a key derivation for each seed. The key texts of the seeds at the kind's standard
    /// path and the account chosen, in the order the slots were filled.
    fn key_texts(&self, cx: &Ctx<'_>) -> Result<Vec<Text>, Refusal> {
        let keys = cx.view.session.keys();
        let spec = self.spec(keys.network())?;
        let mut texts = self
            .taken
            .iter()
            .map(|fp| {
                let place = keys.position(*fp).ok_or(Refusal::SlotsOpen(1))?;
                keys.key_text(cx.compute, place, &spec)
                    .ok_or(Refusal::SlotsOpen(1))?
                    .map_err(|_| Refusal::Derive)
            })
            .collect::<Result<Vec<Text>, Refusal>>()?;
        // The cosigners' keys, as their scans gave them, after the seeds'.
        texts.extend(self.xpubs.iter().map(|c| c.key.clone()));
        Ok(texts)
    }

    /// Make the wallet: the descriptor Make a new wallet writes over the seeds' keys, added to the
    /// session, which holds back a wallet of several keys for its sheet (F254). The step runs until
    /// the session answers.
    fn make(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<Restore>, Refusal> {
        if self.vault.answer().is_none() {
            return Err(Refusal::VaultUnanswered);
        }
        if let Some(why) = self.slots_open() {
            return Err(why);
        }
        if self.custom.as_ref().is_some_and(|c| c.path.is_none()) {
            return Err(Refusal::Path);
        }
        // A described wallet is its description's own policy, never one rebuilt from the seeds.
        let (policy, name) = match &self.described {
            Some(d) => (d.policy.clone(), d.name.clone()),
            None => {
                let keys = self.key_texts(cx)?;
                let descriptor = self.kind.descriptor(self.m, &keys);
                let policy = faraday_bip::policy::WalletPolicy::parse_any(cx.compute, &descriptor)
                    .map_err(|_| Refusal::Derive)?;
                (policy, None)
            }
        };
        self.asking = true;
        self.failed = None;
        self.problem = None;
        // The session names the wallet and checks it against its keys and network.
        let add = session::AddWallet {
            policy,
            name,
            source: session::WalletSource::TypedSeeds,
        };
        Ok(FlowFx::<Restore>::none().change(add, false, |_, done| {
            FlowMsg::Own(Own::WalletAdded(done.map_err(Box::new)))
        }))
    }

    /// The account sheet's choice. The single-sig account is read as the description its wallet
    /// writes, as any file's description is; the silent payments wallet, which Restore does not
    /// make (it holds no seed to restore from), is added as any wallet file's wallet is, and its
    /// page opens.
    fn account_chosen(&mut self, account: Account, cx: &Ctx<'_>) -> FlowFx<Restore> {
        let Some(ask) = self.account_ask.take() else {
            return FlowFx::<Restore>::none();
        };
        let name = ask.name().clone();
        let policy = ask.chosen(account);
        match account {
            Account::SingleSig => {
                let text = policy.to_descriptor_checksummed();
                self.read_given(&text, None, None, cx)
            }
            Account::Silent => {
                self.asking = true;
                let add = session::AddWallet {
                    policy,
                    name: None,
                    source: session::WalletSource::Named(name),
                };
                FlowFx::<Restore>::none().change(add, false, |_, done| {
                    FlowMsg::Own(Own::SilentAdded(done.map_err(Box::new)))
                })
            }
        }
    }

    /// The session answered the silent payments wallet added: its page opens, or the refusal is
    /// shown.
    fn silent_added(
        &mut self,
        done: Result<WalletId, Box<session::AddRefusal>>,
    ) -> FlowFx<Restore> {
        self.asking = false;
        match done.map_err(|boxed| *boxed) {
            Ok(id) => {
                *self = Restore::new();
                FlowFx::<Restore>::none().out(Out::Wallet(id))
            }
            // The flow stands on Kind, which shows no foot line: the refusal is told as a note.
            Err(why) => FlowFx::<Restore>::none().note(NotAdded(Box::new(match why {
                session::AddRefusal::Refused(why) => why,
                session::AddRefusal::Unconfirmed(_) => faraday_keys::Refusal::Unconfirmed,
            }))),
        }
    }

    /// The sheet's hold: the session checks the wallet again and adds it.
    fn confirm_wallet(&mut self) -> FlowFx<Restore> {
        let Some(standing) = self.confirm.take() else {
            return FlowFx::<Restore>::none();
        };
        let (confirm, vouched) = standing.held();
        self.vouched = vouched;
        self.asking = true;
        FlowFx::<Restore>::none().change(session::ConfirmWallet(confirm), false, |_, done| {
            FlowMsg::Own(Own::Confirmed(done))
        })
    }

    /// The session answered the wallet added: Check opens on it, or its confirmation sheet
    /// comes up, its rows worked out once here, or the refusal is shown.
    fn wallet_added(&mut self, done: Result<WalletId, Box<session::AddRefusal>>, cx: &Ctx<'_>) {
        self.asking = false;
        match done.map_err(|boxed| *boxed) {
            Ok(id) => self.made_now(id, cx),
            // No reason is shown beside the sheet.
            Err(session::AddRefusal::Unconfirmed(held)) => {
                self.failed = None;
                let given = self.described.as_ref().and_then(|d| d.given.clone());
                self.confirm = Some(confirm::Standing::of(
                    WalletConfirm::of(cx, held).with_given(given),
                ));
            }
            Err(_) => self.failed = Some(Refusal::Session),
        }
    }

    /// The session answered the wallet confirmed: Check opens on it, a note says how many of its
    /// keys nothing vouches for, and the keys ticked go to the wallet's key checks.
    fn confirmed(
        &mut self,
        done: Result<WalletId, faraday_keys::Refusal>,
        cx: &Ctx<'_>,
    ) -> FlowFx<Restore> {
        self.asking = false;
        let confirm::Vouched { unchecked, ticked } = core::mem::take(&mut self.vouched);
        let id = match done {
            Ok(id) => id,
            Err(why) => {
                self.failed = Some(Refusal::Keys(why));
                return FlowFx::<Restore>::none();
            }
        };
        self.made_now(id, cx);
        let name = cx
            .view
            .session
            .wallet(id)
            .map(|w| w.name.clone())
            .unwrap_or_default();
        let fx = FlowFx::<Restore>::none().note(Added(name, unchecked));
        match ticked {
            Some((from, ticks)) => fx.out(Out::Ticked {
                wallet: id,
                from,
                ticks,
            }),
            None => fx,
        }
    }

    /// The confirmation sheet stands only while the Vault question is answered, as a make does.
    fn settle(&mut self, view: &View<'_>) {
        self.vault.settle(view);
        if self.vault.answer().is_none() {
            self.confirm = None;
        }
    }

    /// Costs the first addresses' derivations. The wallet is in the session: Seeds is done and
    /// Check opens with what it shows, worked out once.
    fn made_now(&mut self, id: WalletId, cx: &Ctx<'_>) {
        let network = cx.view.session.keys().network();
        let addresses = cx
            .view
            .session
            .wallet(id)
            .map(|w| first_addresses(cx.compute, &w.policy, w.network))
            .unwrap_or_default();
        self.made = Some(crate::state::Made {
            wallet: id,
            path: self.path(network),
            addresses,
            checked: None,
        });
        self.failed = None;
        self.confirm = None;
        self.account_open = false;
        self.slot_forms = false;
        self.close_field();
        self.next(Step::Seeds);
    }

    /// Check answered: It matches marks the wallet checked this power-on, then Done opens; I have
    /// nothing to compare opens Done and marks nothing.
    fn check(&mut self, matches: bool) -> Result<FlowFx<Restore>, Refusal> {
        let Some(made) = self.made.as_mut() else {
            return Err(Refusal::NotOffered);
        };
        if !matches || made.checked == Some(true) {
            made.checked = Some(made.checked == Some(true) || matches);
            self.next(Step::Check);
            return Ok(FlowFx::<Restore>::none());
        }
        let wallet = made.wallet;
        self.asking = true;
        self.failed = None;
        Ok(
            FlowFx::<Restore>::none().change(session::MarkChecked(wallet), false, |_, done| {
                FlowMsg::Own(Own::Marked(done))
            }),
        )
    }

    /// The session answered the mark: Done opens, or the refusal is shown.
    fn marked(&mut self, done: Result<(), faraday_keys::Refusal>) {
        self.asking = false;
        match (done, self.made.as_mut()) {
            (Ok(()), Some(made)) => {
                made.checked = Some(true);
                self.next(Step::Check);
            }
            (Err(why), _) => self.failed = Some(Refusal::Keys(why)),
            (Ok(()), None) => {}
        }
    }

    /// A way on from Done: the restore is over and what was chosen opens on the wallet.
    fn then(&mut self, t: Then) -> FlowFx<Restore> {
        let Some(wallet) = self.made.as_ref().map(|m| m.wallet) else {
            return FlowFx::<Restore>::none();
        };
        *self = Restore::new();
        FlowFx::<Restore>::none().out(match t {
            Then::BackUp => Out::BackUp(wallet),
            Then::Another => Out::Another(wallet),
            Then::Wallets => Out::Wallet(wallet),
        })
    }

    /// The descriptor row: the wallet's descriptor as a code.
    fn descriptor(&self, cx: &Ctx<'_>) -> FlowFx<Restore> {
        let Some(w) = self
            .made
            .as_ref()
            .and_then(|m| cx.view.session.wallet(m.wallet))
        else {
            return FlowFx::<Restore>::none();
        };
        let text = w.policy.to_descriptor_checksummed();
        FlowFx::<Restore>::none().out(Out::Code(faraday_kernel::CodeOf::Descriptor(w.id), text))
    }

    /// Whether the open card draws this press: a replayed message for a card not open is
    /// refused.
    fn not_drawn(&self, m: &Own) -> bool {
        match m {
            Own::Vault(_) => self.at != Step::Vault,
            // A key held is picked for the open slot of a wallet not yet made.
            Own::Loaded(_) => {
                self.at != Step::Seeds || self.made.is_some() || self.slots_open().is_none()
            }
            Own::Kind(_) | Own::MoreKinds => self.at != Step::Kind,
            // A described wallet's quorum is its description's.
            Own::Signatures(_) | Own::Keys(_) => {
                self.at != Step::Quorum || self.described.is_some()
            }
            Own::Seeds => self.at != Step::Description,
            Own::Ways(_) => self.at != Step::Seeds || self.slots_open().is_none(),
            // A custom path says the account: no stepper stands for it.
            Own::Account(_) => {
                !self.kind.has_account()
                    || self.at != self.account_step()
                    || self.made.is_some()
                    || self.described.is_some()
                    || self.custom.is_some()
            }
            // The Custom path row stands on Keys for a wallet made from the seeds alone.
            Own::CustomPath => {
                self.at != Step::Seeds || self.made.is_some() || self.described.is_some()
            }
            Own::ClearPath => {
                self.at != Step::Seeds || self.made.is_some() || self.custom.is_none()
            }
            Own::TypeXpub => self.at != Step::Seeds || self.made.is_some() || !self.takes_xpub(),
            Own::UseTyped | Own::Field(_) => {
                self.at != Step::Seeds || self.made.is_some() || self.typing.is_none()
            }
            Own::Stick | Own::Lock | Own::Scan => {
                !matches!(self.at, Step::Kind | Step::Description) || self.made.is_some()
            }
            // A scan's text: a description on Kind or Description, a cosigner's key on Seeds.
            Own::Scanned(_) => {
                self.made.is_some()
                    || !(matches!(self.at, Step::Kind | Step::Description)
                        || (self.at == Step::Seeds && self.takes_xpub()))
            }
            Own::ItsXpub => self.at != Step::Seeds || self.made.is_some() || !self.takes_xpub(),
            Own::NotHere => {
                self.at != Step::Seeds
                    || self.made.is_some()
                    || !self
                        .described
                        .as_ref()
                        .is_some_and(|d| d.marks.contains(&Mark::Empty))
            }
            Own::Reopen(k) => {
                self.at != Step::Seeds
                    || self.made.is_some()
                    || self
                        .described
                        .as_ref()
                        .and_then(|d| d.marks.get(usize::from(*k)))
                        != Some(&Mark::Away)
            }
            Own::NothingToCompare | Own::Descriptor => self.at != Step::Check,
            Own::Then(_) => self.at != Step::Done,
            // Files' Load the wallet and Home's Scan of a description begin the flow again
            // wherever it stands.
            Own::File(_) | Own::Described(_) | Own::SeedFile(_) | Own::Sheets(_) => false,
            // The sheet's own presses stand while it is up.
            Own::Which(_) | Own::WhichNot => self.account_ask.is_none(),
            Own::Confirm | Own::Decline | Own::Tick(_) => self.confirm.is_none(),
            Own::SilentAdded(_)
            | Own::Took(_)
            | Own::WalletAdded(_)
            | Own::Confirmed(_)
            | Own::Marked(_)
            | Own::FileRead { .. }
            | Own::SheetRead { .. }
            | Own::Followed(..) => false,
        }
    }

    /// Whether the open slot takes Its xpub: a multisig with no description and a slot empty.
    pub(crate) fn takes_xpub(&self) -> bool {
        self.kind.multi() && self.described.is_none() && self.slots_open().is_some()
    }

    /// The card that carries the Account row: Quorum for a multisig, Seeds for a single key.
    pub(crate) fn account_step(&self) -> Step {
        if self.kind.multi() {
            Step::Quorum
        } else {
            Step::Seeds
        }
    }
}

/// How many first receive addresses Check shows.
const FIRST_ADDRESSES: u32 = 3;

/// Costs a derivation for each address. A wallet's first receive addresses on `network`.
fn first_addresses(
    c: &faraday_crypto::work::Compute,
    policy: &faraday_bip::policy::WalletPolicy,
    network: faraday_bip::keys::Network,
) -> Vec<Text> {
    (0..FIRST_ADDRESSES)
        .filter_map(|i| policy.address_at(c, network, false, i).ok())
        .map(|a| faraday_text::text!("{a}"))
        .collect()
}

impl StepFlow for Restore {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;
    const JOBS: &'static [faraday_kernel::JobKind] = &[];

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: self.steps_list(),
            known: true,
        }
    }

    fn at(&self) -> Step {
        self.at
    }

    /// Each step's section of the Guide.
    fn guide_part(&self, s: Step) -> Option<&'static str> {
        Some(match s {
            Step::Vault => "restore.vault",
            Step::Kind => "restore.kind",
            Step::Quorum => "restore.quorum",
            Step::Description => "restore.description",
            Step::Seeds => "restore.seeds",
            Step::Check => "restore.check",
            Step::Done => "restore.done",
        })
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        let reached = self.done[s.index()] || self.at == s;
        let (here, all) = self.filled();
        let (here, all) = (
            u8::try_from(here).unwrap_or(u8::MAX),
            u8::try_from(all).unwrap_or(u8::MAX),
        );
        match s {
            Step::Vault => self.vault.answer().cloned().map(Answer::Vault),
            Step::Kind => self.done[s.index()].then_some(Answer::Kind(self.kind)),
            Step::Quorum => reached.then_some(Answer::Quorum {
                m: self.m,
                n: self.n,
                account: self.account_shown(),
            }),
            Step::Description => self.done[s.index()].then_some(if self.described.is_some() {
                Answer::Described
            } else {
                Answer::NoDescription
            }),
            // A single key's Account row is on Seeds: its row of Your choices says the account.
            Step::Seeds
                if !self.kind.multi() && self.kind.has_account() && self.described.is_none() =>
            {
                reached.then_some(Answer::FilledAt {
                    here,
                    all,
                    account: self.account_shown(),
                })
            }
            Step::Seeds => reached.then_some(Answer::Filled { here, all }),
            Step::Check => self.done[s.index()]
                .then(|| self.made.as_ref().and_then(|m| m.checked))
                .flatten()
                .map(Answer::Checked),
            Step::Done => None,
        }
    }

    /// Once the wallet is made the steps that made it are closed: Back goes no further than Check.
    fn back_stop(&self) -> Option<Step> {
        self.made.is_some().then_some(Step::Seeds)
    }

    fn running(&self) -> bool {
        self.asking || self.following
    }

    /// The Vault question's answer alone is no work begun: it is given again in a press.
    fn begun(&self) -> bool {
        self.done
            .iter()
            .enumerate()
            .any(|(i, d)| *d && i != Step::Vault.index())
            || !self.taken.is_empty()
            || !self.xpubs.is_empty()
            || !self.pieces.keys().is_empty()
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
    }

    /// Files' Load the wallet and Home's Scan of a description begin the flow afresh: its pane
    /// starts at the top.
    fn begins(m: &Own) -> bool {
        matches!(
            m,
            Own::File(_) | Own::Described(_) | Own::SeedFile(_) | Own::Sheets(_)
        )
    }

    /// After a move, the description it carried (03 §7.4, A36); else a new flow.
    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (Restore, FlowFx<Restore>) {
        Restore::start_carried(carried, cx)
    }

    /// Only after `Moves`: the description, for the build in the mode moved to.
    fn carry(&mut self, into: &mut Carried) {
        self.carry_moved(into);
    }

    fn onward(&self, _view: &View<'_>) -> Onward<Refusal> {
        // The quorum holds several values; Kind is one choice and moves on by itself. Make the
        // wallet stands on Seeds once a slot is open to fill, refused while one is empty; Check's
        // It matches once the wallet is made. Done goes on by its own ways.
        match self.at {
            // The sheet's hold adds the wallet: Continue is not offered under it (F254).
            _ if self.confirm.is_some() => Onward::Hidden,
            Step::Quorum => Onward::Ready,
            Step::Seeds if self.made.is_some() => Onward::Hidden,
            // A wallet is made only once the Vault question is answered: its row says so.
            Step::Seeds if self.vault.answer().is_none() => {
                Onward::Refused(Refusal::VaultUnanswered)
            }
            // A custom path that is not one says why in Restore's refusal line in place of Make
            // the wallet, which is not offered.
            Step::Seeds => match self.slots_open() {
                _ if self.custom.as_ref().is_some_and(|c| c.path.is_none()) => Onward::Hidden,
                None => Onward::Ready,
                Some(why) => Onward::Refused(why),
            },
            Step::Check if self.made.is_some() => Onward::Ready,
            Step::Vault | Step::Kind | Step::Description | Step::Check | Step::Done => {
                Onward::Hidden
            }
        }
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<Restore>, Refusal> {
        if self.asking || self.confirm.is_some() {
            return Err(Refusal::NotOffered);
        }
        match self.at {
            Step::Vault => {
                if self.vault.answer().is_none() {
                    return Err(Refusal::VaultUnanswered);
                }
                self.after_vault();
            }
            Step::Kind | Step::Quorum => {
                self.account_open = false;
                self.next(self.at);
            }
            Step::Seeds if self.made.is_none() => {
                // A path typed and not yet taken is the path on the screen: the wallet is made at it.
                if self.typing == Some(Typing::Path) {
                    let _ = self.take_typed(cx);
                }
                return self.make(cx);
            }
            Step::Check => return self.check(true),
            Step::Seeds | Step::Description | Step::Done => {}
        }
        Ok(FlowFx::<Restore>::none())
    }

    fn back(&mut self) -> Back {
        // Back over the confirmation sheet is its Cancel.
        if self.confirm.take().is_some() {
            return Back::Stepped;
        }
        // Back over Keys' open field closes it, wiping what was typed, and stays.
        if self.typing.is_some() {
            self.close_field();
            return Back::Stepped;
        }
        // Back from the Vault question's warning returns to the question (F351 point 10).
        if self.at == Step::Vault && self.vault.unwarn() {
            return Back::Stepped;
        }
        let list = self.steps_list();
        match list.iter().position(|s| *s == self.at) {
            Some(i) if i > 0 => {
                self.at = list[i - 1];
                self.problem = None;
                self.failed = None;
                self.account_open = false;
                Back::Stepped
            }
            _ => Back::Leave,
        }
    }

    /// A row of Your choices, or the step Back left, opens where it is done, open or the first not
    /// done, and not one that made the wallet once it is made.
    fn open(&mut self, s: Step) -> bool {
        let list = self.steps_list();
        let Some(place) = list.iter().position(|l| *l == s) else {
            return false;
        };
        let next = list.iter().take(place).all(|l| self.done[l.index()]);
        if self.asking || !(self.done[s.index()] || self.at == s || next) {
            return false;
        }
        if self.made.is_some() && s.index() <= Step::Seeds.index() {
            return false;
        }
        if self.at != s {
            self.at = s;
            self.problem = None;
            self.failed = None;
            self.account_open = false;
            self.confirm = None;
            self.close_field();
        }
        true
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<Restore> {
        let fx = self.own_msg(m, cx);
        self.settle(&cx.view);
        fx
    }

    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<Restore> {
        // A key removed from the session is no seed Restore holds: its slot is open again.
        if let Notice::Shared(Changed::Session(session::Changed::KeyGone(_))) = n {
            let keys = cx.view.session.keys();
            let held = self.taken.len();
            self.taken.retain(|fp| keys.position_of(fp.0).is_some());
            if self.taken.len() < held {
                self.wallet_changed();
            }
            if let Some(d) = self.described.as_mut() {
                for (slot, mark) in d.slots.iter().zip(d.marks.iter_mut()) {
                    if *mark == Mark::Seed && !self.taken.contains(&slot.fingerprint) {
                        *mark = Mark::Empty;
                    }
                }
            }
        }
        match n {
            // The sheet's rows say which keys are the person's: a key come or gone makes them
            // stale, and a page left takes its sheet along. Make the wallet asks anew.
            Notice::Left
            | Notice::Shared(Changed::Session(
                session::Changed::KeyCame(_) | session::Changed::KeyGone(_),
            )) => self.confirm = None,
            // The wallet made left the session: the restore of it is over.
            Notice::Shared(Changed::Session(session::Changed::WalletGone(id)))
                if self.made.as_ref().is_some_and(|m| m.wallet == *id) =>
            {
                self.end();
            }
            // The move's lock stopped: the session stays on its network, and a plain lock later
            // carries no description across.
            Notice::LockStopped => self.moved = None,
            _ => {}
        }
        // A vault chosen that closed takes its answer with it.
        self.settle(&cx.view);
        // The files still being read come first: the vaults are asked once they are in.
        if matches!(n, Notice::Shared(Changed::Vaults(_)))
            && self.sheets.is_empty()
            && !self.reading.live()
        {
            self.ask_vaults(cx);
        }
        FlowFx::<Restore>::none()
    }

    /// The person ended the flow: nothing of it is left, as `main`'s was taken away whole, so
    /// Restore opened again begins at its first question. The keys and the wallet are the session's.
    fn discard(&mut self) {
        self.end();
    }

    fn refuses(&self, m: &Own, view: &View<'_>) -> Option<Refusal> {
        let answer = matches!(
            m,
            Own::WalletAdded(_)
                | Own::Confirmed(_)
                | Own::Marked(_)
                | Own::FileRead { .. }
                | Own::SheetRead { .. }
                | Own::Followed(..)
                | Own::SilentAdded(_)
        );
        // The account sheet is modal: only its own presses and the answers stand.
        let sheet = self.account_ask.is_some()
            && !matches!(
                m,
                Own::Which(_)
                    | Own::WhichNot
                    | Own::File(_)
                    | Own::Described(_)
                    | Own::SeedFile(_)
                    | Own::Sheets(_)
            );
        // So is the wallet confirmation sheet, so nothing under it changes the wallet it shows
        // (F254); what begins the flow from another page takes it down.
        let sheet = sheet
            || self.confirm.is_some()
                && !matches!(
                    m,
                    Own::Confirm
                        | Own::Decline
                        | Own::Tick(_)
                        | Own::File(_)
                        | Own::Described(_)
                        | Own::SeedFile(_)
                        | Own::Sheets(_)
                );
        if (self.asking || self.following) && !answer || sheet && !answer || self.not_drawn(m) {
            return Some(Refusal::NotOffered);
        }
        // The Vault part says which of its answers stand now.
        match m {
            Own::Vault(v) => self.vault.refuses(v, view).map(Refusal::Vault),
            _ => None,
        }
    }

    fn cancelled(&mut self) -> Ending {
        Ending::Cancelled
    }
}

impl Restore {
    /// One of the flow's own messages, a press not drawn now doing nothing.
    fn own_msg(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<Restore> {
        if self.not_drawn(&m) {
            return FlowFx::<Restore>::none();
        }
        match m {
            // An answer moves on to Kind by itself; the warning keeps the step.
            Own::Vault(v) => {
                if self.vault.refuses(&v, &cx.view).is_none() {
                    match self.vault.take(v, &cx.view) {
                        Taken::Answered => self.after_vault(),
                        Taken::Stays => {}
                        Taken::Vaults => return FlowFx::<Restore>::none().out(Out::Vaults),
                    }
                }
            }
            Own::Kind(i) => self.choose_kind(i),
            Own::MoreKinds => self.more_kinds = true,
            Own::Signatures(by) => self.step_signatures(by),
            Own::Keys(by) => self.step_keys(by),
            Own::Seeds => self.seeds_alone(),
            Own::Ways(p) => return self.way(p),
            Own::Took(fp) | Own::Loaded(fp) => return self.took(fp, cx),
            Own::Account(by) => self.step_account(by),
            Own::NothingToCompare => {
                if let Ok(fx) = self.check(false) {
                    return fx;
                }
            }
            Own::Descriptor => return self.descriptor(cx),
            Own::Then(t) => return self.then(t),
            Own::WalletAdded(done) => self.wallet_added(done, cx),
            Own::Confirm => return self.confirm_wallet(),
            Own::Decline => self.confirm = None,
            Own::Tick(n) => {
                if let Some(standing) = self.confirm.as_mut() {
                    standing.tick(usize::from(n));
                }
            }
            Own::Confirmed(done) => return self.confirmed(done, cx),
            Own::Marked(done) => self.marked(done),
            Own::Stick => return FlowFx::<Restore>::none().out(Out::Stick),
            Own::Lock => return FlowFx::<Restore>::none().out(Out::Lock),
            Own::Scan => {
                return FlowFx::<Restore>::none().out(Out::Scan(faraday_kernel::ScanFor::Wallet));
            }
            Own::Scanned(text) if self.at == Step::Seeds => {
                return self.its_xpub(text.as_str(), cx);
            }
            Own::Scanned(text) => return self.scanned(text.as_str(), cx),
            Own::File(id) => return self.file(id, cx),
            Own::SeedFile(id) => return self.seed_file(id),
            Own::Sheets(ids) => return self.sheets(ids, cx),
            Own::SheetRead { ticket, got } => return self.sheet_read(ticket, got, cx),
            Own::Described(text) => return self.described(text.as_str(), cx),
            Own::FileRead { ticket, got } => return self.file_read(ticket, got, cx),
            Own::Followed(kept, done) => return self.followed(kept, done, cx),
            Own::ItsXpub => {
                let (here, _) = self.filled();
                let slot = u8::try_from(here + 1).unwrap_or(u8::MAX);
                return FlowFx::<Restore>::none()
                    .out(Out::Scan(faraday_kernel::ScanFor::Xpub(slot)));
            }
            Own::NotHere => self.not_here(),
            Own::Reopen(k) => self.reopen(k),
            Own::CustomPath => self.open_field(Typing::Path, cx.view.session.keys().network()),
            Own::ClearPath => {
                self.close_field();
                self.set_custom(None);
            }
            Own::TypeXpub => self.open_field(Typing::Xpub, cx.view.session.keys().network()),
            Own::UseTyped => return self.take_typed(cx),
            Own::Field(m) => return self.field_msg(m, cx),
            Own::Which(account) => return self.account_chosen(account, cx),
            Own::WhichNot => self.account_ask = None,
            Own::SilentAdded(done) => return self.silent_added(done),
        }
        FlowFx::<Restore>::none()
    }
}
