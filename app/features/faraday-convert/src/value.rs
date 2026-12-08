//! What a press gave, the eye over it and the copy typed to check it (`main`'s `Value`,
//! `copy_is`, `WordCheck`). Every one is a secret: wiped at a lock and when the flow ends.

use faraday_codec::qr::QrMatrix;
use faraday_crypto::Secret;
use faraday_kernel::{AtLock, Holds};
use faraday_keys::Held;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::target::Target;

/// What a press gave: text, a code with its word count, or a result of several strings. Wiped
/// on drop. A lock drops it; the idle warning leaves it (only the eye closes).
pub(crate) enum Value {
    Text(Held<Text>),
    Code(Held<Box<QrMatrix>>, usize),
    Set(Held<Vec<Text>>),
}

impl AtLock for Value {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds::secret(true)
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {}
}

impl Value {
    pub(crate) fn count(&self) -> usize {
        match self {
            Value::Set(parts) => parts.len(),
            Value::Text(_) | Value::Code(..) => 1,
        }
    }

    /// What the eye shows: the text, or one string of a set, numbered when there are several,
    /// by group and place where `groups` has several; never another string beside it. `None`
    /// for a code.
    pub(crate) fn display(&self, groups: &[u8], at: usize, strings: &Words) -> Option<Text> {
        match self {
            Value::Text(t) => Some(t.duplicate()),
            Value::Set(parts) => {
                let mut out = Text::new();
                let at = at.min(parts.len().saturating_sub(1));
                for (i, part) in parts.iter().enumerate().filter(|&(i, _)| i == at) {
                    if groups.len() > 1 {
                        let (g, m) = place_in(groups, i);
                        out.push_str(&Text::fill(
                            strings.group_share,
                            &[&Text::num(g as u64), &Text::num(m as u64)],
                        ));
                        out.push(' ');
                    } else if parts.len() > 1 {
                        out.push_str(&Text::num(i as u64 + 1));
                        out.push_str(strings.part_sep);
                        out.push(' ');
                    }
                    out.push_str(part);
                }
                Some(out)
            }
            Value::Code(..) => None,
        }
    }
}

/// The words `display` numbers a share with.
pub(crate) struct Words {
    pub(crate) group_share: &'static str,
    pub(crate) part_sep: &'static str,
}

pub(crate) const WORDS: Words = Words {
    group_share: faraday_strings::EN.convert_group_share,
    part_sep: faraday_strings::EN.convert_part_sep,
};

/// The group and the place in it, both from 1, of share `i` (from 0).
pub(crate) fn place_in(groups: &[u8], i: usize) -> (usize, usize) {
    let mut left = i;
    for (g, &n) in groups.iter().enumerate() {
        if left < usize::from(n) {
            return (g + 1, left + 1);
        }
        left -= usize::from(n);
    }
    (groups.len(), left + 1)
}

/// The eye: closed, or open over the text it shows (empty for a code).
pub(crate) enum Eye {
    Shut,
    Open(Text),
}

impl AtLock for Eye {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds::secret(matches!(self, Eye::Open(_)))
    }

    fn hide(&mut self) {
        *self = Eye::Shut;
    }

    fn at_lock(&mut self) {
        *self = Eye::Shut;
    }
}

/// Check my copy: what is typed, wiped on drop and at a lock.
#[derive(AtLock, Default)]
pub(crate) struct Typed {
    #[lock(typed)]
    pub(crate) text: SecretText,
}

fn same(a: &[u8], b: &[u8]) -> bool {
    Secret::new(a.to_vec()) == Secret::new(b.to_vec())
}

/// Whether the words of `typed` are those of `other`, one for one, each compared in constant
/// time and all of them compared.
fn same_tokens<'a>(typed: &str, other: &mut impl Iterator<Item = &'a str>) -> bool {
    let mut all = true;
    let mut typed = typed.split_whitespace();
    loop {
        match (typed.next(), other.next()) {
            (None, None) => return all,
            (Some(a), Some(b)) => all &= same(a.as_bytes(), b.as_bytes()),
            _ => return false,
        }
    }
}

/// Whether a typed copy is `value`: its own text exactly. Word numbers read in lines with a
/// second number beside each, so a copy is the numbers alone, or every pair as shown; either
/// with any white space between them.
pub(crate) fn copy_is(target: Option<Target>, typed: &str, value: &str) -> bool {
    if target == Some(Target::WordNumbers) {
        let mut numbers = value.split_whitespace().filter(|t| !t.starts_with('('));
        let mut shown = value.split_whitespace();
        let shown = same_tokens(typed, &mut shown);
        let numbers = same_tokens(typed, &mut numbers);
        shown | numbers
    } else {
        typed.len() == value.len() && same(typed.as_bytes(), value.as_bytes())
    }
}
