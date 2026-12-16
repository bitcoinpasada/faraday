//! The word grid as every screen that holds the word-grid part draws it: the count chips, the
//! words in their places, the word being typed and what it can still become, and the route that
//! raises the list's own keyboard with its dead keys dimmed (04 §12.6.7, K20). A screen declares
//! the presses; it never builds a cell, a pill or the route itself.

use faraday_organisms::content::Block;
use faraday_organisms::keyboard::{KeyboardKind, key_bit};
use faraday_organisms::{
    ButtonModel, KeyFn, KeyKind, Layout, Offered, Pill, Place, Places, Shown, Style, Tone,
    WordCell, WordGridModel,
};
use faraday_port::values::Typed;
use faraday_text::Text;
use faraday_word_grid::{Board, Read};

/// What a screen declares of its word grid: how a press on each part of it is its own press.
pub struct Grid<'g, A> {
    /// The count chip's words, with `{}` for the count.
    pub count_label: &'static str,
    /// The line over the cells saying how many words are in (`{}` for the count); `None` where
    /// the screen has its own.
    pub heading: Option<&'static str>,
    /// A count chip pressed, as the screen offers it (the gate's answer).
    pub count: &'g dyn Fn(u8) -> Offered<A>,
    /// A key typed on the grid's field, from the hardware keyboard or the drawn one.
    pub key: fn(Typed) -> A,
    /// A candidate pressed.
    pub pick: fn(u8) -> A,
    /// A press on a cell that places the caret, with the characters of the words before it (a
    /// keyed list's cell: its place).
    pub place: fn(usize) -> A,
    /// The cells' own press, which focuses the field.
    pub field: Offered<A>,
    /// The grid is drawn focused, its caret shown; off, it is pressed to take the keys and draws
    /// no caret until then.
    pub focused: bool,
    /// The product is online (`view.mode.online`): the caution against a real seed stands under
    /// the cells.
    pub online: bool,
}

/// The keyboard of a list, as the kit names it.
fn keyboard_of(board: Board) -> (KeyboardKind, KeyKind) {
    match board {
        Board::Latin => (KeyboardKind::Bip39, KeyKind::Words),
        Board::Kana => (KeyboardKind::Kana, KeyKind::Kana),
        Board::Jamo => (KeyboardKind::Jamo, KeyKind::Jamo),
        Board::Pinyin => (KeyboardKind::Pinyin, KeyKind::Pinyin),
        Board::Zhuyin => (KeyboardKind::Zhuyin, KeyKind::Zhuyin),
    }
}

/// The word grid of `read`, drawn as blocks: the count chips, the cells, and the candidates (a
/// line on the computer's letters, a pill each on a list's keyboard).
pub fn word_grid<'s, A: faraday_organisms::Pressed>(
    read: &Read<'s>,
    g: &Grid<'_, A>,
) -> Vec<Block<'s, A>> {
    let language = read.language();
    let mut blocks = Vec::new();
    let counts = read
        .counts()
        .iter()
        .map(|&n| ButtonModel {
            label: Shown::made(Text::fill(g.count_label, &[&Text::num(u64::from(n))])),
            style: Style::Tonal,
            offered: (g.count)(n),
            chosen: read.chosen() == usize::from(n),
            icon: None,
        })
        .collect();
    blocks.push(Block::Buttons(counts));
    let mut cells: Vec<WordCell<'s>> = Vec::new();
    let mut candidates: Vec<u16> = Vec::new();
    let mut none_match = false;
    // Tab finishes the word being typed where its letters can become only one (the grid's
    // `completion`); otherwise Tab is the focus walk's.
    let mut tab_finishes = false;
    let current;
    let layout;
    if let Some(keys) = read.keys() {
        // A list with a keyboard of its own: the words taken are cells, the keys typed for the next
        // one are not shown (they would be a secret held as made text), and the words they can
        // become are the pills.
        layout = Layout::Keyed;
        cells.extend(keys.committed_indices().enumerate().map(|(i, w)| WordCell {
            word: Shown::secret(language.word(w)),
            tone: Tone::Taken,
            caret: None,
            places: Places::End { index: i },
        }));
        current = cells.len();
        cells.push(WordCell {
            word: Shown::plain(""),
            tone: Tone::Typing,
            caret: g.focused.then_some(0),
            places: Places::End { index: current },
        });
        candidates.extend(keys.candidates());
    } else {
        // The words typed: each is a cell, one the list does not hold in the wrong tone; the caret
        // is in the word it is in, else at the end of the one being typed.
        layout = Layout::Typed;
        let text = read.typed();
        let at = read.at();
        let mut parts = text.split(' ');
        let last = parts.next_back().unwrap_or("");
        let mut first = 0;
        for word in parts {
            let len = word.chars().count();
            if len > 0 {
                let tone = if faraday_word_grid::typed_index(language, word).is_some() {
                    Tone::Taken
                } else {
                    Tone::Wrong
                };
                cells.push(WordCell {
                    word: Shown::secret(word),
                    tone,
                    caret: at
                        .filter(|a| (first..=first + len).contains(a))
                        .map(|a| a - first),
                    places: Places::Chars { first },
                });
            }
            first += len + 1;
        }
        current = cells.len();
        candidates.extend(
            faraday_word_grid::typed_candidates(language, last)
                .into_iter()
                .take(faraday_word_grid::MAX_CANDIDATES),
        );
        none_match = !last.is_empty() && candidates.is_empty();
        tab_finishes = at.is_none() && !last.is_empty() && candidates.len() == 1;
        let len = last.chars().count();
        cells.push(WordCell {
            word: Shown::secret(last),
            tone: if none_match {
                Tone::Wrong
            } else {
                Tone::Typing
            },
            caret: match at {
                None => Some(len),
                Some(a) => (first..=first + len).contains(&a).then(|| a - first),
            }
            .filter(|_| g.focused),
            places: Places::Chars { first },
        });
    }
    if let Some(heading) = g.heading {
        blocks.push(Block::Heading(Shown::made(Text::fill(
            heading,
            &[&Text::num(read.filled() as u64)],
        ))));
    }
    let line = if read.keys().is_none() && !candidates.is_empty() {
        Text::joined(
            &candidates
                .iter()
                .map(|&w| language.word(w))
                .collect::<Vec<_>>(),
            " ",
        )
    } else {
        Text::new()
    };
    // The keys of the list's keyboard that lead to a word; the screen template dims the rest.
    let place = g.place;
    let (keyboard, kind) = keyboard_of(read.board());
    let mask = read
        .live()
        .keys()
        .iter()
        .fold(0u64, |m, &c| m | key_bit(keyboard, c));
    blocks.push(Block::Words(WordGridModel::Cells {
        layout,
        boxes: read.boxes(),
        cells,
        current,
        offered: g.field.clone(),
        never: Shown::plain(if g.online {
            faraday_strings::EN.never_real_seed
        } else {
            ""
        }),
        candidates: Shown::made(line),
        none_match,
        keys: KeyFn::new(faraday_organisms::Typing::Private, g.key)
            .of(kind)
            .tab(tab_finishes)
            .live(mask)
            .placed(move |p: Place| place(p.to)),
    }));
    if read.keys().is_some() {
        let words = candidates
            .iter()
            .enumerate()
            .map(|(n, &w)| Pill {
                word: Shown::secret(language.word(w)),
                press: (g.pick)(n.min(usize::from(u8::MAX)) as u8),
            })
            .collect::<Vec<_>>();
        blocks.push(Block::Words(WordGridModel::Pills {
            line: Shown::plain(""),
            hint: Shown::plain(""),
            words,
        }));
    }
    blocks
}
