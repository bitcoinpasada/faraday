use faraday_kernel::FileId;
use faraday_organisms::FieldEdit;
use faraday_text::Text;

use crate::{Card, Press, Tool};

/// One button: its words, what it sends and whether it is the one chosen.
pub struct Choice {
    /// The button's words.
    pub label: Text,
    /// What pressing the button sends.
    pub press: Press,
    /// Whether this is the chosen button.
    pub chosen: bool,
}

/// One line of a result: what it names and its value. A key used twice is a warning line.
pub struct Line {
    /// What the line names.
    pub label: Text,
    /// The line's value.
    pub value: Text,
    /// Whether the value is drawn in the monospace face.
    pub mono: bool,
    /// Whether the line is drawn as a warning.
    pub warn: bool,
}

/// The field: the window of the text round the caret, and the caret and the selection in it.
pub struct Typing<'s> {
    /// The window of the field's text.
    pub text: &'s str,
    /// The caret and the selection in the window.
    pub edit: FieldEdit,
    /// The field's label.
    pub label: &'static str,
}

/// What `present` works out for the screen (04 §2).
pub struct Model<'s> {
    /// The calculator shown.
    pub tool: Tool,
    /// The card of the calculator shown.
    pub card: Card,
    /// The calculators, one button each.
    pub tools: Vec<Choice>,
    /// How the field is read, the unit it is typed in or what a policy is wrapped in.
    pub modes: Vec<Choice>,
    /// Units: one tab per amount, and whether another can be added or the shown one removed.
    pub amounts: Vec<Choice>,
    /// Whether another amount can be added.
    pub can_add: bool,
    /// The press that removes the shown amount, where one can be removed.
    pub remove: Option<Press>,
    /// The field being typed in.
    pub field: Typing<'s>,
    /// Scan, and the held files that can go in.
    pub scan: bool,
    /// The held files that can go in, each with its name.
    pub files: Vec<(FileId, Text)>,
    /// The keys of a key file of several, one row each.
    pub file_keys: Vec<(u8, Text)>,
    /// The Input and Result cards, where the calculator has them.
    pub cards: Vec<Choice>,
    /// The rows of the result.
    pub lines: Vec<Line>,
    /// The line in place of rows: a refusal.
    pub note: Option<Text>,
    /// Take to Wallets, where it is offered.
    pub take: Option<Press>,
    /// The words drawn around the rest.
    pub words: Words,
}

/// The words the page draws around the rest.
pub struct Words {
    /// The label of Clear.
    pub clear: &'static str,
    /// The label of Scan.
    pub scan: &'static str,
    /// The label of the held-files entry.
    pub from_files: &'static str,
    /// The label of adding an amount.
    pub add_amount: &'static str,
    /// The label of removing an amount.
    pub remove_amount: &'static str,
    /// The label of Take.
    pub take: &'static str,
    /// The label of the calculators' list.
    pub calculators: &'static str,
}
