//! A step that must not be left, and the tab's flow in progress (06 §4.3, §4.5; WORKSPACE §16).
//!
//! Both are questions the frame asks the one composite, so the device app and Faraday Demo draw
//! and refuse alike: no feature hides a part of the navigation itself.

use faraday_kernel::{StepFlow, View};

use crate::{Page, State, Tab};

impl Page {
    /// The tab a flow page counts under among the flows in progress (`NavBadges::of`): Make a
    /// new wallet, Restore, a wallet's Back up, Spend from a backup, Spend and Sign a message all
    /// stand under Wallets. A page that is no flow, or whose flow keeps nothing when left, has none.
    #[must_use]
    pub fn flow_tab(&self) -> Option<Tab> {
        use faraday_signing_area::Page as S;
        use faraday_wallets_area::Page as W;
        match self {
            Page::Wallets(W::Create | W::Restore | W::Backup | W::BackupFlow | W::SpendBackup)
            | Page::Signing(S::Spend | S::Message) => Some(Tab::Wallets),
            _ => None,
        }
    }
}

impl Page {
    /// The flow of the In progress group this page is a step of, when it is one.
    #[must_use]
    pub fn going(&self) -> Option<faraday_kernel::session::Going> {
        use faraday_kernel::session::Going;
        use faraday_signing_area::Page as S;
        use faraday_wallets_area::Page as W;
        match self {
            Page::Wallets(W::Create | W::BackupFlow) => Some(Going::Create),
            Page::Wallets(W::Restore) => Some(Going::Restore),
            Page::Wallets(W::Backup) => Some(Going::Backup),
            Page::Wallets(W::SpendBackup) | Page::Signing(S::Spend) => Some(Going::Spend),
            Page::Signing(S::Message) => Some(Going::Message),
            _ => None,
        }
    }
}

impl State {
    /// The flows in progress the person can resume, one row each: Make a new wallet, Restore,
    /// a wallet's Back up, Spend (and Spend from a backup), Sign a message and Tools' key
    /// backups (`main`'s `flows_in_progress`).
    #[must_use]
    pub(crate) fn resumable(&self) -> Vec<faraday_kernel::session::Resuming> {
        use faraday_kernel::session::{Going, Resuming, Tab};
        let here = self.wallets.begun();
        let mut flows: Vec<Resuming> = here
            .iter()
            .filter(|g| **g != Going::Spend)
            .map(|&going| Resuming {
                going,
                tab: if going == Going::Keys {
                    Tab::Tools
                } else {
                    Tab::Wallets
                },
                name: self.wallets.begun_name(going, &faraday_strings::EN),
            })
            .collect();
        if self.signing.spend_begun() || here.contains(&Going::Spend) {
            flows.push(Resuming {
                going: Going::Spend,
                tab: Tab::Wallets,
                name: None,
            });
        }
        if self.signing.sign_begun() {
            flows.push(Resuming {
                going: Going::Message,
                tab: Tab::Wallets,
                name: None,
            });
        }
        flows
    }

    /// The page a Resume goes to: the one of the flow last left, else where the flow begins.
    #[must_use]
    pub(crate) fn resume_page(&self, going: faraday_kernel::session::Going) -> Page {
        use faraday_kernel::session::Going;
        use faraday_signing_area::Page as S;
        use faraday_wallets_area::Page as W;
        if let Some((_, page)) = self
            .left_flows
            .iter()
            .find(|(_, p)| p.going() == Some(going))
            // The backup flow left on show may be a key's from Tools, which is no part of a wallet's.
            .filter(|(_, p)| {
                *p != Page::Wallets(W::BackupFlow) || !self.wallets.backup_flow_on_tools()
            })
        {
            return *page;
        }
        match going {
            Going::Create => Page::Wallets(self.wallets.make_page()),
            Going::Restore => Page::Wallets(W::Restore),
            Going::Backup => Page::Wallets(W::Backup),
            Going::Keys => Page::Wallets(W::BackupFlow),
            Going::Message => Page::Signing(S::Message),
            Going::Spend if self.signing.spend_begun() => Page::Signing(S::Spend),
            Going::Spend => Page::Wallets(W::SpendBackup),
        }
    }
}

impl State {
    /// Whether the page's step must not be left: a key being made. The flow's own `running` says
    /// it (the runner refuses its Back, Open and Cancel on it, `FlowRefusal::Running`), and the
    /// frame follows, dropping the ⋮ and refusing what would lead away.
    #[must_use]
    pub fn must_stay(&self, page: Page) -> bool {
        match page {
            Page::Keys(faraday_keys_area::Page::KeyGen) => self.keys.keygen().inner().running(),
            _ => false,
        }
    }

    /// Whether the page's step has a press that draws the system's randomness, which puts Add
    /// randomness in the small panel's ⋮ (`docs/OWN-RANDOMNESS.md` §8.3). The vault owner's
    /// pages are its own to answer (`faraday_vaults::to_the_frame`).
    #[must_use]
    pub fn draws_at_press(&self, page: Page) -> bool {
        match page {
            Page::Keys(faraday_keys_area::Page::KeyGen) => {
                self.keys.keygen().inner().draws_at_press()
            }
            Page::Wallets(page) => self.wallets.draws_at_press(page),
            Page::Signing(page) => self.signing.draws_at_press(page),
            _ => false,
        }
    }

    /// The flow a press on `tab`'s destination goes to: the one last left while the tab holds a
    /// flow in progress, unless `shown` is a flow of the tab (then the press opens the tab's menu,
    /// the flow kept, and the next press returns, WORKSPACE §16). None: the tab's own page. Only Wallets and Tools press this way, so the vault owner's flows
    /// (the last argument of `badges`) are not asked.
    #[must_use]
    pub fn flow_of(&self, tab: Tab, shown: Page, view: &View<'_>) -> Option<Page> {
        if shown.flow_tab() == Some(tab) || self.badges(view, 0).of(tab).1 == 0 {
            return None;
        }
        self.left_flows
            .iter()
            .find(|(t, _)| *t == tab)
            .map(|(_, page)| *page)
    }

    /// A page was left for another: where it was a flow, it is the one its tab's press returns to.
    pub fn left_flow(&mut self, left: Page) {
        if let Some(tab) = left.flow_tab() {
            self.left_flows.retain(|(t, _)| *t != tab);
            self.left_flows.push((tab, left));
        }
    }

    /// A flow ended (its page left by its own Back or Cancel): a press on its tab no longer
    /// returns to it.
    pub fn ended_flow(&mut self, flow: Page) {
        self.left_flows.retain(|(_, page)| *page != flow);
    }
}
