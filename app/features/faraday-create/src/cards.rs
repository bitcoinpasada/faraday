//! The Keys card: a key made here, a cosigner's xpub typed, scanned or read from a file, and the
//! network each moves the session to (`main`'s `keygen::on_card`, `create_pass_lock`,
//! `create_xpub_take`, `create_scan_arrived`, `create_slot_cosigner`).

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_forms::Form;
use faraday_kernel::reveal::Answer;
use faraday_kernel::session::{FileKind, FileView, Follow, Followed, Hold, ReadFile, WaitingItem};
use faraday_kernel::{Ctx, FileId, FlowFx, FlowMsg, KeyId, Losses, ScanFor, StepFlow, View};
use faraday_key_making::{Msg as MakingMsg, Press as MakingPress};
use faraday_port::bytes::Bytes;
use faraday_text::Text;
use faraday_text_field::Last;

use crate::draft::Source;
use crate::kept::Offered;
use crate::keyfile::{CosignerRefusal, key_for_slot, key_of_wallet, network_of_text, typed_key};
use crate::msg::{Out, Own, Press};
use crate::refusal::{Reason, Refusal, Told};
use crate::state::{KEYS_KEPT_NOWHERE, MakeWallet, OnCard, Shows};
use crate::steps::Step;

/// Whether the Inbox file `f` is one a cosigner's key can come from: an account key or a wallet
/// description, and no secret.
pub(crate) fn key_file(f: &FileView) -> bool {
    !f.secret && matches!(f.kind, FileKind::Key | FileKind::Wallet)
}

impl MakeWallet {
    /// Whether a message of the making is one the card takes: the quiz is not on this card (the
    /// key made here is held until Back up asks it).
    pub(crate) fn card_takes(msg: &MakingMsg) -> bool {
        match msg {
            MakingMsg::Press(p) => match p {
                MakingPress::Words(_)
                | MakingPress::Way(_)
                | MakingPress::Member(_)
                | MakingPress::Roll(_)
                | MakingPress::Flip(_)
                | MakingPress::DieFlip(_)
                | MakingPress::Rank(_)
                | MakingPress::Suit(_)
                | MakingPress::Hex(_)
                | MakingPress::Undo
                | MakingPress::Clear
                | MakingPress::Finish
                | MakingPress::Again
                | MakingPress::Draw
                | MakingPress::Typing(_)
                | MakingPress::List(_)
                | MakingPress::WordsPage(_)
                | MakingPress::Guide
                | MakingPress::Show => true,
                MakingPress::Pick(_)
                | MakingPress::Answer
                | MakingPress::Retry
                | MakingPress::Skip
                | MakingPress::SkipNot
                // A slot's key is made as words.
                | MakingPress::Needed(_)
                | MakingPress::Dealt(_)
                | MakingPress::Share(_)
                // The computer's die is New key's.
                | MakingPress::Roller(_)
                | MakingPress::Count(_) => false,
            },
            MakingMsg::Pass(_) | MakingMsg::Drawn(_) => true,
            MakingMsg::QuizSeed(_) | MakingMsg::Split(_) | MakingMsg::Rolled(_) => false,
        }
    }

    /// The slot that holds the making in place, with no press (F282, Where): a single key backed
    /// up as words, or a multisig's Key 1 while it is the first empty slot, none was opened with
    /// Change and no slot holds a key made here. Not while a vault key loads for it: that key is
    /// the person's choice for the slot.
    pub(crate) fn in_place_slot(&self, view: &View<'_>) -> Option<u8> {
        let d = &self.draft;
        if d.built() || d.unchosen {
            return None;
        }
        let rule = if d.kind.multi() {
            d.pick_open() == Some(0)
        } else {
            d.backup == Some(Form::Words)
        };
        let empty = d.slots.first() == Some(&Source::Empty);
        let loading = self.flight.load.as_ref().is_some_and(|l| l.slot == 0);
        (rule && empty && !loading && !self.holds_made_here(view)).then_some(0)
    }

