use faraday_kernel::{AtLock, Carried, Ctx, Feature, Public};

/// The backup menu: shut, open on the forms shown first, or open with Other forms' rows as well.
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) enum Menu {
    Shut,
    Up,
    Other,
}

#[derive(AtLock)]
pub struct State {
    #[lock(kept)]
    seed_checks: faraday_seed_checks::State,
    /// The Check a backup menu: nothing in it is secret, so a lock leaves it (the next build
    /// starts over anyway).
    #[lock(public)]
    menu: Menu,
}

impl State {
    /// Every child started from what the last build carried; what a child's start tells is
    /// nothing yet.
    pub(crate) fn start(carried: &mut Carried, cx: &Ctx<'_>) -> State {
        State {
            seed_checks: <faraday_seed_checks::SeedChecks as Feature>::start(carried, cx).0,
            menu: Menu::Shut,
        }
    }

    /// The backup menu as it stands.
    pub(crate) fn menu(&self) -> Menu {
        self.menu
    }

    pub(crate) fn set_menu(&mut self, menu: Menu) {
        self.menu = menu;
    }
}
