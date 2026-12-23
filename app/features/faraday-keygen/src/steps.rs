//! New key's steps as Back and Forward walk them (`main`'s `keygen::steps`, `kstep`).

use faraday_kernel::Public;

/// The flow's steps, in order.
///
/// `main`'s codex32 cards and its Typed card are other flows' (the spec's **Open:** line).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// How the key comes in: made here, typed, or scanned.
    Start,
    /// 12, 15, 18, 21 or 24 words.
    Length,
    /// Which source.
    Source,
    /// Rolling, flipping, drawing, typing or asking the generator.
    Enter,
    /// The counts of the entries behind the SLIP-39 shares just dealt, and the cautions on them.
    Check,
    /// The words, and Lock in, which adds the key.
    Key,
    /// The words, shown once written.
    Words,
    /// The backup quiz over them.
    Quiz,
    /// The result: the key's name and fingerprint, and what to do next (a wallet with it,
    /// another key, Done).
    Made,
}

/// The cards of a key made here, in order.
pub const MADE: [Step; 8] = [
    Step::Start,
    Step::Length,
    Step::Source,
    Step::Enter,
    Step::Key,
    Step::Words,
    Step::Quiz,
    Step::Made,
];

/// The cards of a key made as SLIP-39 shares, in order: the shares are written and quizzed before
/// the key is added.
pub const SHARES: [Step; 8] = [
    Step::Start,
    Step::Length,
    Step::Source,
    Step::Enter,
    Step::Check,
    Step::Words,
    Step::Quiz,
    Step::Made,
];

/// Whose dice made the entries (`docs/CODEX32.md` §5.6).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Dice {
    /// The person's own, or no dice.
    Yours,
    /// Faraday Demo's die rolled some of them.
    Both,
    /// Faraday Demo's die rolled them all.
    Simulated,
}

/// The value an answered step shows in Your choices: never a secret, a count, a name or a
/// fingerprint.
#[derive(Public)]
pub enum Answer {
    /// The Start card's choice, by its press number (`Start::index`).
    Start(u8),
    /// The words the key has.
    Length(u8),
    /// The shares a SLIP-39 key is dealt as: the shares needed, the shares dealt, the words each
    /// has.
    Split(u8, u8, u8),
    /// The option, by its place in `WAYS`.
    Source(u8),
    /// The entries in and the entries needed.
    Entered {
        /// How many entries are in.
        have: usize,
        /// How many entries are needed.
        need: usize,
        /// Whose dice they were.
        dice: Dice,
    },
    /// How many cautions the entries behind the shares have.
    Cautions(u8),
    /// The key is added; its fingerprint is the session's, drawn from its view.
    Key,
    /// The words were written down.
    Words,
    /// The shares were written down: how many.
    Shares(u8),
    /// The quiz was passed, or skipped.
    Quiz {
        /// Whether the quiz was skipped.
        skipped: bool,
    },
}
