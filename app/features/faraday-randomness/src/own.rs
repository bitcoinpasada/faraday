//! Add randomness's batch logic (`docs/OWN-RANDOMNESS.md` §2.2; `main`'s `fresh/page.rs`): the
//! chosen source and the batch being entered on it, through `faraday-entropy`'s accumulators as
//! New key takes them. A batch of dice, coins or cards goes to the session at its Add; a camera
//! frame goes in as it is taken. What a batch makes is its commitment, which the session hashes
//! into the person's accumulator; the batch itself is wiped then, and at the lock.

use faraday_entropy::{CameraNoise, CardDraws, CoinFlips, DiceRolls, FrameStats, PointerKeys};
use faraday_kernel::session::OwnSource;
use faraday_kernel::{AtLock, Holds, Wiped, plain_at_lock};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_strings::EN;

/// A press on Add randomness's pad and buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    /// Choose the source shown.
    Source(OwnSource),
    /// A die's face, 1 to 6.
    Roll(u8),
    /// A coin: heads (`true`) or tails.
    Flip(bool),
    /// A card's rank, 0 (ace) to 12 (king), picked before its suit.
    Rank(u8),
    /// A card's suit, 0 to 3 (spades, hearts, diamonds, clubs), which draws the card.
    Suit(u8),
    /// Take the camera's newest frame: it is added at once.
    Frame,
    /// Dice: the rolls are typed (`true`) or pressed as buttons.
    Typing(bool),
    /// Take back the batch's last entry.
    Undo,
    /// Forget the batch.
    Clear,
    /// Add the batch to the session.
    Add,
}

/// A batch the page hands to the session: its source, its commitment and how many it holds.
pub(crate) type Batch = (OwnSource, [u8; 32], u32);

/// What the last press could not do, shown beside the pad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Note {
    /// A card already drawn from this deck.
    CardDrawn,
    /// Take a frame with no camera picture yet.
    NoPicture,
    /// A frame with too little variation.
    TooLittleVariation,
}

impl Note {
    pub(crate) fn words(self) -> &'static str {
        match self {
            Note::CardDrawn => EN.keygen_card_already_drawn,
            Note::NoPicture => EN.keygen_no_camera_picture,
            Note::TooLittleVariation => EN.keygen_too_little_variation,
        }
    }
}

/// Add randomness while it is open. Its batches are the person's own randomness and are wiped as
/// they are added, as the page goes and at the lock.
#[derive(AtLock)]
pub(crate) struct Own {
    /// The source shown.
    #[lock(session)]
    source: OwnSource,
    /// The person has chosen `source`: until then no pad is live, no key is taken and no camera
    /// runs (owner, 2026-10-26: nothing is collected passively).
    #[lock(session)]
    chosen: bool,
    /// Rolls not yet added.
    #[lock(typed)]
    dice: Wiped<DiceRolls>,
    /// Flips not yet added.
    #[lock(typed)]
    coins: Wiped<CoinFlips>,
    /// Cards drawn from the deck being entered, not yet added.
    #[lock(typed)]
    cards: Wiped<CardDraws>,
    /// Pointer moves and keys not yet added.
    #[lock(typed)]
    pk: Wiped<PointerKeys>,
    /// Dice are entered by typing, with the box shown, or by buttons, as the person chose; none:
    /// the display chooses (`typing_or`).
    #[lock(session)]
    typing: Wiped<Option<bool>>,
    /// A card's rank, picked before its suit.
    #[lock(session)]
    rank: Option<u8>,
    /// The camera's newest frame's luma, while the camera is on; wiped when replaced.
    #[lock(typed)]
    frame: Option<Bytes>,
    /// The last frame taken's statistics, taken or refused.
    #[lock(session)]
    last_frame: Wiped<Option<FrameStats>>,
    /// What the last press could not do.
    #[lock(session)]
    note: Option<Note>,
}

impl Own {
    /// No source chosen: none is until the person presses one, Camera listed first (§2.2).
    pub(crate) fn unchosen() -> Self {
        Own {
            source: OwnSource::Camera,
            chosen: false,
            dice: Wiped::new(
                DiceRolls::new(),
                |d| Holds::secret(!d.is_empty()),
                DiceRolls::clear,
            ),
            coins: Wiped::new(
                CoinFlips::new(),
                |c| Holds::secret(!c.is_empty()),
                CoinFlips::clear,
            ),
            cards: Wiped::new(
                CardDraws::new(),
                |c| Holds::secret(!c.is_empty()),
                CardDraws::clear,
            ),
            pk: Wiped::new(
                PointerKeys::new(),
                |p| Holds::secret(!p.is_empty()),
                PointerKeys::clear,
            ),
            typing: Wiped::new(None, |_| Holds::NONE, |t| *t = None),
            rank: None,
            frame: None,
            last_frame: Wiped::new(None, |_| Holds::NONE, |f| *f = None),
            note: None,
        }
    }

    /// The source shown.
    pub(crate) fn source(&self) -> OwnSource {
        self.source
    }

    /// Whether a source has been chosen.
    pub(crate) fn chosen(&self) -> bool {
        self.chosen
    }

