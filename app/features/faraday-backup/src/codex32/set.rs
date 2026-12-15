//! The set's actions (`docs/CODEX32.md` §9.7): Add a share, Replace a lost share, Rotate the
//! set. What is here is the steps up to the strings made: which index a share is made at,
//! which old strings are held, lost or exposed, and whether rotating is enough.

use faraday_plan::codex32::{C32, CHARSET, index_of};
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use super::Strings;
use super::rules::{self, Found, Mark, Rotation};

/// The set action under way.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) enum SetStep {
    /// None.
    #[default]
    None,
    /// A share to be made at this index (a bech32 value), from strings of the set typed in.
    Typing(usize),
    /// The old strings, each marked held, lost or exposed.
    Marking(Vec<(usize, Mark)>),
    /// The held strings to destroy, each destroyed or not, and the old strings out of reach.
    Destroying {
        held: Vec<(usize, bool)>,
        out: Vec<usize>,
    },
    /// The new set: its threshold and its strings, and its identifier typed.
    Scheme(u8, u8),
}

/// What a set action says that the card tells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Note {
    /// Every index of the set is used.
    Full,
    /// So many old strings may be out that rotating is not enough.
    NotEnough(usize),
    /// The backup is past its lock: the set is not changed until its writes are done.
    PastLock,
    /// So many strings of the set are to be typed in first.
    TypeMore(usize),
    /// The strings typed in do not rebuild this key.
    NotThisSeed,
    /// The new set's identifier is not four characters.
    Identifier,
    /// The identifier is the old set's, or one rotated away.
    IdentifierOld,
    /// The system gave no randomness.
    NoRandomness,
    /// The split was refused, in the library's words.
    Said(Text),
}

impl Strings {
    pub(crate) fn set(&self) -> &SetStep {
        &self.set
    }

    pub(crate) fn note(&self) -> Option<&Note> {
        self.note.as_ref()
    }

    /// Leaves the set action.
    pub(crate) fn set_leave(&mut self) {
        self.set = SetStep::None;
        self.note = None;
        self.asked = None;
        self.held.clear();
        self.typed.clear();
        self.found = None;
        self.put_back();
    }

    /// The strings typed back are put aside while a set action takes its own strings.
    fn set_aside(&mut self) {
        self.aside = std::mem::take(&mut self.held);
        self.aside_proven = std::mem::take(&mut self.proven);
        self.typed.clear();
        self.found = None;
    }

    /// What was put aside comes back, the strings held now dropped.
    pub(crate) fn put_back(&mut self) {
        if self.aside.is_empty() && self.aside_proven.is_empty() {
            return;
        }
        self.held = std::mem::take(&mut self.aside);
        self.proven = std::mem::take(&mut self.aside_proven);
    }

    /// **Add a share**, or **Replace** string `replace`: the share is made at the index named,
    /// or at the next the set has not used, an index whose string was `destroyed` among the used.
    /// A set with every index has no share to add.
    pub(crate) fn set_add(&mut self, form: &C32, replace: Option<usize>, destroyed: &[usize]) {
        let index = match replace {
            Some(j) if form.indices.contains(&j) => Some(j),
            Some(_) => None,
            None => rules::next_index(form, destroyed),
        };
        self.list();
        match index {
            Some(j) => {
                self.set_aside();
                self.note = None;
                self.set = SetStep::Typing(j);
            }
            None => {
                self.set = SetStep::None;
                self.note = Some(Note::Full);
            }
        }
    }

    /// **Rotate the set**: each old string is to be marked.
    pub(crate) fn set_rotate(&mut self, form: &C32) {
        self.list();
        self.set_aside();
        self.note = None;
        self.set = SetStep::Marking(form.indices.iter().map(|&j| (j, Mark::Held)).collect());
    }

    /// Marks old string `j`.
    pub(crate) fn set_mark(&mut self, j: usize, mark: Mark) {
        if let SetStep::Marking(marks) = &mut self.set
            && let Some(x) = marks.iter_mut().find(|(x, _)| *x == j)
        {
            x.1 = mark;
        }
    }