    /// Whether a slot holds a key made here: one the session holds until its backup is written
    /// (`WaitingItem::Held`), as Back up reads it. A key loaded from words, a vault or a file is
    /// not one.
    fn holds_made_here(&self, view: &View<'_>) -> bool {
        self.draft.slots.iter().any(|s| match s {
            Source::Here(fp) => view.session.waiting().iter().any(|w| {
                matches!(w, WaitingItem::Held(id)
                    if view.session.key(*id).is_some_and(|k| k.held && k.fingerprint == *fp))
            }),
            _ => false,
        })
    }

    /// The making put in place on the slot that holds it, while no card is open. A card already
    /// open is never closed or replaced here.
    pub(crate) fn place_card(&mut self, view: &View<'_>) {
        if self.card.is_none()
            && let Some(slot) = self.in_place_slot(view)
        {
            self.card = Some(OnCard::placed(slot));
        }
    }

    /// A key is being made on the card for slot `slot`: it holds rolls, words or a passphrase, or
    /// the session's answer to the key is awaited.
    pub(crate) fn being_made(&self, slot: u8) -> bool {
        self.card
            .as_ref()
            .is_some_and(|c| c.slot == slot && (c.adding || c.making.entered_any()))
    }

    /// Whether opening another slot as `opening` asks first, and if so asks: the making on the
    /// card stands on another slot and holds rolls, words or a passphrase not locked in
    /// (`main`'s `keygen_reopen_asks`). Discard then drops it and opens the slot.
    pub(crate) fn asks_over_making(&mut self, opening: Opening) -> bool {
        let asks = self.card.as_ref().is_some_and(|c| {
            !c.adding && c.slot != opening.slot() && !c.making.locked() && c.making.entered_any()
        });
        if asks {
            self.asked = Some(opening);
        }
        asks
    }

    /// A key made here for slot `slot`, opened on the Keys card. One already open is put away.
    pub(crate) fn open_card(&mut self, slot: u8) {
        if let Some(old) = self.card.as_mut() {
            faraday_kernel::AtLock::at_lock(&mut old.making);
        }
        self.card = Some(OnCard::new(slot));
    }

    /// The card put away, its words and passphrase wiped and the words' ask dropped. Not while
    /// the session's answer to its key is awaited.
    pub(crate) fn close_card(&mut self) {
        if self.card.as_ref().is_some_and(|c| c.adding) {
            return;
        }
        if let Some(old) = self.card.as_mut() {
            faraday_kernel::AtLock::at_lock(&mut old.making);
        }
        self.reveal.forget();
        self.card = None;
    }

    /// A message of the making, on the card that takes it.
    pub(crate) fn making_msg(&mut self, msg: MakingMsg, cx: &Ctx<'_>) -> FlowFx<MakeWallet> {
        let Some(card) = self.card.as_ref() else {
            return FlowFx::<MakeWallet>::none();
        };
        if card.adding || !MakeWallet::card_takes(&msg) {
            return FlowFx::<MakeWallet>::none();
        }
        // The card's gate holds here too: a count before anything else, the ways behind Other
        // ways, the pair behind Add a passphrase.
        if self.refuses_making(&msg).is_some() {
            return FlowFx::<MakeWallet>::none();
        }
        // The strip's info button: the Guide opens at the dice's own section.
        if let MakingMsg::Press(MakingPress::Guide) = &msg {
            let key = self.guide_part(self.at).unwrap_or("create.keys");
            return FlowFx::<MakeWallet>::none().out(Out::Guide(key));
        }
        // The words a key made by the generator holds show only once the device check has
        // answered this press's own ask; Show while they show hides them. The making's own Show
        // is never pressed here: the reveal part alone says whether the words show.
        if let MakingMsg::Press(MakingPress::Show) = &msg {
            if !(card.making.made() && card.making.words_behind_eye()) {
                return FlowFx::<MakeWallet>::none();
            }
            return match self.reveal.press(Shows::Words) {
                Some(gate) => FlowFx::<MakeWallet>::none().out(Out::Reveal(gate)),
                None => FlowFx::<MakeWallet>::none(),
            };
        }
        let Some(card) = self.card.as_mut() else {
            return FlowFx::<MakeWallet>::none();
        };
        // A count the card offers is chosen: the pad follows it. The same count again keeps the
        // entries; another drops them (the part's own rule, F282).
        if let MakingMsg::Press(MakingPress::Words(_)) = &msg {
            card.length = true;
        }
        let typing = matches!(msg, MakingMsg::Pass(_));
        let fx = faraday_key_making::update(&mut card.making, msg, cx)
            .lift(|m| FlowMsg::Own(Own::Making(m)), |never| match never {});
        // Why the session refused the key stands beside the words and the passphrase it refused.
        if let Some(card) = self.card.as_mut() {
            card.failed = None;
        }
        // Any entry, a count, a way, Undo, Clear or the words made takes what showed off the
        // screen; the passphrase typed under the words leaves them.
        if !typing {
            self.reveal.hide();
        }
        fx
    }

