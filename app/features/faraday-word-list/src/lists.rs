use faraday_bip::bip39::Language;
use faraday_bip::diceware::List as Eff;
use faraday_organisms::word_sheet::Code;
use faraday_strings::Strings;

/// One of the lists the sheet shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    /// BIP-39, English: 2048 words, 11 bits each.
    Bip39,
    /// One of the EFF's diceware lists.
    Eff(Eff),
}

/// The lists, in the order the sheet offers them. A message carries a list by its place here.
pub const LISTS: [List; 4] = [
    List::Bip39,
    List::Eff(Eff::Large),
    List::Eff(Eff::Short1),
    List::Eff(Eff::Short2),
];

/// The place in [`LISTS`] of one of the EFF's lists.
#[must_use]
pub fn eff_place(list: Eff) -> u8 {
    LISTS
        .iter()
        .position(|l| *l == List::Eff(list))
        .map_or(0, |k| k as u8)
}

impl List {
    /// Its name on the sheet.
    pub(crate) fn name(self, s: &Strings) -> &'static str {
        match self {
            List::Bip39 => s.wordlist_bip_39_english,
            List::Eff(Eff::Large) => s.wordlist_eff_large,
            List::Eff(Eff::Short1) => s.wordlist_eff_short_1,
            List::Eff(Eff::Short2) => s.wordlist_eff_short_2,
        }
    }

    /// Its words, in order.
    #[must_use]
    pub fn words(self) -> &'static [&'static str] {
        match self {
            List::Bip39 => Language::English.words(),
            List::Eff(l) => l.words(),
        }
    }

    /// What names a word in this list besides its number: its 11 bits, highest first, for
    /// BIP-39; the dice that roll it, first die first, for an EFF list.
    #[must_use]
    pub fn code(self) -> Code {
        match self {
            List::Bip39 => Code::Bits(11),
            List::Eff(l) => Code::Dice(l.dice_per_word() as u8),
        }
    }

    /// The heading over the codes.
    pub(crate) fn code_head(self, s: &Strings) -> &'static str {
        match self {
            List::Bip39 => s.wordlist_bits,
            List::Eff(_) => s.wordlist_dice,
        }
    }

    /// The search field's placeholder: what a search matches here.
    pub(crate) fn hint(self, s: &Strings) -> &'static str {
        match self {
            List::Bip39 => s.wordlist_search_bits,
            List::Eff(_) => s.wordlist_search_dice,
        }
    }

    /// Whether the word at `index` is found by `find`: its word, its number from 1 or its code
    /// begins with what is typed (a number or a code only where all that is typed is digits).
    pub(crate) fn found_by(self, index: usize, find: &str) -> bool {
        if find.is_empty() {
            return true;
        }
        let Some(word) = self.words().get(index) else {
            return false;
        };
        if word.starts_with(find) {
            return true;
        }
        if !find.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        number_begins(index + 1, find) || self.code().begins(index, find)
    }
}

/// Whether `number` written out in decimal begins with `find`, without making it a string.
fn number_begins(number: usize, find: &str) -> bool {
    let mut digits = [0u8; 20];
    let mut at = digits.len();
    let mut rest = number;
    loop {
        at -= 1;
        digits[at] = b'0' + (rest % 10) as u8;
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    digits[at..].starts_with(find.as_bytes())
}
