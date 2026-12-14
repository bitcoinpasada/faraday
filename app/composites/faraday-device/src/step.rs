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
