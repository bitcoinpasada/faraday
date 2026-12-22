//! A list's words typed on its own on-screen keyboard: kana, jamo, pinyin and 注音, and the Latin
//! keyboard on a small panel (`main`'s `word_entry::WordEntry`). The keys a word allows, the words
//! a prefix can still become, the readings of the two Chinese lists and their tones, and BIP-39's
//! last-word filter.
//!
//! Everything secret is inline and fixed-size: word indices are `u16` and the prefix is a fixed
//! array of keys. Nothing here names the kit: the keys that are live are given as characters
//! ([`Live`]), which the feature's `present` maps to the keyboard's own mask.

use faraday_bip::bip39::{self, Language, Script, Typed};
use faraday_bip::kana;
use faraday_bip::slip39;
use zeroize::Zeroize;

use crate::board::Board;

/// Words the entry holds at once: a SLIP-39 share's 33, which is more than BIP-39's 24.
pub const ENTRY_WORDS: usize = slip39::MAX_WORDS;

/// Most candidates the strip lists on a spelled list, whose cell is as wide as the widest word it
/// can hold.
pub const MAX_CANDIDATES: usize = 8;

/// Most it lists on a list whose words are one character: two rows of ten at the keyboard's key
/// pitch, which is the largest tone group either Chinese list has.
pub const MAX_CANDIDATES_HANZI: usize = 20;

/// The keys of the 注音 keyboard's five tones, in order: the same marks the keyboard draws.
const ZHUYIN_MARKS: [char; 5] = ['\u{02C9}', '\u{02CA}', '\u{02C7}', '\u{02CB}', '\u{02D9}'];

/// Bytes a syllable's spelling takes at most: sixteen keys, and a 注音 key is three bytes of UTF-8.
const SPELLING_BYTES: usize = bip39::MAX_TYPED * 3;

/// Most live keys a keyboard can have: the largest keyboard has fewer than this many keys.
const LIVE_MAX: usize = 96;

/// The keys that can be pressed now, as characters, inline: what `main` held as a bit mask over
/// the keyboard's keys. The feature's `present` maps each to its key.
#[derive(Clone, Copy)]
pub struct Live {
    keys: [char; LIVE_MAX],
    n: u8,
}

impl Live {
    const fn none() -> Live {
        Live {
            keys: ['\0'; LIVE_MAX],
            n: 0,
        }
    }

    fn add(&mut self, c: char) {
        if !self.contains(c) && usize::from(self.n) < LIVE_MAX {
            self.keys[usize::from(self.n)] = c;
            self.n += 1;
        }
    }

    /// The keys of `chars` live, those past the keyboard's most dropped.
    #[must_use]
    pub fn from_chars(chars: impl IntoIterator<Item = char>) -> Live {
        let mut live = Live::none();
        for c in chars {
            live.add(c);
        }
        live
    }

    /// Whether the key `c` can be pressed.
    pub fn contains(&self, c: char) -> bool {
        self.keys[..usize::from(self.n)].contains(&c)
    }

    /// Whether no key can.
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    /// The live keys.
    pub fn keys(&self) -> &[char] {
        &self.keys[..usize::from(self.n)]
    }

    fn wipe(&mut self) {
        self.keys.zeroize();
        self.n = 0;
    }
}

/// What the keys typed mean on a keyboard that looks a character up by its Mandarin reading: the
/// syllable's spelling in the list's script, and the tone once the tone key has been pressed. The
/// tone key is always the last one, so the split needs no state.
#[derive(Clone, Copy)]
struct Reading {
    buf: [u8; SPELLING_BYTES],
    len: usize,
    tone: Option<u8>,
}

impl Reading {
    fn of(board: Board, keys: &[char]) -> Self {
        let mut r = Reading {
            buf: [0; SPELLING_BYTES],
            len: 0,
            tone: None,
        };
        for (i, &c) in keys.iter().enumerate() {
            if i + 1 == keys.len()
                && let Some(tone) = tone_of(board, c)
            {
                r.tone = Some(tone);
                break;
            }
            let mut bytes = [0u8; 4];
            let encoded = c.encode_utf8(&mut bytes);
            if r.len + encoded.len() <= SPELLING_BYTES {
                r.buf[r.len..r.len + encoded.len()].copy_from_slice(encoded.as_bytes());
                r.len += encoded.len();
            }
        }
        r
    }

