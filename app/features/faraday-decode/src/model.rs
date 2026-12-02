use core::marker::PhantomData;

use faraday_kernel::FileId;
use faraday_text::Text;

use crate::Why;

/// What `present` works out for the screen (04 §2): the page before a transaction is chosen, or
/// the transaction taken apart. Drawing reads it and works nothing out.
pub enum Model<'s> {
    /// The landing, before a transaction is chosen.
    Landing(Box<Landing<'s>>),
    /// A transaction taken apart.
    Apart(Box<Apart<'s>>),
}

/// The words the landing draws (the page names no string).
pub struct LandingWords {
    /// The page's heading.
    pub heading: &'static str,
    /// The prompt to choose a held transaction.
    pub choose: &'static str,
    /// The line shown when no transaction waits.
    pub none_waiting: &'static str,
    /// The label of the Type it way in.
    pub type_it: &'static str,
    /// The label of the Scan way in.
    pub scan: &'static str,
    /// The label of the typing field.
    pub field: &'static str,
    /// The label of the Next action.
    pub next: &'static str,
    /// The label of the Clear action.
    pub clear: &'static str,
}

/// No transaction chosen: the held files to choose from, the ways in, and Type it's field when
/// it is open.
pub struct Landing<'s> {
    /// The words the landing draws.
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
    /// What is typed, as far as is drawn: the characters round the caret, the whole text when it
    /// is short, worked out by the field's part when it changed. A mistyped secret, so shown as
    /// one.
    pub text: &'s str,
    /// The caret and the selection in `text`, and where it starts in the whole.
    pub edit: faraday_organisms::FieldEdit,
}

/// One row of the inputs or outputs.
pub struct Row {
    /// An outpoint or an address, whole.
    pub head: Text,
    /// What is under it.
    pub under: Text,
    /// The amount, when the row has one.
    pub amount: Option<Text>,
    /// An output's "whose" line under its row: a payment away from the loaded wallets is a
    /// warning, one back to a wallet is good (`Tone`); none for an input.
    pub whose: Option<(Text, Tone)>,
    /// The head is an address in groups of four: in the mono face, never cut.
    pub whole: bool,
}

/// Whose a payment is, as its row shows it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// A payment back to a wallet held here.
    Ours,
    /// A payment away from the wallets held here.
    Away,
}

/// A transaction taken apart.
pub struct Apart<'s> {
    /// The words the result draws.
    pub words: ResultWords,
    /// Where the transaction came from.
    pub source: Text,
    /// Label, value, whether the value is in the mono face.
    pub facts: Vec<(&'static str, Text, bool)>,
    /// The heading over the inputs.
    pub inputs_heading: Text,
    /// The input rows.
    pub inputs: Vec<Row>,
    /// The heading over the outputs.
    pub outputs_heading: Text,
    /// The output rows.
    pub outputs: Vec<Row>,
    /// The hex, when it is shown: worked out when the transaction was decoded.
    pub hex: Option<&'s Text>,
}

/// The words the result draws (the page names no string).
pub struct ResultWords {
    /// The result's heading.
    pub heading: &'static str,
    /// The label of the source line.
    pub source_label: &'static str,
    /// The label of the Back action.
    pub back: &'static str,
    /// The label of the action to decode another transaction.
    pub another: &'static str,
    /// The label of the action that shows the hex.
    pub show_hex: &'static str,
    /// The label of the action that hides the hex.
    pub hide_hex: &'static str,
    /// Whether the hex is shown.
    pub hex_shown: bool,
}
