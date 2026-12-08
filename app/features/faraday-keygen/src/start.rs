//! The choices on New key's Start card (`main`'s `keygen::start`, `docs/FLOWS.md`).

use faraday_forms::{Form, Typing};
use faraday_kernel::Public;

/// The choices on the Start card: a form made here, a form typed, or a SeedQR scanned. What a
/// form is lives in the registry (`faraday-forms`).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Start {
    /// Make a new key from randomness in a form (`Form::made_here`): BIP-39 words, SLIP-39
    /// shares, or codex32 shares by hand.
    Make(Form),
    /// Type a key already held in a form; Krux code is read, not typed.
    Type(Form),
    /// Scan a SeedQR.
    Scan,
}

/// Added to a form's code in a typed choice's press number.
const TYPED: u8 = 0x40;
/// Scan's press number.
const SCAN: u8 = 0x80;

impl Start {
    /// The press's number for it: a form's code in the registry (`Form::code`) for making it,
    /// that and [`TYPED`] for typing it, and [`SCAN`] for Scan.
    pub fn index(self) -> u8 {
        match self {
            Start::Make(f) => f.code(),
            Start::Type(f) => TYPED | f.code(),
            Start::Scan => SCAN,
        }
    }

    /// The choice a press's number names: none for a number that names none.
    pub fn at(index: u8) -> Option<Start> {
        match index {
            SCAN => Some(Start::Scan),
            i if i & TYPED != 0 => Form::from_code(i & !TYPED).map(Start::Type),
            i => Form::from_code(i)
                .filter(|f| f.made_here())
                .map(Start::Make),
        }
    }

    /// Where the card lists it (`docs/FLOWS.md`, `main`'s order): making words and codex32
    /// shares, typing words, Scan, Krux code and codex32 shares first; then every other.
    pub fn rank(self) -> u8 {
        match self {
            Start::Make(Form::Words) => 0,
            Start::Make(Form::Codex32) => 1,
            Start::Type(Form::Words) => 2,
            Start::Scan => 3,
            Start::Type(Form::Krux) => 4,
            Start::Type(Form::Codex32) => 5,
            Start::Make(_) => 6,
            Start::Type(_) => 7,
        }
    }

    /// Listed under Other forms, closed at first: every choice not shown first.
    pub fn other(self) -> bool {
        self.rank() > 5
    }

    /// The key is made here from randomness.
    pub fn makes(self) -> bool {
        match self {
            Start::Make(f) => f.made_here(),
            Start::Type(_) | Start::Scan => false,
        }
    }

    /// The form typed on the Words card, for a key typed: none for a form that is not typed.
    pub fn form(self) -> Option<Form> {
        match self {
            Start::Type(f) => match f.typing() {
                Typing::NotTyped | Typing::OneLine => None,
                Typing::Words
                | Typing::ShareWords
                | Typing::Codex32
                | Typing::PartWords
                | Typing::ElectrumWords => Some(f),
            },
            Start::Make(_) | Start::Scan => None,
        }
    }
}
