//! The working of the words the entries name, word by word, as the dice step shows it (`main`'s
//! `keygen/dice_strip.rs` and `rolled_words`): each entry's face over the bits it gives, the
//! eleven bits read as the word's number in the BIP-39 list, and the word. Only where the person
//! can work each word out by hand (Dice that name words, Dice read as flips, Coins).
//!
//! What is shown is what is made: the bits here are the ones `faraday-entropy` reads (a roll of
//! the first five gives two bits, face 1 to 4 as 00 to 11; the sixth one bit, 4 to 6 as 1; a flip
//! one bit), and the last word's checksum bits are read from the words made, never worked out
//! here.

use faraday_bip::bip39::Language;
use faraday_entropy::{DICE_WORD_FACES, DICE_WORD_ROLLS};

use crate::state::State;
use crate::way::Way;

/// One entry of a word: the face it showed, the bits the key keeps of it and the bits it drops
/// (only the last word's last roll drops one).
pub struct Cell<'s> {
    /// The face: a die's digit, or H or T.
    pub face: &'s str,
    /// The bits the key keeps of it.
    pub bits: &'static str,
    /// The bits it gives that the key drops: the checksum takes their place.
    pub dropped: &'static str,
}

/// One word's working.
pub struct WordWork<'s> {
    /// Its place in the key, from 0.
    pub place: usize,
    /// The entries in so far.
    pub cells: Vec<Cell<'s>>,
    /// The entries the word takes.
    pub per: usize,
    /// The word's number in the list once its bits are all in (the last word's once the words
    /// are made).
    pub index: Option<u16>,
    /// The last word's checksum: how many bits, and their value once the words are made.
    pub checksum: Option<(usize, Option<u16>)>,
}

impl WordWork<'_> {
    /// Whether the word is the key's last, whose low bits are the checksum.
    pub fn last(&self) -> bool {
        self.checksum.is_some()
    }

    /// The word, once its number is known.
    pub fn word(&self) -> Option<&'static str> {
        self.index.map(|i| Language::English.word(i))
    }
}

impl Drop for WordWork<'_> {
    fn drop(&mut self) {
        faraday_crypto::Zeroize::zeroize(&mut self.index);
        if let Some((_, sum)) = self.checksum.as_mut() {
            faraday_crypto::Zeroize::zeroize(sum);
        }
    }
}

/// The working of every word begun, and of the last word always.
pub struct Working<'s> {
    /// Each entry gives one bit (flips), not a roll's two.
    pub one_bit: bool,
    /// The words begun in order, then the last word where it is not begun.
    pub words: Vec<WordWork<'s>>,
    /// The word being made: the first word not whole, or the last word begun once every
    /// entry is in.
    pub at: usize,
    /// A 5 or 6 rolled again, shown struck in the word being made.
    pub rerolled: Option<u8>,
}

/// A roll's bits at place `p` of its word: the first five give two (face 1 to 4 as 00 to 11), the
/// sixth one (4 to 6 as 1).
fn roll_bits(p: usize, face: u8) -> &'static str {
    if p >= DICE_WORD_FACES {
        if face >= 4 { "1" } else { "0" }
    } else {
        ["00", "01", "10", "11"][usize::from(face.saturating_sub(1) & 3)]
    }
}

/// A flip's bit from the face it was read from: H or 4 to 6 is 1.
fn flip_bit(face: &str) -> &'static str {
    if matches!(face, "H" | "4" | "5" | "6") {
        "1"
    } else {
        "0"
    }
}

/// The number eleven bits name, read from the cells' kept bits, first highest.
fn number(cells: &[Cell<'_>]) -> u16 {
    let mut n = 0u16;
    for c in cells {
        for b in c.bits.bytes() {
            n = n << 1 | u16::from(b == b'1');
        }
    }
    n
}

impl State {
    /// Whether there is working to show: the way names words by hand and an entry is in.
    pub fn has_working(&self) -> bool {
        !self.shares()
            && matches!(self.way(), Way::DiceWords | Way::DiceFlips | Way::Coins)
            && self.any_entered()
    }

    /// The working of the words the entries name, where the way names them by hand (Dice that
    /// name words, Dice read as flips, Coins); none for any other way.
    pub fn working(&self, _: faraday_kernel::NoStick<'_>) -> Option<Working<'_>> {
        if self.shares() {
            return None;
        }
        let one_bit = match self.way() {
            Way::DiceWords => false,
            Way::DiceFlips | Way::Coins => true,
            _ => return None,
        };
        let entered = self.entries();
        let faces: Vec<&str> = entered
            .char_indices()
            .filter_map(|(i, c)| entered.get(i..i + c.len_utf8()))
            .collect();
        let words = self.words();
        let last = words - 1;
        let sum_bits = words / 3;
        let per = if one_bit { 11 } else { DICE_WORD_ROLLS };
        let kept = 11 - sum_bits;
        // The last word takes the entries that cover its kept bits: a roll gives two.
        let last_per = if one_bit { kept } else { kept.div_ceil(2) };
        let made = self.indices().and_then(|i| i.get(last).copied());
        let mut out = Vec::new();
        for place in 0..words {
            let from = place * per;
            let take = if place == last { last_per } else { per };
            let got = faces.get(from..faces.len().min(from + take)).unwrap_or(&[]);
            if got.is_empty() && place != last {
                continue;
            }
            let cells: Vec<Cell<'_>> = got
                .iter()
                .enumerate()
                .map(|(p, &face)| {
                    let all = if one_bit {
                        flip_bit(face)
                    } else {
                        roll_bits(p, face.bytes().next().map_or(0, |b| b.wrapping_sub(b'0')))
                    };
                    if place != last {
                        return Cell {
                            face,
                            bits: all,
                            dropped: "",
                        };
                    }
                    // The last word keeps its high bits alone.
                    let start = if one_bit { p } else { 2 * p };
                    let keep = kept.saturating_sub(start).min(all.len());
                    Cell {
                        face,
                        bits: all.get(..keep).unwrap_or(""),
                        dropped: all.get(keep..).unwrap_or(""),
                    }
                })
                .collect();
            let whole = cells.len() == take;
            let index = if place == last {
                made
            } else if whole {
                Some(number(&cells))
            } else {
                None
            };
            out.push(WordWork {
                place,
                checksum: (place == last)
                    .then(|| (sum_bits, made.map(|i| i & ((1 << sum_bits) - 1)))),
                cells,
                per: take,
                index,
            });
        }
        // The word being made: the first not whole; but once a word is whole and the next has
        // nothing yet, the one just made, so its number and word stay in sight until the next
        // entry.
        let whole = faces.len().min(last * per) / per;
        let at = if whole > 0 && faces.len() == whole * per {
            whole - 1
        } else {
            whole
        };
        Some(Working {
            one_bit,
            words: out,
            at: at.min(last),
            rerolled: self.rerolled(),
        })
    }
}