    /// Make again: the words made and the passphrase pair go; the count and the way stay, and
    /// the pad is back. No question: the words were never used.
    pub(crate) fn make_again(&mut self) {
        let Some(card) = self.card.as_mut() else {
            return;
        };
        card.making.clear_entries();
        faraday_kernel::AtLock::at_lock(card.making.pass_mut());
        card.passphrase = false;
        card.pass_focus = false;
        card.failed = None;
        self.reveal.hide();
    }

    /// The device check answered the reveal's ask: the words show while the card holds them
    /// made behind the eye, on Keys; an answer anywhere else opens nothing.
    pub(crate) fn revealed(&mut self, a: Answer) -> FlowFx<MakeWallet> {
        if self.reveal.answer(a).is_some() {
            let holds = self.at == Step::Keys
                && self
                    .card
                    .as_ref()
                    .is_some_and(|c| c.making.made() && c.making.words_behind_eye());
            if !holds {
                self.reveal.hide();
            }
        }
        FlowFx::<MakeWallet>::none()
    }

    /// The word at `place` of the card's key, lent to the drawing where the words made show: at
    /// once for a key made from entries on the screen, else only while the eye is open; never
    /// with a stick in.
    pub(crate) fn word(&self, place: usize, view: &View<'_>) -> Option<&'static str> {
        let card = self.card.as_ref()?;
        let free = view.facts.no_stick()?;
        if !card.making.words_behind_eye() || self.reveal.is_open(Shows::Words) {
            card.making.word(place, free)
        } else {
            None
        }
    }

    /// A key typed on the Keys card: into the open xpub field; else, on the key being made, into
    /// its passphrase pair once the words are made, or before that the entry it names (the pad's
    /// own keys, as New key takes them, and Enter for Make the words).
    pub(crate) fn typed(
        &mut self,
        key: faraday_port::event::Key,
        cx: &Ctx<'_>,
    ) -> FlowFx<MakeWallet> {
        if self.at != Step::Keys {
            return FlowFx::<MakeWallet>::none();
        }
        // The typed xpub's box takes its keys by its own route; one it did not take is not typed.
        if self.draft.xpub_slot.is_some() {
            return FlowFx::<MakeWallet>::none();
        }
        let press = self
            .card
            .as_ref()
            .filter(|c| !c.making.made() && self.pick_slot() == Some(usize::from(c.slot)))
            .and_then(|c| match key {
                // Enter is the card's filled button, Make the words.
                faraday_port::event::Key::Enter => Some(MakingPress::Finish),
                _ => faraday_key_making::press_of_key(&c.making, key),
            });
        match press {
            Some(p)
                if StepFlow::refuses(self, &Own::from(Press::Making(p.clone())), &cx.view)
                    .is_none() =>
            {
                self.making_msg(MakingMsg::Press(p), cx)
            }
            _ => FlowFx::<MakeWallet>::none(),
        }
    }

    /// Lock in: adds the key the words make, with the passphrase typed where the key asks one.
    /// The slot is filled when the session answers.
    pub(crate) fn card_lock(&mut self, cx: &Ctx<'_>) -> FlowFx<MakeWallet> {
        let Some(card) = self.card.as_mut() else {
            return FlowFx::<MakeWallet>::none();
        };
        if card.adding || faraday_key_making::lock_refusal(&card.making, &cx.view).is_some() {
            return FlowFx::<MakeWallet>::none();
        }
        let Some(add) = faraday_key_making::add_key(&card.making) else {
            return FlowFx::<MakeWallet>::none();
        };
        card.adding = true;
        card.failed = None;
        FlowFx::<MakeWallet>::none().change(add, card.slot, |slot, done| {
            FlowMsg::Own(Own::Added(slot, done))
        })
    }

    /// Whether the wallet is a single key backed up as codex32 shares: its key is made on the
    /// worksheet's cards, not on this card.
    pub(crate) fn codex32_single(&self) -> bool {
        !self.draft.kind.multi() && self.draft.backup == Some(Form::Codex32)
    }

    /// Make codex32 shares loaded the key of the set made for the single key's slot: the slot
    /// holds it, the set is kept for Check and Back up, and the wallet is made at once, as a key
    /// made on the card is. The worksheet holds the key of a set made there until its backup is
    /// done, and not that of a set typed in.
    pub(crate) fn codex32_made(
        &mut self,
        made: crate::draft::SharesMade,
        cx: &Ctx<'_>,
    ) -> FlowFx<MakeWallet> {
        let Some(fp) = cx.view.session.key(made.key).map(|k| k.fingerprint) else {
            return FlowFx::<MakeWallet>::none();
        };
        if !self.codex32_single() || self.draft.built() || self.at != Step::Keys {
            return FlowFx::<MakeWallet>::none();
        }
        self.close_card();
        self.close_xpub();
        self.draft.shares = Some(crate::draft::SharesSet {
            fingerprint: fp,
            identifier: made.identifier,
            k: made.k,
            n: made.n,
            length: made.length,
        });
        self.draft.set_slot(0, Source::Here(fp));
        self.flight.card_key = Some(fp);
        FlowFx::<MakeWallet>::none().then(FlowMsg::Forward)
    }

    /// Add a key's codex32 form loaded the key of the shares made by hand for the single key's
    /// slot: the slot holds it and the wallet is made at once, as from the worksheet's cards. The
    /// set was written by hand, so it is not held here for a backup.
    pub(crate) fn codex32_typed(&mut self, fp: Fingerprint, cx: &Ctx<'_>) -> FlowFx<MakeWallet> {
        if cx.view.session.keys().position(fp).is_none()
            || !self.codex32_single()
            || self.draft.built()
            || self.at != Step::Keys
        {
            return FlowFx::<MakeWallet>::none();
        }
        self.close_card();
        self.close_xpub();
        self.draft.shares = None;
        self.draft.set_slot(0, Source::Here(fp));
        FlowFx::<MakeWallet>::none().then(FlowMsg::Forward)
    }

    /// The session answered the key added: the slot holds it, the key is held until its backup is
    /// done (made here), and a single key goes on to make the wallet.
    pub(crate) fn card_added(
        &mut self,
        slot: u8,
        done: Result<KeyId, faraday_keys::Refusal>,
        cx: &Ctx<'_>,
    ) -> FlowFx<MakeWallet> {
        let id = match done {
            Ok(id) => id,
            Err(why) => {
                if let Some(card) = self.card.as_mut() {
                    card.adding = false;
                    card.failed = Some(why);
                }
                return FlowFx::<MakeWallet>::none();
            }
        };
        if let Some(card) = self.card.as_mut() {
            card.adding = false;
        }
        self.close_card();
        let fp = cx.view.session.key(id).map(|k| k.fingerprint);
        let mut fx =
            FlowFx::<MakeWallet>::none().change(Hold(id), false, |_, ()| FlowMsg::Own(Own::Held));
        if let Some(fp) = fp
            && !self.draft.built()
            && usize::from(slot) < self.draft.slots.len()
        {
            self.draft.set_slot(slot, Source::Here(fp));
            self.flight.card_key = Some(fp);
            // A single key is the wallet's only key: the wallet is made at once.
            if !self.draft.kind.multi() {
                fx = fx.then(FlowMsg::Forward);
            }
        }
        fx
    }

    /// Closes the field for a typed xpub, forgetting what was typed.
    pub(crate) fn close_xpub(&mut self) {
        self.draft.xpub_slot = None;
        faraday_kernel::AtLock::at_lock(&mut self.xpub);
        self.xpub_note = None;
    }

    /// A key or a press on the typed xpub's field. Enter takes the key, Escape closes the field.
    pub(crate) fn xpub_msg(
        &mut self,
        msg: faraday_text_field::Msg,
        cx: &Ctx<'_>,
    ) -> FlowFx<MakeWallet> {
        if self.draft.xpub_slot.is_none() {
            return FlowFx::<MakeWallet>::none();
        }
        let mut fx = faraday_text_field::update(&mut self.xpub, msg, cx)
            .lift(|m| FlowMsg::Own(Own::Xpub(m)), |never| match never {});
        match self.xpub.last() {
            Last::Enter => fx = fx.and(self.take_typed(cx)),
            Last::Escape => self.close_xpub(),
            Last::Typed => self.xpub_note = None,
            Last::Nothing | Last::Moved | Last::Refused(_) | Last::Ignored => {}
        }
        fx
    }

    /// The xpub typed in the open slot's field, taken as a scanned one is: why not goes under the
    /// field.
    pub(crate) fn take_typed(&mut self, cx: &Ctx<'_>) -> FlowFx<MakeWallet> {
        let Some(slot) = self.draft.xpub_slot else {
            return FlowFx::<MakeWallet>::none();
        };
        let key = typed_key(self.xpub.secret().as_str());
        let taken = match key {
            Some(key) => self.cosigner_for(&key, cx),
            None => Err(CosignerRefusal::NoKey {
                kind: self.draft.kind,
            }),
        };
        match taken {
            Ok((key, net)) => {
                self.close_xpub();
                self.follow(slot, key, net)
            }
            Err(why) => {
                self.xpub_note = Some(Reason::new(why));
                FlowFx::<MakeWallet>::none()
            }
        }
    }

    /// The key a scan read for slot `slot`, the one whose Scan was pressed: an account key fills
    /// it, as does a descriptor of one key that can be the slot's. A slot filled since (a vault's
    /// key whose load ended first) keeps its key, and the card says so.
    /// Why not, for a text that gives the slot no key.
    pub(crate) fn offered(
        &mut self,
        slot: u8,
        text: &str,
        cx: &Ctx<'_>,
    ) -> Result<FlowFx<MakeWallet>, CosignerRefusal> {
        if self.draft.holds_key(slot) {
            self.refuse(Refusal::SlotFilled(slot));
            return Ok(FlowFx::<MakeWallet>::none());
        }
        let (key, net) = self.cosigner_for(text, cx)?;
        Ok(self.follow(slot, key, net))
    }

    /// An Inbox file pressed for slot `slot`: its bytes are read, and the file stays in Files.
    pub(crate) fn read_file(slot: u8, id: FileId) -> FlowFx<MakeWallet> {
        FlowFx::<MakeWallet>::none().change(ReadFile(id), (slot, id), |(slot, id), done| {
            FlowMsg::Own(Own::FileRead(slot, id, done))
        })
    }

    /// The Inbox file `id` read for slot `slot`: the key it gives the slot fills it, as a scanned
    /// one does; one that gives none stays in Files, and the card names it and says why (`main`'s
    /// `create_scan_arrived`).
    pub(crate) fn file_read(
        &mut self,
        slot: u8,
        id: FileId,
        read: Result<Bytes, faraday_keys::Refusal>,
        cx: &Ctx<'_>,
    ) -> FlowFx<MakeWallet> {
        let bytes = match read {
            Ok(bytes) => bytes,
            Err(why) => {
                self.refuse(Refusal::Keys(why));
                return FlowFx::<MakeWallet>::none();
            }
        };
        let text = Text::from_utf8_lossy(bytes.expose());
        self.offered(slot, &text, cx).unwrap_or_else(|why| {
            let name = cx
                .view
                .session
                .inbox()
                .iter()
                .find(|f| f.id == id)
                .map(|f| f.name.clone())
                .unwrap_or_default();
            self.refuse(Refusal::FileNotInSlot(name, slot, why));
            FlowFx::<MakeWallet>::none()
        })
    }

    /// Costs a read of the text's keys, and for a descriptor a parse. The key the text gives a
    /// slot of this kind, with its network, or why it gives none.
    pub(crate) fn cosigner_for(
        &self,
        text: &str,
        cx: &Ctx<'_>,
    ) -> Result<(Text, faraday_bip::keys::Network), CosignerRefusal> {
        let (kind, bip87) = (self.draft.kind, self.draft.at_bip87());
        let current = cx.view.session.keys().network();
        match key_for_slot(kind, bip87, text) {
            Ok(key) => {
                let net = network_of_text(&key, current).unwrap_or(current);
                Ok((key, net))
            }
            Err(first) => match WalletPolicy::parse_any(cx.compute, text.trim()) {
                Ok(policy) => key_of_wallet(kind, bip87, &policy, current),
                Err(_) => Err(first),
            },
        }
    }

    /// A cosigner's key sets the network the wallet is made on: the session follows it first, and
    /// refuses one of another network.
    fn follow(
        &mut self,
        slot: u8,
        key: Text,
        net: faraday_bip::keys::Network,
    ) -> FlowFx<MakeWallet> {
        self.flight.following = true;
        // The draft crosses a move whole where no key is being made on a card (a blank making,
        // as Key 1's stands in place, holds nothing) and no wallet was made: its keys kept
        // nowhere are then this flow's to carry, not a loss.
        let making = self
            .card
            .as_ref()
            .is_some_and(|c| c.adding || c.making.entered_any());
        let carries = Losses::when(!making && !self.draft.built(), KEYS_KEPT_NOWHERE);
        let follow = Follow(net, carries);
        FlowFx::<MakeWallet>::none().change(follow, (slot, key), |(slot, key), done| {
            FlowMsg::Own(Own::Followed(slot, key, done))
        })
    }

    /// The session answered `Follow`: the key fills its slot, unless the slot was filled while the
    /// answer was awaited.
    pub(crate) fn followed(
        &mut self,
        slot: u8,
        key: Text,
        answer: Result<Followed, faraday_keys::Refusal>,
    ) -> FlowFx<MakeWallet> {
        self.flight.following = false;
        let scanned = self.flight.scanned.take_if(|(k, _)| *k == slot);
        let mut fx = FlowFx::<MakeWallet>::none();
        match answer {
            Ok(Followed::Same) => {
                if self.draft.holds_key(slot) && !self.draft.built() {
                    self.refuse(Refusal::SlotFilled(slot));
                } else if self.draft.takes_cosigner(slot) {
                    self.draft.set_slot(slot, Source::Cosigner(key));
                    self.close_card_of(slot);
                    self.failed = None;
                    if let Some((_, name)) = scanned {
                        fx = fx.note(Told::IsKey(name, slot));
                    }
                }
            }
            // The scope restarts in the network's mode: the draft and the key are kept for the
            // carry, in this update (A36), and nothing more is asked here.
            Ok(Followed::Moves(_)) => {
                self.moved = Some(Offered::of(&self.draft, self.at, slot, key));
            }
            Err(why) => self.refuse(Refusal::Keys(why)),
        }
        fx
    }

    /// The cosigner a move carried, taken in again as if just offered: its network is followed
    /// (now `Same`), then its slot filled.
    pub(crate) fn again(&mut self, slot: u8, key: &Text, cx: &Ctx<'_>) -> FlowFx<MakeWallet> {
        match self.cosigner_for(key, cx) {
            Ok((key, net)) => self.follow(slot, key, net),
            Err(why) => {
                self.refuse(Refusal::Cosigner(why));
                FlowFx::<MakeWallet>::none()
            }
        }
    }

    /// Scan its xpub, on slot `slot`: asks for a scan of that slot's key, whose number (from 1)
    /// titles the scanner and names the slot its answer goes to.
    pub(crate) fn scan(slot: u8) -> FlowFx<MakeWallet> {
        FlowFx::<MakeWallet>::none().out(Out::Scan(ScanFor::SlotKey(slot.saturating_add(1))))
    }
}

/// Another slot opened over a making that holds rolls or words, waiting on the question: what
/// Discard opens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Opening {
    /// New words or New key on slot `n`: its making.
    Card(u8),
    /// Change on slot `n`: its pick.
    Pick(u8),
}

impl Opening {
    /// The slot it opens.
    pub(crate) fn slot(self) -> u8 {
        match self {
            Opening::Card(k) | Opening::Pick(k) => k,
        }
    }

    /// The press that opens it.
    pub(crate) fn press(self) -> crate::msg::Press {
        match self {
            Opening::Card(k) => crate::msg::Press::KeyOnCard(k),
            Opening::Pick(k) => crate::msg::Press::SlotPick(k),
        }
    }
}
