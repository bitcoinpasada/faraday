//! Generate with dice (`main`'s `dice_entry/mod.rs`): the rolls typed, and beside them, on Faraday
//! Demo, the roller (`docs/CODEX32.md` §5.6). A rolled value lands on the rolls as a key pressed
//! would, and is marked as this computer's, so that the passphrase's strength line says
//! "simulated dice".
//!
//! [`DiceEntry`] holds the rolls, the list and the roller and knows nothing of who opened it: the
//! host passes the tag it opened it for and takes back from Use the phrase, its bits and the
//! simulated marks. The rolls are a secret: wiped when the entry is put away, used or locked.

use faraday_bip::diceware::List;
use faraday_strings::{EN, fill};
use faraday_text::secret::SecretText;

use faraday_dice::{Act, PerClick, Roller, Sim};

/// Bits of a passphrase from dice counted strong: six words of the EFF long list
/// (`docs/VAULT.md` §3.1).
pub const STRONG_BITS: u32 = 77;

/// The words this list needs for a strong passphrase, said with where the lists come from: text,
/// since Faraday is offline.
pub fn dice_aim(list: List) -> String {
    // public text: the word count shown
    let n = (1..=20)
        .find(|&n| list.bits(n) >= STRONG_BITS)
        .unwrap_or(20);
    fill(
        EN.vaults_aim_for_words,
        &[
            &faraday_text::text!("{}", n),
            &faraday_text::text!("{}", STRONG_BITS),
        ],
    )
}

/// The words a list's dice rolls spell, for as many whole words as the rolls make
/// (`faraday-bip`'s diceware lists, in roll order).
pub fn dice_words(rolls: &str, list: List) -> Vec<&'static str> {
    let per = list.dice_per_word();
    let digits: Vec<u8> = rolls
        .bytes()
        .filter(|b| (b'1'..=b'6').contains(b))
        .map(|b| b - b'0')
        .collect();
    digits
        .chunks_exact(per)
        .filter_map(|w| list.word(w))
        .collect()
}

/// The place in its list of each whole word the rolls make, in order: the dice read as a number
/// in base 6, first die highest.
pub fn dice_word_indices(rolls: &str, list: List) -> Vec<u16> {
    let digits: Vec<u16> = rolls
        .bytes()
        .filter(|b| (b'1'..=b'6').contains(b))
        .map(|b| u16::from(b - b'1'))
        .collect();
    digits
        .chunks_exact(list.dice_per_word())
        .map(|w| w.iter().fold(0u16, |n, d| n * 6 + d))
        .collect()
}

/// The most words the roller adds, one click or many.
const MAX_WORDS: usize = 20;

/// Where typing goes inside the entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The dice rolls.
    Dice,
    /// The roller's typed number of rolls per click.
    Rolls,
}

/// A press on the dice entry or the roller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pad {
    /// A key of the pad: a face, 1 to 6, or 0 for Backspace.
    Face(u8),
    /// The list's place in `faraday-bip`'s lists.
    List(u8),
    /// Use these words.
    Use,
    /// Put the dice away.
    Close,
    /// A press on the roller (Faraday Demo).
    Roller(Act),
}

/// What a press or a key did for the host.
#[derive(Default)]
pub struct Pressed {
    /// `Some(f)`: the focus is now `f` (and none when the entry is put away). `None`: as it was.
    pub focus: Option<Option<Part>>,
    /// Use: what the rolls made.
    pub used: Option<Used>,
}

/// What Use hands back: the words the rolls made.
pub struct Used {
    /// The host's tag the entry was opened with.
    pub tag: usize,
    /// The words joined with no space; empty when the rolls made none.
    pub phrase: SecretText,
    /// Their bits.
    pub bits: f32,
    /// Which of the rolls this computer made.
    pub sim: Sim,
}

/// The tag, rolls and list while the entry is open.
struct Open {
    tag: usize,
    rolls: SecretText,
    list: List,
}

/// Generate with dice: the rolls typed, the list they are read in and the roller, while the entry
/// is open.
#[derive(Default)]
pub struct DiceEntry {
    open: Option<Open>,
    /// The roller beside the rolls (Faraday Demo).
    roller: Roller,
}

impl DiceEntry {
    /// Whether the entry is open.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The tag it was opened for.
    pub fn tag(&self) -> Option<usize> {
        self.open.as_ref().map(|o| o.tag)
    }

    /// The rolls so far.
    pub fn rolls(&self) -> &str {
        self.open.as_ref().map_or("", |o| o.rolls.as_str())
    }

    /// The list the rolls are read in.
    pub fn list(&self) -> Option<List> {
        self.open.as_ref().map(|o| o.list)
    }

    /// The roller.
    pub fn roller(&self) -> &Roller {
        &self.roller
    }

    /// The roller, to give it an answer or a tick.
    pub(crate) fn roller_mut(&mut self) -> &mut Roller {
        &mut self.roller
    }

