//! New key's steps as Back and Forward walk them (`main`'s `keygen::steps`, `kstep`).

use faraday_kernel::Public;

/// The flow's steps, in order.
///
/// `main`'s Check card (SLIP-39 only), its codex32 cards and its Typed card are other flows' or
/// open work (the spec's **Open:** line).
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

/// The value an answered step shows in Your choices: never a secret, a count, a name or a
/// fingerprint.
#[derive(Public)]
pub enum Answer {
    /// The Start card's choice, by its press number (`Start::index`).
    Start(u8),
    /// The words the key has.
    Length(u8),
    /// The option, by its place in `WAYS`.
    Source(u8),
    /// The entries in and the entries needed.
    Entered {
        /// How many entries are in.
        have: usize,
        /// How many entries are needed.
        need: usize,
    },
    /// The key is added; its fingerprint is the session's, drawn from its view.
    Key,
    /// The words were written down.
    Words,
    /// The quiz was passed, or skipped.
    Quiz {
        /// Whether the quiz was skipped.
        skipped: bool,
    },
}