    /// Dice are entered by typing (the box) rather than by buttons: as the person chose, else
    /// `default`, the display's own.
    pub(crate) fn typing_or(&self, default: bool) -> bool {
        self.typing.unwrap_or(default)
    }

    /// The rank picked, waiting for its suit.
    pub(crate) fn rank(&self) -> Option<u8> {
        self.rank
    }

    /// The last frame taken's statistics, taken or refused.
    pub(crate) fn last_frame(&self) -> Option<FrameStats> {
        *self.last_frame
    }

    /// What the last press could not do.
    pub(crate) fn note(&self) -> Option<Note> {
        self.note
    }

    /// Whether Add takes the shown source's batch: it holds an entry.
    pub(crate) fn can_add(&self) -> bool {
        self.batch_len() > 0
    }

    /// Whether a camera picture is held to take.
    pub(crate) fn frame_live(&self) -> bool {
        self.frame.is_some()
    }

    /// The cards drawn from the deck being entered.
    pub(crate) fn cards(&self) -> &CardDraws {
        &self.cards
    }

    /// Pointer moves and keys taken so far, not yet added.
    pub(crate) fn pointer_keys(&self) -> (u32, u32) {
        (self.pk.moves(), self.pk.keys())
    }

    /// The bits the dice rolls not yet added hold.
    pub(crate) fn dice_bits(&self) -> f32 {
        self.dice.bits_collected()
    }

    /// Whether the dice batch is long enough for 256 bits alone.
    pub(crate) fn dice_enough(&self) -> bool {
        self.dice.len() >= DiceRolls::needed(faraday_entropy::Strength::Bits256)
    }

    /// The dice rolls as the digits typed, for the box.
    pub(crate) fn rolls_text(&self) -> faraday_text::Text {
        let mut text = faraday_text::Text::with_room(self.dice.len());
        for r in self.dice.rolls() {
            text.push(char::from(b'0' + r));
        }
        text
    }

    /// Whether the camera is wanted: Camera is the source chosen.
    pub(crate) fn wants_camera(&self) -> bool {
        self.chosen && self.source == OwnSource::Camera
    }

    /// Whether Pointer and keys is the source chosen.
    fn takes_pointer_keys(&self) -> bool {
        self.chosen && self.source == OwnSource::PointerKeys
    }

    /// The camera's newest frame, in place of the one before (which wipes).
    pub(crate) fn camera_frame(&mut self, luma: Bytes) {
        self.frame = Some(luma);
    }

    /// The camera went off: its last frame goes.
    pub(crate) fn camera_off(&mut self) {
        self.frame = None;
    }

    /// How many entries the shown source's batch holds.
    pub(crate) fn batch_len(&self) -> usize {
        match self.source {
            OwnSource::Dice => self.dice.len(),
            OwnSource::Coins => self.coins.len(),
            OwnSource::Cards => self.cards.len(),
            OwnSource::Camera | OwnSource::PointerKeys => 0,
        }
    }

    /// Pointer and keys' batch, to add now, however few it holds.
    pub(crate) fn flush(&mut self) -> Option<Batch> {
        let (c, n) = self.pk.commit()?;
        Some((OwnSource::PointerKeys, c, n))
    }

    /// Whether Pointer and keys takes `key`: a character, Backspace or Delete, while it is the
    /// source chosen.
    pub(crate) fn takes_key(&self, key: &Key) -> bool {
        self.takes_pointer_keys() && key_code(key).is_some()
    }

    /// A key typed for Pointer and keys at `ms`: the batch to add once it holds 64. `None` too
    /// for a key the source does not take.
    pub(crate) fn key_typed(&mut self, key: &Key, ms: u64) -> Option<Batch> {
        let code = key_code(key).filter(|_| self.takes_pointer_keys())?;
        self.pk.key(code, ms).then(|| self.flush()).flatten()
    }

    /// The pointer over Pointer and keys' area at `(x, y)`, the frame's pixels, at `ms`: the batch
    /// to add once it holds 64.
    pub(crate) fn pointer_moved(&mut self, (x, y): (u16, u16), ms: u64) -> Option<Batch> {
        if !self.takes_pointer_keys() {
            return None;
        }
        self.pk.pointer(x, y, ms).then(|| self.flush()).flatten()
    }

    /// A press. Returns the batch to add to the session, when the press makes one: Add with
    /// entries in, a camera frame taken, or Pointer and keys left with events held.
    pub(crate) fn act(&mut self, a: Act) -> Option<Batch> {
        self.note = None;
        if !self.chosen && !matches!(a, Act::Source(_)) {
            return None;
        }
        match a {
            Act::Source(s) => {
                // Leaving Pointer and keys adds what it took.
                let left = (s != self.source).then(|| self.flush()).flatten();
                self.source = s;
                self.chosen = true;
                self.rank = None;
                return left;
            }
            Act::Roll(f) if self.source == OwnSource::Dice => {
                self.dice.push(f);
            }
            Act::Flip(h) if self.source == OwnSource::Coins => {
                self.coins.push(h);
            }
            Act::Rank(r) if self.source == OwnSource::Cards => self.rank = Some(r),
            Act::Suit(s) if self.source == OwnSource::Cards => self.suit(s),
            Act::Frame if self.source == OwnSource::Camera => return self.take_frame(),
            Act::Typing(t) => *self.typing = Some(t),
            Act::Undo => self.undo(),
            Act::Clear => self.clear_shown(),
            Act::Add => return self.take_batch(),
            Act::Roll(_) | Act::Flip(_) | Act::Rank(_) | Act::Suit(_) | Act::Frame => {}
        }
        None
    }

