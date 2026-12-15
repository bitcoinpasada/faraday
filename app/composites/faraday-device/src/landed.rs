//! What Home's Scan brought into the session, until the person has seen it (F356,
//! `docs/SESSION-PANE.md` §1): the one row the session pane marks "Just scanned".
//!
//! The mark names the row by a fingerprint or a handle, never by what was read. It is held here,
//! beside what asked for the scan, and handed to the session owner's `present` by the frame. It is
//! set when what was read is in the session and the person is sent to Home; it shows once Home is
//! shown, and goes at a press on a row, a change of page, the next scan and a lock.

use faraday_kernel::session::{Landed, Landing};

/// Where the mark stands.
#[derive(Default)]
pub(crate) enum Mark {
    /// No row is marked.
    #[default]
    None,
    /// A row is named, and Home is not shown yet: the page that took the scan is on its way to it.
    Coming(Landing),
    /// Home is shown with this row marked.
    Shown(Landing),
}

faraday_kernel::reset_at_lock!(Mark => Mark::None);

impl Mark {
    /// The landing the pane marks: only while Home is shown.
    pub(crate) fn shown(&self) -> Option<Landing> {
        match self {
            Mark::Shown(landing) => Some(*landing),
            Mark::None | Mark::Coming(_) => None,
        }
    }

    /// A landing came: `serial` numbers it, so the pane scrolls to its row once. It stands at
    /// once where Home is shown, else when it is.
    pub(crate) fn land(&mut self, what: Landed, serial: u32, home_shown: bool) {
        let landing = Landing { what, serial };
        *self = if home_shown {
            Mark::Shown(landing)
        } else {
            Mark::Coming(landing)
        };
    }

    /// The page shown changed, or is told again: a landing waiting for Home stands when it comes,
    /// and one standing goes when Home is left.
    pub(crate) fn page(&mut self, home_shown: bool) {
        *self = match std::mem::take(self) {
            Mark::Coming(landing) if home_shown => Mark::Shown(landing),
            Mark::Shown(_) if !home_shown => Mark::None,
            same => same,
        };
    }

    /// The mark goes: a press on a row, the next scan.
    pub(crate) fn forget(&mut self) {
        *self = Mark::None;
    }
}

#[cfg(test)]
mod tests {
    use faraday_kernel::AtLock;
    use faraday_kernel::session::Landed;

    use super::*;

    fn what() -> Landed {
        Landed::Key(faraday_bip::keys::Fingerprint([1, 2, 3, 4]))
    }

    /// Invariant: A landing made while another page is shown is marked once Home is shown and goes when Home is left; one made on Home is marked at once; a press on a row, the next scan and a lock clear it.
    /// Regression: The mark stood on a page that was not Home, or came back each time Home was shown.
    /// Owner: app
    #[test]
    fn a_landing_stands_once_home_is_shown_and_goes_when_it_is_left() {
        let mut mark = Mark::default();
        mark.land(what(), 1, false);
        assert!(mark.shown().is_none(), "Home is not shown yet");
        mark.page(false);
        assert!(mark.shown().is_none(), "still on its way");
        mark.page(true);
        assert_eq!(mark.shown().map(|l| (l.what, l.serial)), Some((what(), 1)));
        mark.page(true);
        assert!(mark.shown().is_some(), "told again, it stands");
        mark.page(false);
        assert!(mark.shown().is_none(), "Home left");
        mark.page(true);
        assert!(mark.shown().is_none(), "Home again shows none");

        mark.land(what(), 2, true);
        assert!(mark.shown().is_some(), "made on Home, it stands at once");
        mark.forget();
        assert!(mark.shown().is_none());

        mark.land(what(), 3, true);
        AtLock::at_lock(&mut mark);
        assert!(mark.shown().is_none(), "a lock clears it");
    }
}