    fn spelling(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }

    fn wipe(&mut self) {
        self.buf.zeroize();
        self.len = 0;
        self.tone = None;
    }
}

/// The keys typed of a word as the text its cell draws, inline and wiped with the keys.
struct Drawn {
    buf: [u8; SPELLING_BYTES],
    len: usize,
}

impl Drawn {
    fn none() -> Self {
        Drawn {
            buf: [0; SPELLING_BYTES],
            len: 0,
        }
    }

    /// Takes these keys in place of what it held.
    fn take(&mut self, keys: &[char]) {
        self.wipe();
        for c in keys {
            let to = self.len + c.len_utf8();
            if let Some(room) = self.buf.get_mut(self.len..to) {
                let _ = c.encode_utf8(room);
                self.len = to;
            }
        }
    }

    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }

    fn wipe(&mut self) {
        self.buf.zeroize();
        self.len = 0;
    }
}

/// The tone a key stands for, or `None` for a key that spells.
fn tone_of(board: Board, c: char) -> Option<u8> {
    match board {
        Board::Pinyin => ('1'..='5').contains(&c).then(|| c as u8 - b'0'),
        Board::Zhuyin => ZHUYIN_MARKS
            .iter()
            .position(|&m| m == c)
            .map(|i| i as u8 + 1),
        _ => None,
    }
}

/// The key that gives `tone`: a digit on the pinyin keyboard, a mark on the 注音 one, ˉ included.
fn tone_key(board: Board, tone: u8) -> Option<char> {
    match board {
        Board::Pinyin if (1..=5).contains(&tone) => Some(char::from(b'0' + tone)),
        Board::Zhuyin if (1..=5).contains(&tone) => {
            ZHUYIN_MARKS.get(usize::from(tone) - 1).copied()
        }
        _ => None,
    }
}

/// A word entry over one BIP-39 list. See the module documentation.
pub struct WordEntry {
    count: u8,
    lang: Language,
    words: [u16; ENTRY_WORDS],
    committed: u8,
    prefix: Typed,
    /// Bitmask over the wordlist of valid final words, computed when the penultimate word is
    /// committed.
    allowed_last: Option<[u64; 32]>,
    /// A word taken earlier, opened again for an edit inside it (`docs/TEXT-CURSOR.md`): its list
    /// index, the words taken after it, held aside, and the keys typed of the word after them. Put
    /// back as they were once it is taken again; wiped with the rest.
    open: Option<u16>,
    held: [u16; ENTRY_WORDS],
    held_n: u8,
    held_prefix: Typed,
    /// The keys typed and those held, as their cells draw them, kept with `live`.
    drawn: Drawn,
    held_drawn: Drawn,
    /// The keys that can be pressed now, worked out after each change.
    live: Live,
}

impl Drop for WordEntry {
    fn drop(&mut self) {
        self.wipe();
    }
}

impl WordEntry {
    /// An empty entry of `count` words of `lang`: 12, 15, 18, 21 or 24. Any other count is 12.
    pub fn new(lang: Language, count: u8) -> Self {
        let mut e = WordEntry {
            count: if crate::COUNTS.contains(&count) {
                count
            } else {
                12
            },
            lang,
            words: [0; ENTRY_WORDS],
            committed: 0,
            prefix: Typed::new(),
            allowed_last: None,
            open: None,
            held: [0; ENTRY_WORDS],
            held_n: 0,
            held_prefix: Typed::new(),
            drawn: Drawn::none(),
            held_drawn: Drawn::none(),
            live: Live::none(),
        };
        e.refresh();
        e
    }

    /// Wipes the words, the keys and what is held aside; the count and the list stay.
    pub fn wipe(&mut self) {
        self.words.zeroize();
        self.committed = 0;
        self.prefix.clear();
        if let Some(mask) = &mut self.allowed_last {
            mask.zeroize();
        }
        self.allowed_last = None;
        self.open = None;
        self.held.zeroize();
        self.held_n = 0;
        self.held_prefix.clear();
        self.drawn.wipe();
        self.held_drawn.wipe();
        self.live.wipe();
    }

    /// The list the words are from.
    pub fn language(&self) -> Language {
        self.lang
    }

    /// The count the entry was made for.
    pub fn count(&self) -> u8 {
        self.count
    }