    /// The marks counted: on to destroying the held strings, or the line that says rotating is
    /// not enough.
    pub(crate) fn set_counted(&mut self, form: &C32) {
        let SetStep::Marking(marks) = &self.set else {
            return;
        };
        match rules::rotation(form, marks) {
            Rotation::NotEnough { maybe } => self.note = Some(Note::NotEnough(maybe)),
            Rotation::Destroy { held, out } => {
                self.note = None;
                self.set = if held.is_empty() {
                    SetStep::Scheme(form.k, u8::try_from(form.n()).unwrap_or(form.k))
                } else {
                    SetStep::Destroying {
                        held: held.into_iter().map(|j| (j, false)).collect(),
                        out,
                    }
                };
            }
        }
    }

    /// Old string `j` is destroyed; once every held string is, the new set's threshold and
    /// strings are chosen.
    pub(crate) fn set_destroyed(&mut self, form: &C32, j: usize) {
        let SetStep::Destroying { held, .. } = &mut self.set else {
            return;
        };
        if let Some(x) = held.iter_mut().find(|(x, _)| *x == j) {
            x.1 = true;
        }
        if held.iter().all(|(_, d)| *d) {
            self.note = None;
            self.typed.clear();
            self.set = SetStep::Scheme(form.k, u8::try_from(form.n()).unwrap_or(form.k));
        }
    }

    /// The new set's threshold (`k`) or strings, one more or one fewer: a threshold of 2 to 9,
    /// strings from it to 31.
    pub(crate) fn step_scheme(&mut self, k_not_n: bool, d: i8) {
        use faraday_bip::codex32::{MAX_SHARES, MAX_THRESHOLD};
        if let SetStep::Scheme(k, n) = &mut self.set {
            if k_not_n {
                *k = k.saturating_add_signed(d).clamp(2, MAX_THRESHOLD);
                *n = (*n).max(*k);
            } else {
                *n = n.saturating_add_signed(d).clamp(*k, MAX_SHARES);
            }
        }
    }

    /// A key while a set action takes strings or the new identifier. In the typing step a
    /// string typed whole, its checksum and header holding, is returned to be held, unless its
    /// index is one the set's facts mark `destroyed`; in the scheme step the four characters of
    /// the identifier are collected.
    pub(crate) fn type_in(
        &mut self,
        form: &C32,
        destroyed: &[usize],
        key: Key,
    ) -> Option<SecretText> {
        let room = match self.set {
            SetStep::Typing(_) => usize::from(form.length).saturating_sub(3),
            SetStep::Scheme(..) => 4,
            _ => return None,
        };
        match key {
            Key::Char(ch) => {
                let ch = ch.to_ascii_lowercase();
                if self.typed.len() >= room || !ch.is_ascii() || !CHARSET.contains(&(ch as u8)) {
                    return None;
                }
                self.typed.push(ch);
            }
            Key::Backspace => {
                self.typed.pop();
                self.found = None;
                return None;
            }
            _ => return None,
        }
        if self.typed.len() < room || matches!(self.set, SetStep::Scheme(..)) {
            return None;
        }
        let mut whole = SecretText::of("ms1");
        whole.push_str(self.typed.as_str());
        let index = faraday_bip::codex32::Codex32::parse(whole.as_str())
            .ok()
            .and_then(|s| index_of(s.share_index()));
        let found = match index {
            Some(j) => rules::not_destroyed(rules::check(form, j, whole.as_str(), None), destroyed),
            None => Found::Differs(rules::Differs::Checksum),
        };
        self.found = Some(found);
        if !matches!(found, Found::Holds(_)) {
            return None;
        }
        self.typed.clear();
        let again = self
            .held
            .iter()
            .any(|h| h.as_bytes().get(8) == whole.as_bytes().get(8));
        (!again).then_some(whole)
    }
}
