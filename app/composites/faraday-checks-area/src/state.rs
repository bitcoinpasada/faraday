use faraday_kernel::{AtLock, Carried, Ctx, Feature, Public};

/// The backup menu: shut, open on the forms shown first, or open with Other forms' rows as well.
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) enum Menu {
    Shut,
    Up,
    Other,
}

/// Whether a child is built: its `update`, `notice`, `refuses` and `carry` are no longer stubs.
/// A child that is not built is told nothing and answers nothing, so no message or notice of
/// its reaches a `todo!()`; the ticket that builds a child sets its line to `true` (09 §4.6).
pub(crate) mod built {
    pub(crate) const SEED_CHECKS: bool = true;
}

#[derive(AtLock)]
/// What the checks composite holds: the seed checks' state and whether their scan is in flight.
pub struct State {
    #[lock(kept)]
    pub(crate) seed_checks: faraday_seed_checks::State,
    /// The seed checks' scan is in flight: the answer is theirs, once. A flag, no secret.
    #[lock(public)]
    pub(crate) seed_scan: bool,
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
            seed_scan: false,
            menu: Menu::Shut,
        }
    }

    /// The guide's section of the card the page on show stands at: the seed checks' card, none
    /// on the Check page, which is no flow.
    #[must_use]
    pub fn guide_part(&self, page: crate::Page) -> Option<&'static str> {
        match page {
            crate::Page::SeedCheck | crate::Page::MultisigCheck => self.seed_checks.guide_part(),
            _ => None,
        }
    }

    /// Whether `msg`, pressed with a stick in, begins what needs the stick out (the Seed card's
    /// Type the words and Scan a SeedQR).
    #[must_use]
    pub fn waits_for_the_stick(&self, msg: &crate::Msg) -> bool {
        match msg {
            crate::Msg::SeedChecks(m) => {
                faraday_seed_checks::waits_for_the_stick(&self.seed_checks, m)
            }
            _ => false,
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
