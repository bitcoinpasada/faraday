use core::marker::PhantomData;

use faraday_kernel::FileId;
use faraday_text::Text;

use crate::Why;

/// What `present` works out for the screen (04 §2): the page before a transaction is chosen, or
/// the transaction taken apart. Drawing reads it and works nothing out.
pub enum Model<'s> {
    Landing(Landing<'s>),
    Result(Box<Result>),
}

/// The words the landing draws (the page names no string).
pub struct LandingWords {
    pub heading: &'static str,
    pub choose: &'static str,
    pub none_waiting: &'static str,
    pub type_it: &'static str,
    pub scan: &'static str,
    pub field: &'static str,
    pub next: &'static str,
    pub clear: &'static str,
}

/// No transaction chosen: the held files to choose from, the ways in, and Type it's field when
/// it is open.
pub struct Landing<'s> {
    pub words: LandingWords,
    /// The transactions held in Files, by name.
    pub files: Vec<(FileId, Text)>,
    /// The field, when open: what is typed, and why the last Next read nothing.
    pub typed: Option<Typing<'s>>,
    /// The note under the field.
    pub why: Option<(Why, &'static str)>,
    pub(crate) held: PhantomData<&'s ()>,
}

/// Type it's field, open.
pub struct Typing<'s> {
    /// A mistyped secret, so shown as one.
    pub text: &'s str,
}

/// One row of the inputs or outputs.
pub struct Line {
    /// An outpoint or an address, whole.
    pub head: Text,
    /// What is under it.
    pub under: Text,
    pub amount: Option<Text>,
    /// An output that pays out of the loaded wallets is a warning; one back to a wallet is good.
    pub tone: Tone,
    /// The head is an address in groups of four: in the mono face, never cut.
    pub whole: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Ours,
    Away,
}

/// A transaction taken apart.
pub struct Result {
    pub words: ResultWords,
    pub source: Text,
    /// Label, value, whether the value is in the mono face.
    pub facts: Vec<(&'static str, Text, bool)>,
    pub inputs_heading: Text,
    pub inputs: Vec<Line>,
    pub outputs_heading: Text,
    pub outputs: Vec<Line>,
    /// The hex, when it is shown.
    pub hex: Option<Text>,
}

pub struct ResultWords {
    pub heading: &'static str,
    pub source_label: &'static str,
    pub back: &'static str,
    pub show_hex: &'static str,
    pub hide_hex: &'static str,
    pub hex_shown: bool,
}
