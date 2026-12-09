//! The worksheet's plain vocabulary: the cards, the splits, the ways in, the dice the person
//! rolls and what a cell, a tab and a note name (`main`'s `codex32/mod.rs`, without what only
//! drawing used: the pan, the fit, the panels' scrolls and the memos of the last frame).

use faraday_bip::codex32::Error;
use faraday_bip::keys::Fingerprint;
use faraday_crypto::Zeroize;
use faraday_entropy::booklet::{self, BOOKLET_DICE};
use faraday_kernel::Public;
use faraday_text::Text;

/// The flow's cards, in order (`docs/CODEX32.md` §6.1 to §6.7).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Card {
    /// Length and split (§6.1).
    Scheme,
    /// The identifier, typed (§6.2).
    Identifier,
    /// Dice or characters typed (§6.3).
    Entropy,
    /// The sheets on screen, filling live (§6.4).
    Enter,
    /// The worksheets read back, a tab each (§6.5).
    Sheets,
    /// One string at a time, typed back (§6.6).
    Strings,
    /// Strings made: the Result, and Lock in (§6.7).
    Made,
}

/// The cards in order. A press carries a card by its place here.
pub const CARDS: [Card; 7] = [
    Card::Scheme,
    Card::Identifier,
    Card::Entropy,
    Card::Enter,
    Card::Sheets,
    Card::Strings,
    Card::Made,
];

impl Card {
    /// Its place in [`CARDS`].
    #[must_use]
    pub fn index(self) -> u8 {
        CARDS
            .iter()
            .position(|c| *c == self)
            .and_then(|i| u8::try_from(i).ok())
            .unwrap_or(0)
    }
}

/// The Scheme card's split (§6.1).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Split {
    /// Any 2 of 3 strings.
    TwoOfThree,
    /// Any 3 of 5.
    ThreeOfFive,
    /// The threshold and the strings by steppers.
    Other,
    /// No threshold: the secret alone (k = 0).
    Alone,
}

/// The splits in the order the card lists them.
pub const SPLITS: [Split; 4] = [
    Split::TwoOfThree,
    Split::ThreeOfFive,
    Split::Other,
    Split::Alone,
];

/// Where the entropy comes from (§6.3).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Way {
    /// Five dice by the booklet's de-biasing worksheet (§5.1).
    Dice,
    /// Characters made on paper, typed (§5.2).
    Typed,
    /// Shares made by hand, each string typed whole (§5.3, §8.1): the flow hands over to Add a
    /// key's codex32 form, Make the rest on.
    Shares,
}

/// The ways in the order the card lists them.
pub const WAYS: [Way; 3] = [Way::Dice, Way::Typed, Way::Shares];

/// The dice offered, by their faces (§5.1).
pub const DIE_SIZES: [u8; 6] = [4, 6, 8, 10, 12, 20];

/// The highest panel of the small window's context (Dice, Checksum, String).
pub const PANEL_MAX: u8 = 3;

/// A die's colour (§5.1): the booklet asks for five distinct dice.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum DieColour {
    /// A red die.
    Red,
    /// An orange die.
    Orange,
    /// A yellow die.
    Yellow,
    /// A green die.
    Green,
    /// A blue die.
    Blue,
    /// A purple die.
    Purple,
    /// A white die.
    White,
    /// A black die.
    Black,
}

/// The colours, in the order a press steps through them.
pub const DIE_COLOURS: [DieColour; 8] = [
    DieColour::Red,
    DieColour::Orange,
    DieColour::Yellow,
    DieColour::Green,
    DieColour::Blue,
    DieColour::Purple,
    DieColour::White,
    DieColour::Black,
];

impl DieColour {
    /// The colour after this one, round the list.
    #[must_use]
    pub fn next(self) -> DieColour {
        let i = DIE_COLOURS.iter().position(|c| *c == self).unwrap_or(0);
        DIE_COLOURS[(i + 1) % DIE_COLOURS.len()]
    }
}

/// The dice the person rolls: their faces, and each die's colour, die 1 first. Kept for the
/// session, not in the settings file.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct DiceChoice {
    /// The faces of each die, one of [`DIE_SIZES`].
    pub faces: u8,
    /// Die 1's colour to die 5's.
    pub colours: [DieColour; BOOKLET_DICE],
}

impl Default for DiceChoice {
    /// Six-faced dice in five distinct colours.
    fn default() -> Self {
        DiceChoice {
            faces: booklet::BOOKLET_FACES,
            colours: [
                DieColour::Red,
                DieColour::Blue,
                DieColour::Green,
                DieColour::Yellow,
                DieColour::Purple,
            ],
        }
    }
}

/// A set made of strings typed into Add a key's codex32 form (`docs/CODEX32.md` §8.1, §8.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Given {
    /// **Make the rest** (§8.1 step 2): how many strings in all is asked, then every string not
    /// typed is made.
    Rest,
    /// **Add a share** (§8.2): the index is asked, then its string made.
    Add,
}