    /// Opens the entry for `tag`; pressed again for the same tag, the rolls box keeps what is
    /// rolled. The focus is the rolls.
    pub fn start(&mut self, tag: usize) -> Pressed {
        if self.open.as_ref().is_none_or(|d| d.tag != tag) {
            self.open = Some(Open {
                tag,
                rolls: SecretText::new(),
                list: List::Large,
            });
            self.roller.reset();
        }
        Pressed {
            focus: Some(Some(Part::Dice)),
            used: None,
        }
    }

    /// Puts the entry away: the rolls are wiped.
    pub fn close(&mut self) {
        self.open = None;
        self.roller.reset();
    }

    /// How many more rolls the entry takes now: up to [`MAX_WORDS`] words' worth, and for To the
    /// end only as far as a strong passphrase (a lookup).
    pub fn room(&self) -> usize {
        let Some(open) = self.open.as_ref() else {
            return 0;
        };
        let per = open.list.dice_per_word();
        let end = if self.roller.per() == PerClick::ToEnd {
            (STRONG_BITS as f32 / open.list.bits_per_word()).ceil() as usize
        } else {
            MAX_WORDS
        };
        (end * per).saturating_sub(open.rolls.as_str().len())
    }

    /// A press. The roller's is the host's to allow (Faraday Demo, `State::roller_offered`).
    /// `reduce` is whether Reduce motion is on.
    pub fn press(&mut self, p: Pad, now_ms: u64, reduce: bool) -> Pressed {
        let mut out = Pressed::default();
        match p {
            Pad::Face(0) => {
                if let Some(open) = self.open.as_mut() {
                    open.rolls.pop();
                    self.roller.trim(open.rolls.as_str().len());
                }
            }
            Pad::Face(f @ 1..=6) => {
                if let Some(open) = self.open.as_mut() {
                    open.rolls.push(char::from(b'0' + f));
                }
            }
            Pad::Face(_) => {}
            Pad::List(k) => {
                if let Some(open) = self.open.as_mut()
                    && let Some(&l) = List::ALL.get(usize::from(k))
                    && l != open.list
                {
                    open.list = l;
                    open.rolls.clear();
                    self.roller.reset();
                }
            }
            Pad::Use => {
                out.used = self.use_words();
                if out.used.is_some() {
                    out.focus = Some(None);
                }
            }
            Pad::Close => {
                self.close();
                out.focus = Some(None);
            }
            Pad::Roller(r) => {
                let room = self.room();
                self.roller.act(r, room, now_ms);
                out.focus = Some(Some(if r == Act::Count {
                    Part::Rolls
                } else {
                    Part::Dice
                }));
                if r == Act::Roll {
                    self.tick(now_ms, reduce);
                }
            }
        }
        out
    }

    /// Takes the words the rolls made and puts the entry away.
    fn use_words(&mut self) -> Option<Used> {
        let Open { tag, rolls, list } = self.open.take()?;
        let words = dice_words(rolls.as_str(), list);
        let sim = self.roller.sim(words.len() * list.dice_per_word());
        self.roller.reset();
        let mut phrase = SecretText::new();
        // The words join with nothing between them, as `main` makes the passphrase.
        for w in &words {
            phrase.push_str(w);
        }
        Some(Used {
            tag,
            phrase,
            bits: words.len() as f32 * list.bits_per_word(),
            sim,
        })
    }

    /// The roller's tick: the values it made land on the rolls. Returns whether the screen needs
    /// a frame.
    pub fn tick(&mut self, now_ms: u64, reduce: bool) -> bool {
        if !self.roller.active() {
            return false;
        }
        let room = self.room();
        let Some(len) = self.open.as_ref().map(|d| d.rolls.as_str().len()) else {
            self.roller.reset();
            return false;
        };
        let (values, redraw) = self.roller.tick(now_ms, reduce, len, room);
        if let Some(open) = self.open.as_mut() {
            for v in values {
                open.rolls.push(char::from(b'0' + v));
            }
        }
        redraw
    }

    /// Typing while the rolls or the roller's number has the keys.
    pub fn key(
        &mut self,
        part: Part,
        key: &faraday_port::event::Key,
        now_ms: u64,
        reduce: bool,
    ) -> Pressed {
        use faraday_port::event::Key as K;
        let mut out = Pressed::default();
        if part == Part::Rolls {
            match key {
                K::Char(c) => self.roller.digit(*c),
                K::Backspace => self.roller.backspace(),
                K::Enter => out.focus = Some(Some(Part::Dice)),
                _ => {}
            }
            return out;
        }
        if let Some(open) = self.open.as_mut() {
            match key {
                K::Char(c) if ('1'..='6').contains(c) => open.rolls.push(*c),
                K::Backspace => {
                    open.rolls.pop();
                    self.roller.trim(open.rolls.as_str().len());
                }
                K::Enter => return self.press(Pad::Use, now_ms, reduce),
                _ => {}
            }
        }
        out
    }

    /// Wipes everything at a lock: the rolls, the roller's answer and marks.
    pub(crate) fn at_lock(&mut self) {
        self.close();
        self.roller = Roller::default();
    }

    /// Whether rolls or an answer are held.
    pub(crate) fn holds(&self) -> bool {
        self.open.is_some() || self.roller.holds()
    }
}
