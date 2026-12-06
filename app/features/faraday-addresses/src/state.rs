use faraday_kernel::AtLock;

use crate::explore::Explore;

/// What the addresses feature holds: Explore's key, path, search, eyes and made wallet. Check an
/// address is its own step flow (`crate::Check`).
#[derive(AtLock)]
pub struct State {
    /// Explore: its key, path, search, eyes and made wallet.
    #[lock(typed)]
    explore: Explore,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            explore: Explore::new(),
        }
    }

    pub(crate) fn explore(&self) -> &Explore {
        &self.explore
    }

    /// The page Explore is on: the one whose field has the typing.
    #[must_use]
    pub fn explore_tab(&self) -> crate::Tab {
        self.explore.tab()
    }

    pub(crate) fn explore_mut(&mut self) -> &mut Explore {
        &mut self.explore
    }

    /// Explore is left: what it typed and asked for is gone. Whether its search was under way.
    pub(crate) fn left(&mut self) -> bool {
        self.explore.left()
    }
}