/// A cell of a worksheet, as a press names it to open its working (`docs/CODEX32.md` §7.4).
/// `sheet` is an initial share's place for a checksum worksheet, a target's place for a
/// translation worksheet; `b` a box, `j` a step, `i` a cell from 0.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Cell {
    /// A given character of a checksum worksheet's string.
    Given {
        /// The sheet the cell is on.
        sheet: u8,
        /// The box.
        b: u8,
    },
    /// The residue of `ms`, under the first row.
    Hrp {
        /// The sheet the cell is on.
        sheet: u8,
        /// The cell, from 0.
        i: u8,
    },
    /// A sum row's cell (the row past the last step is the final row).
    Sum {
        /// The sheet the cell is on.
        sheet: u8,
        /// The step.
        j: u8,
        /// The cell, from 0.
        i: u8,
    },
    /// A lookup row's cell.
    Lookup {
        /// The sheet the cell is on.
        sheet: u8,
        /// The step.
        j: u8,
        /// The cell, from 0.
        i: u8,
    },
    /// A translation worksheet's symbol for input `i`.
    Symbol {
        /// The sheet the cell is on.
        sheet: u8,
        /// The cell, from 0.
        i: u8,
    },
    /// Input `i`'s character at box `b`, translated.
    Translated {
        /// The sheet the cell is on.
        sheet: u8,
        /// The cell, from 0.
        i: u8,
        /// The box.
        b: u8,
    },
    /// The sum of the translated characters at box `b`.
    TSum {
        /// The sheet the cell is on.
        sheet: u8,
        /// The box.
        b: u8,
    },
}

/// What a review tab shows.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Tab {
    /// The dice rows of initial share `s`'s characters.
    Dice(usize),
    /// Initial share `s`'s checksum worksheet.
    Checksum(usize),
    /// The `n`-th translation worksheet.
    Translation(usize),
}

/// One die's two values for one character, as entered: struck where they are equal and the die
/// was rolled again. Rolls are secret entropy: wiped with the buffer that holds them, never
/// `Debug`.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct DieRow {
    /// The die, from 0.
    pub die: u8,
    /// Its first value.
    pub first: u8,
    /// Its second value.
    pub second: u8,
}

impl Zeroize for DieRow {
    fn zeroize(&mut self) {
        self.die.zeroize();
        self.first.zeroize();
        self.second.zeroize();
    }
}

impl DieRow {
    /// Its bit: 0 lower, 1 higher; `None` for an equal pair, struck.
    #[must_use]
    pub fn bit(self) -> Option<u8> {
        booklet::bit(self.first, self.second)
    }
}

/// Where an identifier is carried on this device, as a fact the screen words (A30).
#[derive(Public, PartialEq, Eq)]
pub enum Place {
    /// A string typed into Add a key's form.
    AddAKey,
    /// The set of the key loaded with this fingerprint.
    Key(Fingerprint),
    /// A codex32 form of the plan in hand.
    Plan,
    /// A share or key record of the open vault with this name.
    Vault(Text),
}

/// An identifier some set on this device carries already, and where (§6.4.5). Lower case.
#[derive(Public, PartialEq, Eq)]
pub struct Taken {
    /// The identifier.
    pub id: [u8; 4],
    /// Where a set on this device carries it.
    pub place: Place,
}

/// The last thing worth saying on a card, as a fact; `present` words it (A30).
#[derive(Clone, PartialEq, Eq)]
pub enum Note {
    /// The identifier is short of four characters.
    FourCharacters,
    /// The domain refused the set or a character.
    Refused(Error),
    /// The session refused the key the set makes.
    Keys(faraday_keys::Refusal),
    /// A string typed in has the index Add a share asks for.
    IndexTaken,
    /// Practice has no sample set to show.
    NoSample,
    /// The string was not typed back and not skipped.
    TypeItBack,
    /// The dice changed in the middle of a character: its rolls are cleared.
    DiceChanged,
}

/// How a flow begins: what the parent knows that the flow cannot read.
#[derive(Public, Default, PartialEq, Eq)]
pub struct Begin {
    /// The identifiers other sets on this device carry, each with where.
    pub taken: Vec<Taken>,
    /// A wallet's key, made as shares: no "the secret alone" (F240).
    pub shares_only: bool,
    /// The scheme chosen before the flow opened: threshold and strings.
    pub fixed: Option<(u8, u8)>,
    /// The dice the person chose earlier this session.
    pub dice: DiceChoice,
    /// The flow runs in Practice: the person's own rolled strings never leave the entry
    /// screen (`docs/CODEX32.md` §12).
    pub practice: bool,
    /// Begun for Make a new wallet's single key: the key loaded goes back to its slot
    /// (`Out::Locked`), and Cancel leaves the page for the wallet's.
    pub for_wallet: bool,
}

/// A symbol's character, lowercase, from a masked scan of the whole alphabet.
#[must_use]
pub fn char_of(v: u8) -> char {
    char::from(faraday_bip::codex32::symbol_char(v & 31))
}

/// A character's symbol value, either case; `None` outside the alphabet.
#[must_use]
pub fn symbol_of(c: char) -> Option<u8> {
    if !c.is_ascii() {
        return None;
    }
    faraday_bip::codex32::charval(c as u8)
}

/// `v` moved by `d` within `lo..=hi`.
pub(crate) fn step(v: u8, d: i8, lo: u8, hi: u8) -> u8 {
    u8::try_from((i16::from(v) + i16::from(d)).clamp(i16::from(lo), i16::from(hi))).unwrap_or(lo)
}