    /// The words taken after a word opened again for an edit, held aside: drawn after it in
    /// their cells.
    pub fn held_indices(&self) -> impl Iterator<Item = u16> + '_ {
        self.held[..usize::from(self.held_n)].iter().copied()
    }

    /// The keys typed of the word after the held ones, while a word is open for an edit, as its
    /// cell draws them: a secret.
    pub fn held_text(&self) -> &str {
        self.held_drawn.as_str()
    }

    /// Whether a word is on show that is not taken: letters typed that name none yet, or a word
    /// taken earlier and open for an edit.
    pub(crate) fn unfinished(&self) -> bool {
        self.is_open() || !self.prefix.is_empty()
    }

    /// Whether a word taken earlier is open for an edit.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Whether any word is taken or any key typed of one, among those held aside for an edit too:
    /// a typed secret.
    pub fn holds_any(&self) -> bool {
        self.committed > 0
            || self.held_n > 0
            || !self.prefix.is_empty()
            || !self.held_prefix.is_empty()
    }

    /// Number of committed words.
    pub fn committed(&self) -> usize {
        usize::from(self.committed)
    }

    /// The committed words' wordlist indices.
    pub fn committed_indices(&self) -> impl Iterator<Item = u16> + '_ {
        self.words[..self.committed()].iter().copied()
    }

    /// The keys typed so far for the current word.
    pub fn prefix(&self) -> &[char] {
        self.prefix.as_chars()
    }

    /// The same keys as the word's cell draws them: a secret.
    pub fn prefix_text(&self) -> &str {
        self.drawn.as_str()
    }

    /// The keyboard this entry's wordlist is typed on.
    pub fn board(&self) -> Board {
        Board::of(self.lang)
    }

    /// The keys that can be pressed now.
    pub fn live(&self) -> &Live {
        &self.live
    }

    /// Works the live keys out again, after anything that changed the words or the prefix.
    fn refresh(&mut self) {
        self.live = self.work_out_live();
        self.drawn.take(self.prefix.as_chars());
        self.held_drawn.take(self.held_prefix.as_chars());
    }

    /// Whether the current word is the last one.
    fn typing_last(&self) -> bool {
        self.committed + 1 == self.count
    }

    /// Whether `i` is a valid final word for the committed words.
    fn last_allowed(&self, i: u16) -> bool {
        match self.allowed_last {
            Some(mask) if self.typing_last() => mask[usize::from(i >> 6)] >> (i & 63) & 1 == 1,
            _ => true,
        }
    }

    /// Runs `f` over every word whose typed form starts with `prefix`, in list order, stopping
    /// when it returns `false`.
    fn each_typed(&self, prefix: &[char], mut f: impl FnMut(u16) -> bool) {
        for i in self.lang.candidates_typed(prefix) {
            if !f(i) {
                return;
            }
        }
    }

    /// Whether any word's typed form starts with `prefix`.
    fn any_typed(&self, prefix: &[char]) -> bool {
        let mut any = false;
        self.each_typed(prefix, |_| {
            any = true;
            false
        });
        any
    }

    /// Runs `f` over the words that match what has been typed, in list order, stopping when it
    /// returns `false`. One place decides which prefix search a wordlist uses: the key sequence
    /// for the eight spelled lists, the syllable and its tone for the two read ones.
    fn for_each_candidate(&self, mut f: impl FnMut(u16) -> bool) {
        let board = self.board();
        if board.reads() {
            let mut r = Reading::of(board, self.prefix.as_chars());
            let tone = r.tone;
            if board == Board::Pinyin {
                for i in self.lang.candidates_pinyin(r.spelling(), tone) {
                    if !f(i) {
                        break;
                    }
                }
            } else {
                for i in self.lang.candidates_zhuyin(r.spelling(), tone) {
                    if !f(i) {
                        break;
                    }
                }
            }
            r.wipe();
        } else {
            self.each_typed(self.prefix.as_chars(), f);
        }
    }

    /// Candidate indices, in list order, and how many were found: one more than the strip holds
    /// means more follow. Empty until a key is pressed, and on the two read lists until the tone
    /// completes the reading ([`awaiting_tone`](Self::awaiting_tone)). For the final word, only
    /// the words whose checksum bits fit are offered while any match the prefix; when none do,
    /// every matching word is offered so that a wrong earlier word still leads somewhere rather
    /// than to a dead end.
    fn candidate_page(&self) -> ([u16; MAX_CANDIDATES_HANZI + 1], usize) {
        let mut out = [0u16; MAX_CANDIDATES_HANZI + 1];
        // One more than the strip holds is what says more follow, so the search stops there.
        let cap = (self.capacity() + 1).min(out.len());
        let mut n = 0;
        if self.prefix.is_empty() || self.awaiting_tone() {
            return (out, 0);
        }
        let mut filtered = false;
        self.for_each_candidate(|i| {
            filtered = self.last_allowed(i);
            !filtered
        });
        self.for_each_candidate(|i| {
            if filtered && !self.last_allowed(i) {
                return true;
            }
            out[n] = i;
            n += 1;
            n < cap
        });
        (out, n)
    }

    /// Candidates the strip holds on this entry's list.
    pub fn capacity(&self) -> usize {
        if self.lang.max_display_chars() == 1 {
            MAX_CANDIDATES_HANZI
        } else {
            MAX_CANDIDATES
        }
    }

    /// Candidate indices the strip offers now.
    pub fn candidates(&self) -> impl Iterator<Item = u16> {
        let (buf, n) = self.candidate_page();
        buf.into_iter().take(n.min(self.capacity()))
    }

    /// Whether more candidates than the strip holds match.
    pub fn more(&self) -> bool {
        self.candidate_page().1 > self.capacity()
    }

    /// Whether one candidate is left, which the strip outlines.
    pub fn accepting(&self) -> bool {
        self.candidate_page().1 == 1
    }

    /// Whether a reading is being typed and its tone has not been pressed yet. A syllable without
    /// a tone leaves far too many characters to choose between, so the strip stays empty until
    /// the reading is complete, and an incomplete reading is not an error, so the screen says
    /// nothing either.
    pub fn awaiting_tone(&self) -> bool {
        let board = self.board();
        board.reads() && Reading::of(board, self.prefix.as_chars()).tone.is_none()
    }

    /// The keys some reading still allows: the character keys that extend the spelling, the tone
    /// keys that end it.
    fn reading_keys(&self, board: Board, spelling: &str, live: &mut Live) {
        for i in 0..faraday_bip::wordlists::WORDLIST_LEN as u16 {
            for (reading, tone) in self.lang.word_readings(i) {
                let Some(rest) = reading.strip_prefix(spelling) else {
                    continue;
                };
                match rest.chars().next() {
                    Some(c) => live.add(c),
                    None => {
                        if let Some(key) = tone_key(board, tone) {
                            live.add(key);
                        }
                    }
                }
            }
        }
    }

    /// The keys that would type the first reading of the word at `idx`, for the field a
    /// backspace re-opens.
    fn reading_typed(&self, idx: u16) -> Option<Typed> {
        let board = self.board();
        let (spelling, tone) = self.lang.word_readings(idx).next()?;
        let mut out = Typed::new();
        for c in spelling.chars() {
            out.push(c);
        }
        out.push(tone_key(board, tone.clamp(1, 5))?);
        Some(out)
    }

    /// The keys that type the word at `idx`, or its first reading's.
    fn keys_of(&self, idx: u16) -> Option<Typed> {
        self.lang.typed(idx).or_else(|| self.reading_typed(idx))
    }

    /// Whether some word of the list continues the prefix with `c`.
    fn continues_with(&self, c: char) -> bool {
        let n = self.prefix.len();
        let mut found = false;
        self.each_typed(self.prefix.as_chars(), |i| {
            found = self
                .lang
                .typed(i)
                .is_some_and(|t| t.as_chars().get(n) == Some(&c));
            !found
        });
        found
    }

    /// The prefix with the last kana swapped between its full-size and its small form, which is
    /// what the 小 key does.
    fn small_toggled(&self) -> Option<Typed> {
        let last = self.prefix.last()?;
        let other = kana::small(last).or_else(|| kana::large(last))?;
        let mut swapped = self.prefix.duplicate();
        swapped.set_last(other);
        Some(swapped)
    }

    /// Keys that extend the prefix towards some word of the list. The final word is not
    /// restricted here, for the reason given on [`candidates`](Self::candidates).
    ///
    /// A key is live when a candidate's next character is typed by it: on the kana keyboard a
    /// small kana lights its full-size key, since 小 is what makes it small, and the two voicing
    /// marks light ゛ and ゜. 小 itself is live when swapping the last kana for its other form
    /// leads somewhere.
    fn work_out_live(&self) -> Live {
        let board = self.board();
        let mut live = Live::none();
        if board.reads() {
            // A tone ends the syllable: nothing follows it but a backspace, or a tap on one of
            // the characters it left.
            let mut r = Reading::of(board, self.prefix.as_chars());
            if r.tone.is_none() {
                self.reading_keys(board, r.spelling(), &mut live);
            }
            r.wipe();
            return live;
        }
        let n = self.prefix.len();
        self.each_typed(self.prefix.as_chars(), |i| {
            if let Some(c) = self
                .lang
                .typed(i)
                .and_then(|t| t.as_chars().get(n).copied())
            {
                live.add(if board == Board::Kana {
                    kana::key_for(c)
                } else {
                    c
                });
            }
            true
        });
        if board == Board::Kana
            && let Some(swapped) = self.small_toggled()
            && self.any_typed(swapped.as_chars())
        {
            live.add(kana::SMALL_KEY);
        }
        live
    }

    /// Swaps the last kana typed for its small form, or back. False when there is nothing to
    /// swap or nothing follows from it.
    fn toggle_small(&mut self) -> bool {
        let Some(swapped) = self.small_toggled() else {
            return false;
        };
        if !self.any_typed(swapped.as_chars()) {
            return false;
        }
        self.prefix = swapped;
        self.refresh();
        true
    }

    /// Types one key. Ignored when no candidate word continues with it. Nothing a key does
    /// commits a word: a word is taken by a tap on its candidate.
    pub fn type_char(&mut self, c: char) -> bool {
        let board = self.board();
        let c = if matches!(board, Board::Latin | Board::Pinyin) {
            c.to_ascii_lowercase()
        } else {
            c
        };
        let typed = if board.reads() {
            if !self.live.contains(c) {
                return false;
            }
            c
        } else {
            if board == Board::Kana && c == kana::SMALL_KEY {
                return self.toggle_small();
            }
            // The two mark keys carry the standalone marks; a word carries the combining ones.
            let typed = match (board, c) {
                (Board::Kana, kana::DAKUTEN_KEY) => kana::DAKUTEN,
                (Board::Kana, kana::HANDAKUTEN_KEY) => kana::HANDAKUTEN,
                _ => c,
            };
            // A key of the keyboard stands if a candidate wants it; a character with no key of
            // its own (a small kana from a physical keyboard) stands if a candidate continues
            // with it.
            if !(self.live.contains(c) || self.continues_with(typed)) {
                return false;
            }
            typed
        };
        let pushed = self.prefix.push(typed);
        if pushed {
            self.refresh();
        }
        pushed
    }

    /// Deletes the last key typed. On an empty field it steps back to the previous word, which
    /// returns to the field for editing: the screen shows one word and nothing else, so the way
    /// back to the one before it is the backspace.
    pub fn backspace(&mut self) {
        if self.prefix.pop().is_some() {
            self.refresh();
            return;
        }
        // A word open for an edit stays where it is: the words after it are held for it.
        if self.committed == 0 || self.open.is_some() {
            return;
        }
        let previous = self.words[self.committed() - 1];
        self.uncommit();
        if let Some(typed) = self.keys_of(previous) {
            self.prefix = typed;
        }
        self.refresh();
    }

    /// Takes the `n`-th candidate.
    pub fn commit_candidate(&mut self, n: usize) -> bool {
        let Some(picked) = self.candidates().nth(n) else {
            return false;
        };
        self.commit(picked);
        true
    }

    /// Takes the list's word `index` as the next word, as a press on its pill does: for words
    /// pasted whole, each already checked against the list. Does nothing once the entry holds as
    /// many as it can.
    pub fn put(&mut self, index: u16) {
        self.commit(index);
    }

    /// Takes `index` as the next word; nothing where the entry holds as many as it can.
    fn commit(&mut self, index: u16) {
        let at = self.committed();
        let Some(place) = self.words.get_mut(at) else {
            return;
        };
        *place = index;
        self.committed += 1;
        self.prefix.clear();
        // The word open for an edit taken: what was held goes back after it, as it was.
        if self.open.take().is_some() {
            let n = usize::from(self.held_n);
            let at = self.committed();
            self.words[at..at + n].copy_from_slice(&self.held[..n]);
            self.committed += self.held_n;
            self.prefix = core::mem::take(&mut self.held_prefix);
            self.held.fill(0);
            self.held_n = 0;
            self.held_prefix.clear();
            self.allowed_last = None;
        }
        // The final-word filter is BIP-39's checksum.
        if self.committed + 1 == self.count {
            self.allowed_last = Some(last_word_mask(&self.words[..self.committed()]));
        }
        self.refresh();
    }

    fn uncommit(&mut self) {
        if self.committed > 0 {
            self.committed -= 1;
            self.words[self.committed()] = 0;
        }
        if self.committed + 1 < self.count {
            self.allowed_last = None;
        }
    }

    /// A key that moves the caret through the words or edits inside the one being typed
    /// (`docs/TEXT-CURSOR.md`): `at` is the caret in its keys, `None` at their end; `hide` keeps
    /// it at the end, the words drawn as bullets. Left and Right move a key, and past a word's
    /// edge open the word beside it; Home and End go to the first word and back to the end; a key
    /// typed, Backspace or Delete inside the keys edits them there. Returns the caret after, or
    /// `None` for a key this does not take: one at the end, typed as it always is.
    pub fn caret_key(
        &mut self,
        key: faraday_port::event::Key,
        at: Option<usize>,
        hide: bool,
    ) -> Option<Option<usize>> {
        use faraday_port::event::Key as K;
        let n = self.prefix.len();
        let off = if hide { n } else { at.map_or(n, |a| a.min(n)) };
        let start = |w: &Self| (!hide && !w.prefix.is_empty()).then_some(0);
        let caret = |w: &Self, i: usize| (i < w.prefix.len()).then_some(i);
        Some(match key {
            K::Left if off > 0 && !hide => Some(off - 1),
            K::Left => {
                let k = self.committed();
                if k > 0 && self.open_word(k - 1) {
                    None
                } else {
                    caret(self, off)
                }
            }
            K::Right if off < n && !hide => Some(off + 1),
            K::Right => {
                let k = self.committed();
                if self.is_open() && self.close_word() {
                    if k + 1 < self.committed() {
                        self.open_word(k + 1);
                    }
                    start(self)
                } else {
                    None
                }
            }
            K::Home => {
                if self.committed() > 0 {
                    self.open_word(0);
                }
                start(self)
            }
            K::End => {
                self.close_word();
                None
            }
            K::Backspace | K::Char(_) if off == n => return None,
            K::Backspace => {
                if off > 0 && self.edit_keys((off - 1, off), None) {
                    caret(self, off - 1)
                } else {
                    caret(self, off)
                }
            }
            K::Delete => {
                if off < n {
                    self.edit_keys((off, off + 1), None);
                }
                caret(self, off)
            }
            K::Char(c) if !c.is_control() => {
                let to = if self.edit_keys((off, off), Some(c)) {
                    off + 1
                } else {
                    off
                };
                caret(self, to)
            }
            _ => return None,
        })
    }

    /// A press on cell `cell` of the words, at key `off` of it (`STRIDE` or more for its end):
    /// the word there is opened for an edit, or the one being typed takes the caret. Returns the
    /// caret, as [`WordEntry::caret_key`] does.
    pub fn press_cell(&mut self, cell: usize, off: usize, hide: bool) -> Option<usize> {
        let k = self.committed();
        let held = usize::from(self.held_n);
        let open = match cell {
            c if c < k => self.open_word(c),
            c if c == k => true,
            c if c <= k + held && self.close_word() => self.open_word(c),
            _ => {
                self.close_word();
                false
            }
        };
        (open && !hide && off < self.prefix.len()).then_some(off)
    }

    /// Opens taken word `k` again for an edit inside it: its keys become the word being typed,
    /// the words after it and the keys typed after them held aside (`docs/TEXT-CURSOR.md`). A word
    /// already open is taken again first, and if it was changed and not taken, nothing moves.
    /// Returns whether `k` is open now.
    pub fn open_word(&mut self, k: usize) -> bool {
        if !self.close_word() || k >= self.committed() {
            return false;
        }
        let Some(keys) = self.keys_of(self.words[k]) else {
            return false;
        };
        let n = self.committed() - k - 1;
        let end = self.committed();
        self.held[..n].copy_from_slice(&self.words[k + 1..end]);
        self.held_n = n as u8;
        self.held_prefix = self.prefix.duplicate();
        self.open = Some(self.words[k]);
        while self.committed() > k {
            self.uncommit();
        }
        self.prefix = keys;
        self.refresh();
        true
    }

    /// The word open for an edit taken again where its keys are still its own, the held words put
    /// back after it. Returns whether no word is open now: one changed is left open, to be taken
    /// from its candidates.
    pub fn close_word(&mut self) -> bool {
        let Some(word) = self.open else {
            return true;
        };
        let own = self.keys_of(word);
        if own.is_some_and(|t| t.as_chars() == self.prefix.as_chars()) {
            self.commit(word);
        }
        self.open.is_none()
    }

    /// The keys of the word being typed, characters `lo` to `hi`, put in place of `insert`: taken
    /// only where some word of the list still starts so, as a key typed at the end is. Returns
    /// whether it was.
    pub fn edit_keys(&mut self, (lo, hi): (usize, usize), insert: Option<char>) -> bool {
        let board = self.board();
        let insert = insert.map(|c| {
            if matches!(board, Board::Latin | Board::Pinyin) {
                c.to_ascii_lowercase()
            } else {
                c
            }
        });
        let old = core::mem::take(&mut self.prefix);
        let chars = old.as_chars();
        let mut new = Typed::new();
        let hi = hi.min(chars.len());
        let fits = chars[..lo.min(hi)]
            .iter()
            .copied()
            .chain(insert)
            .chain(chars[hi..].iter().copied())
            .all(|c| new.push(c));
        self.prefix = new;
        self.refresh();
        let ok = fits
            && (self.prefix.is_empty() || self.candidate_page().1 > 0 || !self.live.is_empty());
        if !ok {
            self.prefix = old;
            self.refresh();
        }
        ok
    }

    /// Takes the word typed whole on the entry: the one its keys type, or the only one of the list
    /// they can be. Space, Tab, Enter and Add key end a word so on a physical keyboard, as a press
    /// on its pill does on the screen. The whole list counts, for the last word too: a word its
    /// checksum alone leaves is offered, never taken unasked, since where a word before it is
    /// wrong that checksum would make a key of the wrong ones.
    pub fn take_typed(&mut self) {
        if self.take_whole() {
            return;
        }
        if let Some(only) = self.only_word() {
            self.commit(only);
        }
    }

    /// Takes the word whose keys are those typed, all of them. Returns whether there was one.
    pub(crate) fn take_whole(&mut self) -> bool {
        if self.prefix.is_empty() {
            return false;
        }
        let mut whole = None;
        self.each_typed(self.prefix.as_chars(), |i| {
            if self
                .lang
                .typed(i)
                .is_some_and(|t| t.same_keys(&self.prefix))
            {
                whole = Some(i);
            }
            whole.is_none()
        });
        match whole {
            Some(i) => {
                self.commit(i);
                true
            }
            None => false,
        }
    }

    /// The one word of the whole list that starts as typed, on a read list once its tone is in.
    fn only_word(&self) -> Option<u16> {
        if self.prefix.is_empty() || self.awaiting_tone() {
            return None;
        }
        let (mut only, mut n) = (0u16, 0u8);
        self.for_each_candidate(|i| {
            only = i;
            n += 1;
            n < 2
        });
        (n == 1).then_some(only)
    }

    /// Whether the keys typed for the word in progress already type one word whole, with no other
    /// word on the list starting the same way: the point at which typing takes it as Tab would. A
    /// read list's word is whole once its tone leaves one character.
    pub fn word_whole(&self) -> bool {
        self.only_word().is_some_and(|only| {
            self.lang
                .typed(only)
                .is_none_or(|t| t.same_keys(&self.prefix))
        })
    }

    /// Whether the entry's list reads rather than spells (Chinese): its words are one character.
    pub fn script(&self) -> Script {
        self.lang.script()
    }
}

/// Bitmask of the valid final words after `first_words`.
fn last_word_mask(first_words: &[u16]) -> [u64; 32] {
    let mut mask = [0u64; 32];
    if let Ok(candidates) = bip39::last_word_candidates(first_words) {
        for i in candidates {
            mask[usize::from(i >> 6)] |= 1 << (i & 63);
        }
    }
    mask
}

/// How far apart the cells of a list typed on its own keyboard are numbered in a press's index:
/// cell `c`, key `k` is `c * STRIDE + k`, a cell's end `STRIDE - 1` (`docs/TEXT-CURSOR.md`).
pub const STRIDE: usize = 64;
