use crate::asked::Asked;
use faraday_kernel::{AtLock, Carried, Ctx, Feature};
use faraday_text::Text;

/// Whether a child is built: its `update`, `notice`, `refuses` and `carry` are no longer stubs.
/// A child that is not built is told nothing and answers nothing, so no message or notice of
/// its reaches a `todo!()`; the ticket that builds a child sets its line to `true` (09 §4.6).
pub(crate) mod built {
    pub(crate) const CALCULATORS: bool = true;
    pub(crate) const LIGHTNING: bool = true;
    pub(crate) const OTS_CHECK: bool = true;
}

/// The most characters Find a tool holds.
pub(crate) const FIND_MAX: usize = 40;

/// The area's state.
#[derive(AtLock)]
pub struct State {
    #[lock(kept)]
    pub(crate) calculators: faraday_calculators::State,
    #[lock(kept)]
    pub(crate) lightning: faraday_lightning::State,
    #[lock(kept)]
    pub(crate) ots_check: faraday_ots_check::State,
    /// The reveal and the scan in flight, and which child asked each.
    #[lock(kept)]
    pub(crate) asked: Asked,
    /// The words typed in Find a tool: not secret, so a lock leaves them (the next build starts
    /// over anyway).
    #[lock(public)]
    find: Text,
    /// The typing goes to Find a tool.
    #[lock(public)]
    focused: bool,
}

impl State {
    /// What is typed in Find a tool.
    #[must_use]
    pub fn find(&self) -> &Text {
        &self.find
    }

    /// The typing goes to Find a tool.
    #[must_use]
    pub fn focused(&self) -> bool {
        self.focused
    }

    pub(crate) fn focus(&mut self) {
        self.focused = true;
    }

    /// A typed character: a control character is refused and the field holds `FIND_MAX`.
    pub(crate) fn type_char(&mut self, c: char) {
        self.focused = true;
        if !c.is_control() && self.find.as_str().chars().count() < FIND_MAX {
            self.find.push(c);
        }
    }

    pub(crate) fn erase(&mut self) {
        self.find.pop();
    }

    pub(crate) fn clear(&mut self) {
        self.find.clear();
    }

    /// Every child started from what the last build carried; what a child's start tells is
    /// nothing yet.
    pub(crate) fn start(carried: &mut Carried, cx: &Ctx<'_>) -> State {
        State {
            calculators: <faraday_calculators::Calculators as Feature>::start(carried, cx).0,
            lightning: <faraday_lightning::Lightning as Feature>::start(carried, cx).0,
            ots_check: <faraday_ots_check::OtsCheck as Feature>::start(carried, cx).0,
            asked: Asked::default(),
            find: Text::default(),
            focused: false,
        }
    }
}
