//! The options on the Randomness card: a source and, for dice, how the rolls are read
//! (`main`'s `keygen::Way`, `WAYS`, `Group`).
//!
//! The camera is not here as a member of a mix: it is open work (the spec's **Open:** line). The
//! device's own generator is here and asked for only by a press (`Press::Draw`).

use faraday_entropy::{DiceProcedure, Source};

/// One option on the Randomness card.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    /// Each roll read as a flip, as Coins reads a die.
    DiceFlips,
    /// Coin flips.
    Coins,
    /// Rolls that name words directly (BitBox), the last word's low bits replaced by the checksum.
    DiceWords,
    /// Rolls hashed (Coldcard, SeedSigner).
    DiceHashed,
    /// Rolls hashed with every 6 written 0 (Keystone).
    DiceSixAsZero,
    /// Hex digits made elsewhere.
    Hex,
    /// Cards from a shuffled deck.
    Cards,
    /// Several sources combined (`faraday_entropy::Mixed`): the members are picked, then each is
    /// entered to its own full count.
    Mix,
    /// This device's generator.
    Device,
}

/// The sources a mix may take, in the order the card lists them (`faraday_entropy::MIX_SOURCES`
/// without the camera, which no host feeds yet).
pub const MEMBERS: [Source; 4] = [Source::Dice, Source::Coins, Source::Cards, Source::Device];

/// The options, in the order the card lists them. A press carries an option by its place here.
pub const WAYS: [Way; 9] = [
    Way::DiceWords,
    Way::DiceFlips,
    Way::Coins,
    Way::DiceHashed,
    Way::DiceSixAsZero,
    Way::Hex,
    Way::Cards,
    Way::Mix,
    Way::Device,
];

/// The groups the Randomness card lists the options in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    /// The person's own entropy, every word of which can be worked out by hand as it comes in.
    ByHand,
    /// The person's own entropy, which the device hashes or splits into the words.
    Computed,
    /// This device's generator.
    Device,
}

impl Way {
    /// Its place in [`WAYS`].
    pub fn index(self) -> u8 {
        WAYS.iter().position(|w| *w == self).unwrap_or(0) as u8
    }

    /// The option at a place in [`WAYS`].
    pub fn at(index: u8) -> Option<Way> {
        WAYS.get(usize::from(index)).copied()
    }

    /// The source it enters.
    pub fn source(self) -> Source {
        match self {
            Way::DiceFlips | Way::DiceWords | Way::DiceHashed | Way::DiceSixAsZero => Source::Dice,
            Way::Coins => Source::Coins,
            Way::Hex => Source::Hex,
            Way::Cards => Source::Cards,
            Way::Mix => Source::Mix,
            Way::Device => Source::Device,
        }
    }

    /// The procedure its rolls follow.
    pub fn procedure(self) -> DiceProcedure {
        match self {
            Way::DiceWords => DiceProcedure::Words,
            Way::DiceSixAsZero => DiceProcedure::SixAsZero,
            Way::DiceFlips
            | Way::Coins
            | Way::DiceHashed
            | Way::Hex
            | Way::Cards
            | Way::Mix
            | Way::Device => DiceProcedure::Hashed,
        }
    }

    /// Whether a key made as SLIP-39 shares (`shares`) takes it: a share's words are no list of the
    /// entries' own, so dice that name words are not offered there.
    pub fn offered(self, shares: bool) -> bool {
        !(shares && self == Way::DiceWords)
    }

    /// The group it is listed in.
    pub fn group(self) -> Group {
        match self {
            Way::Device => Group::Device,
            Way::DiceFlips | Way::Coins | Way::DiceWords => Group::ByHand,
            Way::DiceHashed | Way::DiceSixAsZero | Way::Hex | Way::Cards | Way::Mix => {
                Group::Computed
            }
        }
    }
}
