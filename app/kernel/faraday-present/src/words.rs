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
use faraday_word_grid::{Board, Fault, Read};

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
    /// A press on a cell that places the caret, with the characters of the words before it (on a
    /// keyed list, the cell and the key of it: [`faraday_word_grid::STRIDE`]).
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

/// What a refusal of the words typed says, naming the box: every screen that takes the words says
/// it.
#[must_use]
pub fn word_fault(fault: Fault) -> Text {
    let s = &faraday_strings::EN;
    match fault {
        Fault::NotInList { at, language } => Text::fill(
            s.forms_word_not_in_list,
            &[
                &Text::num(u64::from(at)),
                &Text::of(
                    faraday_word_grid::LANGUAGES
                        .get(usize::from(language))
                        .map_or("", |l| l.name()),
                ),
            ],
        ),
        Fault::Empty { at } => Text::fill(s.forms_word_box_empty, &[&Text::num(u64::from(at))]),
    }
}

/// The word grid of `read`, drawn as blocks: the count chips, and the cells with the words the one
/// being typed can become, a pill each, whichever keyboard its list is typed on.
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
    let candidates = read.candidates();
    // Tab finishes the word being typed where its letters can become only one (the grid's
    // `completion`); otherwise Tab is the focus walk's.
    let mut tab_finishes = false;
    let current;
    let layout;
    // Where a press on a box with no word puts the caret: at the end of what is typed.
    let end;
    // A word taken: as it is, or as bullets where the words are typed back against a copy.
    let taken = |word: &'s str| match read.masked() {
        true => Shown::plain(faraday_strings::EN.read_text_masked),
        false => Shown::secret(word),
    };
    if let Some(keys) = read.keys() {
        // A list with a keyboard of its own: the words taken are cells, the next one's keys stand
        // in its cell, and the words they can become are the pills. A word open for an edit stands
        // in its cell with its keys, the words held after it in theirs (`main`'s `keyed_cells`).
        layout = Layout::Keyed;
        end = read.boxes() * faraday_word_grid::STRIDE;
        let last = |cell: usize| Places::End {
            index: (cell + 1) * faraday_word_grid::STRIDE - 1,
        };
        let whole = |cell: usize, w: u16| WordCell {
            word: taken(language.word(w)),
            tone: Tone::Taken,
            caret: None,
            places: last(cell),
        };
        cells.extend(
            keys.committed_indices()
                .enumerate()
                .map(|(i, w)| whole(i, w)),
        );
        current = cells.len();
        cells.push(WordCell {
            word: if keys.is_open() {
                taken(keys.prefix_text())
            } else {
                Shown::secret(keys.prefix_text())
            },
            tone: Tone::Typing,
            caret: g
                .focused
                .then(|| read.keyed_at().unwrap_or(keys.prefix().len())),
            places: Places::Chars {
                first: current * faraday_word_grid::STRIDE,
            },
        });
        let after = current + 1;
        cells.extend(
            keys.held_indices()
                .enumerate()
                .map(|(i, w)| whole(after + i, w)),
        );
        if !keys.held_text().is_empty() {
            cells.push(WordCell {
                word: Shown::secret(keys.held_text()),
                tone: Tone::Typing,
                caret: None,
                places: last(cells.len()),
            });
        }
    } else {
        // The words typed: each is a cell, one the list does not hold in the wrong tone; the caret
        // is in the word it is in, else at the end of the one being typed.
        layout = Layout::Typed;
        let text = read.typed();
        end = text.chars().count();
        let at = read.at();
        let mut parts = text.split(' ');
        let last = parts.next_back().unwrap_or("");
        let mut first = 0;
        // The cell typing goes to: the caret's, else the one after the words typed.
        let mut inside = None;
        for word in parts {
            let len = word.chars().count();
            if len == 0 {
                // A word emptied keeps its box, so the words after it keep their numbers.
                let here = at == Some(first);
                if here {
                    inside = Some(cells.len());
                }
                cells.push(WordCell {
                    word: Shown::plain(""),
                    tone: Tone::Typing,
                    caret: (here && g.focused).then_some(0),
                    places: Places::Chars { first },
                });
            } else {
                let tone = if faraday_word_grid::typed_index(language, word).is_some() {
                    Tone::Taken
                } else {
                    Tone::Wrong
                };
                let caret = at.filter(|a| (first..=first + len).contains(a));
                if caret.is_some() {
                    inside = Some(cells.len());
                }
                // Bullets have no places between the word's letters: the caret is at their end.
                let (caret, places) = if read.masked() {
                    let end = Places::End { index: first + len };
                    (caret.map(|_| usize::MAX), end)
                } else {
                    (caret.map(|a| a - first), Places::Chars { first })
                };
                let caret = caret.filter(|_| g.focused);
                cells.push(WordCell {
                    word: taken(word),
                    tone,
                    caret,
                    places,
                });
            }
            first += len + 1;
        }
        current = inside.unwrap_or(cells.len());
        let none_match =
            !last.is_empty() && faraday_word_grid::typed_candidates(language, last).is_empty();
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
    // Each pill's press names its place among the candidates, which is what `Msg::Pick` takes.
    let pills = candidates
        .iter()
        .enumerate()
        .map(|(n, &w)| Pill {
            word: Shown::secret(language.word(w)),
            press: (g.pick)(n.min(usize::from(u8::MAX)) as u8),
        })
        .collect();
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
        end,
        offered: g.field.clone(),
        never: Shown::plain(if g.online {
            faraday_strings::EN.never_real_seed
        } else {
            ""
        }),
        head: Shown::made(Text::fill(
            faraday_strings::EN.compact_word,
            &[&Text::num(current as u64 + 1)],
        )),
        pills,
        keys: KeyFn::new(faraday_organisms::Typing::Private, g.key)
            .of(kind)
            .tab(tab_finishes)
            .live(mask)
            .placed(move |p: Place| place(p.to)),
    }));
    blocks
}
