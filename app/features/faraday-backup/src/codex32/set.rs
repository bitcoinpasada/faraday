//! The set's actions (`docs/CODEX32.md` §9.7): Add a share, Replace a lost share, Rotate the
//! set. What is here is the steps up to the strings made: which index a share is made at,
//! which old strings are held, lost or exposed, and whether rotating is enough.

use faraday_plan::codex32::C32;

use super::Strings;
use super::rules::{self, Mark, Rotation};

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
}

/// What a set action says that the card tells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Note {
    /// Every index of the set is used.
    Full,
    /// So many old strings may be out that rotating is not enough.
    NotEnough(usize),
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
    }

    /// **Add a share**, or **Replace** string `replace`: the share is made at the index named,
    /// or at the next the set has not used. A set with every index has no share to add.
    pub(crate) fn set_add(&mut self, form: &C32, replace: Option<usize>) {
        let index = match replace {
            Some(j) if form.indices.contains(&j) => Some(j),
            Some(_) => None,
            None => rules::next_index(form),
        };
        self.list();
        match index {
            Some(j) => {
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
                self.set = SetStep::Destroying {
                    held: held.into_iter().map(|j| (j, false)).collect(),
                    out,
                };
            }
        }
    }

    /// Old string `j` is destroyed.
    pub(crate) fn set_destroyed(&mut self, j: usize) {
        if let SetStep::Destroying { held, .. } = &mut self.set
            && let Some(x) = held.iter_mut().find(|(x, _)| *x == j)
        {
            x.1 = true;
        }
    }
}