    /// A suit after a rank draws the card; a card already out of this deck is refused, as New
    /// key refuses it.
    fn suit(&mut self, s: u8) {
        let Some(r) = self.rank.take() else {
            return;
        };
        if let Some(i) = faraday_entropy::card_index(r, s)
            && !self.cards.push(i)
        {
            self.note = Some(Note::CardDrawn);
        }
    }

    /// The newest frame, hashed as New key hashes it, and refused as New key refuses one with
    /// too little variation.
    fn take_frame(&mut self) -> Option<Batch> {
        let Some(luma) = self.frame.as_ref() else {
            self.note = Some(Note::NoPicture);
            return None;
        };
        let mut camera = CameraNoise::new();
        let (stats, taken) = camera.push(luma.expose());
        *self.last_frame = Some(stats);
        if !taken {
            self.note = Some(Note::TooLittleVariation);
            return None;
        }
        Some((OwnSource::Camera, camera.commitment(), 1))
    }

    /// The shown source's last entry back, or the rank picked.
    fn undo(&mut self) {
        if self.rank.take().is_some() {
            return;
        }
        match self.source {
            OwnSource::Dice => {
                self.dice.pop();
            }
            OwnSource::Coins => {
                self.coins.pop();
            }
            OwnSource::Cards => {
                self.cards.pop();
            }
            OwnSource::Camera | OwnSource::PointerKeys => {}
        }
    }

    /// Forgets the shown source's batch.
    fn clear_shown(&mut self) {
        self.rank = None;
        match self.source {
            OwnSource::Dice => self.dice.clear(),
            OwnSource::Coins => self.coins.clear(),
            OwnSource::Cards => self.cards.clear(),
            OwnSource::Camera | OwnSource::PointerKeys => {}
        }
    }

    /// The shown source's batch as its commitment, wiped once taken. An empty batch is not
    /// taken.
    fn take_batch(&mut self) -> Option<Batch> {
        let n = u32::try_from(self.batch_len()).ok().filter(|&n| n > 0)?;
        let commitment = match self.source {
            OwnSource::Dice => self.dice.commitment(),
            OwnSource::Coins => self.coins.commitment(),
            OwnSource::Cards => self.cards.commitment(),
            OwnSource::Camera | OwnSource::PointerKeys => return None,
        };
        let source = self.source;
        self.clear_shown();
        Some((source, commitment, n))
    }

    /// A key typed on the page: a die's face, H or T, a card's rank then its suit (S H D C),
    /// Space for a picture, Backspace and Enter. Returns the press it stands for.
    pub(crate) fn key(&self, key: &Key) -> Option<Act> {
        // Keys count only once a source that takes them is chosen.
        if !self.chosen {
            return None;
        }
        match key {
            Key::Backspace => Some(Act::Undo),
            Key::Enter if self.source != OwnSource::Camera => Some(Act::Add),
            Key::Char(' ') if self.source == OwnSource::Camera => Some(Act::Frame),
            Key::Char(c) => self.typed(c.to_ascii_uppercase()),
            _ => None,
        }
    }

    /// A character typed, for the shown source.
    fn typed(&self, c: char) -> Option<Act> {
        match self.source {
            OwnSource::Dice => c
                .to_digit(10)
                .and_then(|d| u8::try_from(d).ok())
                .filter(|d| (1..=6).contains(d))
                .map(Act::Roll),
            OwnSource::Coins => match c {
                'H' => Some(Act::Flip(true)),
                'T' => Some(Act::Flip(false)),
                _ => None,
            },
            OwnSource::Cards if self.rank.is_some() => ['S', 'H', 'D', 'C']
                .iter()
                .position(|s| *s == c)
                .and_then(|s| u8::try_from(s).ok())
                .map(Act::Suit),
            OwnSource::Cards => faraday_entropy::RANKS
                .iter()
                .position(|r| *r == c)
                .and_then(|r| u8::try_from(r).ok())
                .map(Act::Rank),
            OwnSource::Camera | OwnSource::PointerKeys => None,
        }
    }
}

/// A key's code in Pointer and keys' record: a character's Unicode scalar value; Backspace and
/// Delete the two values after the last one. The keys that move about the page are not taken.
fn key_code(key: &Key) -> Option<u32> {
    match key {
        Key::Char(c) => Some(u32::from(*c)),
        Key::Backspace => Some(0x11_0000),
        Key::Delete => Some(0x11_0001),
        _ => None,
    }
}

plain_at_lock!(Note);
