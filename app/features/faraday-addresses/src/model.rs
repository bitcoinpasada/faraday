use faraday_text::Text;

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
