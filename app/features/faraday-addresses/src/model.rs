use faraday_kernel::FileId;
use faraday_organisms::FieldEdit;
use faraday_text::Text;

/// What `present` works out for the screen (04 §2): Check an address, drawn from what it holds.
/// Drawing reads it and works nothing out.
pub struct Model<'s> {
    /// The words typed or loaded.
    pub words: Words,
    /// What is typed, as far as is drawn; a mistyped secret, so shown as one.
    pub typed: &'s str,
    /// The caret and the selection in `typed`.
    pub edit: FieldEdit,
    /// Why the last text was not checked, under the field.
    pub error: Option<Text>,
    /// The text files waiting in Files, to choose from while the field is empty.
    pub files: Vec<(FileId, Text)>,
    /// Whether the field is empty and nothing is shown of a check.
    pub empty: bool,
    /// Whether the clipboard holds something to paste.
    pub can_paste: bool,
    /// Whether the address was not searched for want of a key and a wallet.
    pub load_first: bool,
    /// The addresses of a file that held several, when no row is open.
    pub list: Option<List>,
    /// The result card, when an address was searched.
    pub card: Option<Card>,
    /// Whether a row of a list is open: Back to the list is offered.
    pub row_open: bool,
}

/// The page's own words (the page names no string).
pub struct Words {
    pub title: &'static str,
    pub field: &'static str,
    pub no_address: &'static str,
    pub choose_file: &'static str,
    pub from_file: &'static str,
    pub scan: &'static str,
    pub paste: &'static str,
    pub load_first: &'static str,
    pub another: &'static str,
    pub back: &'static str,
    pub stop: &'static str,
}

/// A file's addresses, counted, each a row.
pub struct List {
    pub count: Text,
    pub rows: Vec<ListRow>,
}

pub struct ListRow {
    pub address: Text,
    /// The answer in a line: found where, or not found, or why it is refused.
    pub line: Text,
    /// Whether its answer can be opened.
    pub opens: bool,
}

/// What the card says of an address.
pub struct Card {
    pub found: bool,
    pub head: Text,
    pub facts: Vec<Fact>,
    /// The longer looks offered (the press's place, the words), or a look under way to stop.
    pub looks: Vec<(u8, Text)>,
    pub stoppable: bool,
    /// The way over from a find: open its wallet, or make a wallet of its account.
    pub ways: Vec<(crate::Way, &'static str)>,
}

/// One fact: a label over the lines of its value.
pub struct Fact {
    pub label: &'static str,
    pub lines: Vec<Text>,
    pub mono: bool,
    /// The value is an address, drawn whole by the address block in groups of four.
    pub address: bool,
}
