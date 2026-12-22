//! What Generate with dice's entry takes (`main`'s `dice_entry::Press`): its presses, which the
//! page that hosts it (Create a vault) passes on, and the bits its words are called strong from.

use crate::Act;

/// Bits of a passphrase from dice counted strong: six words of the EFF long list
/// (`docs/VAULT.md` §3.1).
pub const STRONG_BITS: u32 = 77;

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
    /// A press on a word the rolls made: the list the entry reads (its place in `faraday-bip`'s
    /// lists) and the word's place in it. The host opens the word list at the word.
    Word(u8, u16),
    /// A key typed in the rolls' box, from the route the runtime sends keys through (04 §12.6.7).
    Key(faraday_port::event::Typed),
    /// A press on the roller (Faraday Demo).
    Roller(Act),
}
