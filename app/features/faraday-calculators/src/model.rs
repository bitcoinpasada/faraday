use faraday_kernel::FileId;
use faraday_organisms::FieldEdit;
use faraday_text::Text;

use crate::{Card, Press, Tool};

/// One button: its words, what it sends and whether it is the one chosen.
pub struct Choice {
    pub label: Text,
    pub press: Press,
    pub chosen: bool,
}

/// One line of a result: what it names and its value. A key used twice is a warning line.
pub struct Line {
    pub label: Text,
    pub value: Text,
    pub mono: bool,
    pub warn: bool,
}

/// The field: the window of the text round the caret, and the caret and the selection in it.
pub struct Typing<'s> {
    pub text: &'s str,
    pub edit: FieldEdit,
    pub label: &'static str,
}

/// What `present` works out for the screen (04 §2).
pub struct Model<'s> {
    pub tool: Tool,
    pub card: Card,
    /// The calculators, one button each.
    pub tools: Vec<Choice>,
    /// How the field is read, the unit it is typed in or what a policy is wrapped in.
    pub modes: Vec<Choice>,
    /// Units: one tab per amount, and whether another can be added or the shown one removed.
    pub amounts: Vec<Choice>,
    pub can_add: bool,
    pub remove: Option<Press>,
    pub field: Typing<'s>,
    /// Scan, and the held files that can go in.
    pub scan: bool,
    pub files: Vec<(FileId, Text)>,
    /// The keys of a key file of several, one row each.
    pub file_keys: Vec<(u8, Text)>,
    /// The Input and Result cards, where the calculator has them.
    pub cards: Vec<Choice>,
    pub lines: Vec<Line>,
    /// The line in place of rows: a refusal.
    pub note: Option<Text>,
    /// Take to Wallets, where it is offered.
    pub take: Option<Press>,
    pub words: Words,
}

/// The words the page draws around the rest.
pub struct Words {
    pub clear: &'static str,
    pub scan: &'static str,
    pub from_files: &'static str,
    pub add_amount: &'static str,
    pub remove_amount: &'static str,
    pub take: &'static str,
    pub calculators: &'static str,
}
