//! The destination badges (`docs/DESIGN.md` section 4.8, 04 §12.6): what waits on each
//! destination, filled from the session, the vaults, the sticks and the flows in progress. The
//! two products' frames call this one fill, and nothing else builds a badge or a count.

use faraday_kernel::{Public, View};
use faraday_organisms::nav::Badge;
use faraday_port::storage::StickInfo;

use crate::State;

/// A destination that carries a badge or a count of flows in progress.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Tab {
    /// Wallets.
    Wallets,
    /// Files.
    Files,
    /// Vaults.
    Vaults,
    /// Tools.
    Tools,
}

/// What the navigation shows of what waits, by destination.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NavBadges {
    wallets: Badge,
    files: Badge,
    vaults: Badge,
    wallets_flows: usize,
    vaults_flows: usize,
    tools_flows: usize,
}

impl NavBadges {
    /// The badge on a destination's icon, and the number of flows in progress there (the
    /// expanded rail's second badge).
    #[must_use]
    pub fn of(&self, tab: Tab) -> (Badge, usize) {
        match tab {
            Tab::Wallets => (self.wallets, self.wallets_flows),
            Tab::Files => (self.files, 0),
            Tab::Vaults => (self.vaults, self.vaults_flows),
            Tab::Tools => (Badge::None, self.tools_flows),
        }
    }
}

/// A large badge for `n`, none at nothing.
fn count(n: usize) -> Badge {
    if n == 0 { Badge::None } else { Badge::Count(n) }
}

impl State {
    /// The badges the navigation shows now. `vault_flows` is the flows in progress under Vaults:
    /// Create a vault is the vault owner's, which the product frame asks (`faraday_vaults`'s
    /// `flows_in_progress`).
    #[must_use]
    pub fn badges(&self, view: &View<'_>, vault_flows: usize) -> NavBadges {
        let inbox = view.session.inbox().len();
        let files = if inbox > 0 {
            Badge::Count(inbox)
        } else if self.stick_unvisited(&view.facts.sticks.listed) {
            Badge::Dot
        } else {
            Badge::None
        };
        let here = self.wallets.in_progress();
        // Spend and Spend from a backup are one flow under Wallets, as Sign a message is another.
        let spend = self.signing.spend_begun() || here.spend_backup;
        NavBadges {
            wallets: count(faraday_kernel::session::wallets_needing(
                view.session,
                self.signing.spending().as_ref(),
            )),
            files,
            vaults: count(view.vaults.open().ids().count()),
            wallets_flows: here.wallets
                + usize::from(spend)
                + usize::from(self.signing.sign_begun()),
            vaults_flows: vault_flows,
            tools_flows: here.tools,
        }
    }

    /// The spend under way, which the session pane's wallet row gives its signatures of (the
    /// frame hands it to the session owner, which does not hold it).
    #[must_use]
    pub fn spend_under_way(&self) -> Option<faraday_kernel::session::SpendUnder> {
        self.signing.spending()
    }

    /// A stick is attached that the person has not looked at since it arrived.
    fn stick_unvisited(&self, listed: &[StickInfo]) -> bool {
        listed.iter().any(|s| !self.sticks_seen.contains(&s.id))
    }

    /// Notes which sticks the person has visited: those listed while Files is shown, and the boot
    /// stick at its first look when it holds no file but the settings file (it gives nothing to
    /// visit). Files shown with the boot import's list up is not a visit. A stick pulled is
    /// forgotten, so one put in again waits for its visit.
    pub(crate) fn follow_sticks(&mut self, files_shown: bool, view: &View<'_>) {
        let listed = &view.facts.sticks.listed;
        // A process starts before its sticks are listed: until the first listing the ids carried
        // across a lock are kept, not taken for sticks pulled.
        if self.sticks_looked || !listed.is_empty() {
            self.sticks_seen
                .retain(|id| listed.iter().any(|s| s.id == *id));
        }
        if !self.sticks_looked && !listed.is_empty() {
            self.sticks_looked = true;
            for boot in listed.iter().filter(|s| s.boot) {
                if boot
                    .files
                    .iter()
                    .all(|(name, _)| faraday_stick_visit::is_settings(name))
                {
                    self.sticks_seen.push(boot.id.clone());
                }
            }
        }
        // The import's list stands in the place of the stick's card: that is not the visit (F328),
        // and neither is the look at Files in which Later takes the list down on its way Home.
        let list = self.files.import_up();
        if !files_shown {
            self.list_left = false;
        } else if self.list_was_up && !list && self.files.import_waits() {
            self.list_left = true;
        }
        self.list_was_up = list;
        if files_shown && !list && !self.list_left {
            for s in listed {
                if !self.sticks_seen.contains(&s.id) {
                    self.sticks_seen.push(s.id.clone());
                }
            }
        }
    }
}
