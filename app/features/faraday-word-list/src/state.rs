use faraday_kernel::AtLock;
use faraday_text::Text;

use crate::{LISTS, List};

/// The longest search: a BIP-39 word's 11 bits, and one more.
pub(crate) const FIND_MAX: usize = 12;

/// What the sheet keeps while it is open. The search and the mark are dropped when it closes, so
/// a word looked up is not reachable after the sheet is done.
#[derive(AtLock)]
pub struct State {
    /// The sheet is open.
    #[lock(public)]
    open: bool,
    /// The list on show, by its place in [`LISTS`].
    #[lock(public)]
    list: u8,
    /// The word marked, by its place in the list (from 0).
    #[lock(public)]
    mark: Option<u16>,
    /// What is typed in the search field.
    #[lock(public)]
    find: Text,
    /// The places of the words the search finds in the list on show, in order: every word while
    /// nothing is typed. Worked out at each change of the search or the list, so drawing only
    /// reads it.
    #[lock(public)]
    found: Vec<u16>,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            open: false,
            list: 0,
            mark: None,
            find: Text::default(),
            found: Vec::new(),
        }
    }

    /// The sheet is open.
    #[must_use]
    pub fn open(&self) -> bool {
        self.open
    }

    /// The list on show.
    #[must_use]
    pub fn list(&self) -> List {
        LISTS
            .get(usize::from(self.list))
            .copied()
            .unwrap_or(LISTS[0])
    }

    /// The list on show, by its place in [`LISTS`].
    #[must_use]
    pub fn place(&self) -> u8 {
        self.list
    }

    /// The word marked, by its place in the list (from 0).
    #[must_use]
    pub fn mark(&self) -> Option<usize> {
        self.mark.map(usize::from)
    }

    /// What is typed in the search field.
    #[must_use]
    pub fn find(&self) -> &str {
        self.find.as_str()
    }

    /// What is typed in the search field, as the text it is.
    #[must_use]
    pub fn find_text(&self) -> &Text {
        &self.find
    }

    /// The places of the words the search finds, in order.
    #[must_use]
    pub fn found(&self) -> &[u16] {
        &self.found
    }

    /// Opens on list `k` with `mark` marked: the search empty, every word listed. False for a
    /// list that is not one of [`LISTS`].
    pub(crate) fn open_on(&mut self, k: u8, mark: Option<u16>) -> bool {
        let Some(list) = LISTS.get(usize::from(k)) else {
            return false;
        };
        self.open = true;
        self.list = k;
        self.mark = mark.filter(|m| usize::from(*m) < list.words().len());
        self.find = Text::default();
        self.found = every(*list);
        true
    }

    /// Shows list `k`: nothing marked, nothing searched. False where it is on show already or is
    /// no list.
    pub(crate) fn show_list(&mut self, k: u8) -> bool {
        let Some(list) = LISTS.get(usize::from(k)) else {
            return false;
        };
        if !self.open || self.list == k {
            return false;
        }
        self.list = k;
        self.mark = None;
        self.find = Text::default();
        self.found = every(*list);
        true
    }

    /// Marks the word at `i` of the list on show.
    pub(crate) fn mark_at(&mut self, i: u16) {
        if self.open && usize::from(i) < self.list().words().len() {
            self.mark = Some(i);
        }
    }

    /// Puts a character into the search, as the sheet takes it. False where it is not one.
    pub(crate) fn type_char(&mut self, c: char) -> bool {
        if !self.open
            || !c.is_ascii_alphanumeric()
            || self.find.as_str().chars().count() >= FIND_MAX
        {
            return false;
        }
        self.find.push(c.to_ascii_lowercase());
        self.find_mark();
        true
    }

    /// Takes the search's last character back. False where it is empty.
    pub(crate) fn erase(&mut self) -> bool {
        if !self.open || self.find.as_str().is_empty() {
            return false;
        }
        self.find.pop();
        self.find_mark();
        true
    }

    /// Closes the sheet and forgets the word marked and what was searched.
    pub(crate) fn close(&mut self) {
        *self = State::new();
    }

    /// The words what is typed finds, worked out again, the first of them marked. A pass over
    /// the list.
    fn find_mark(&mut self) {
        let (list, find) = (self.list(), self.find.as_str());
        self.found = (0..list.words().len())
            .filter(|&i| list.found_by(i, find))
            .map(|i| i as u16)
            .collect();
        if self.find.as_str().is_empty() {
            return;
        }
        if let Some(&i) = self.found.first() {
            self.mark = Some(i);
        }
    }
}

/// Every word of `list`, by its place.
fn every(list: List) -> Vec<u16> {
    (0..list.words().len()).map(|i| i as u16).collect()
}
