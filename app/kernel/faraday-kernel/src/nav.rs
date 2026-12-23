//! The one navigation every frame uses (06 §4.3).

use crate::message::Public;

/// Back, Forward, the page a flow was begun from and the resume on a tab, and whether a page has
/// stood side by side since Home was last shown. Home opened empties the way back (F77).
#[derive(Public)]
pub struct Nav<P: Copy + Eq + Public> {
    shown: P,
    back: Vec<P>,
    forward: Vec<P>,
    begun: Vec<(P, P)>,
    /// The pages on the way back when Home emptied it: each, opened again, keeps the page it was
    /// first begun from, as a page still behind does (a flow in progress resumed after Home).
    kept: Vec<P>,
    home: P,
}

impl<P: Copy + Eq + Public> Nav<P> {
    /// A stack of pages that starts at the home page.
    pub fn new(home: P) -> Self {
        Nav {
            shown: home,
            back: Vec::new(),
            forward: Vec::new(),
            begun: Vec::new(),
            kept: Vec::new(),
            home,
        }
    }

    /// `p` is shown.
    fn came_to(&mut self, p: P) {
        self.shown = p;
    }

    /// The page left, for `Notice::Left`; none when `p` is already shown. What Forward would
    /// reopen is forgotten.
    pub fn open(&mut self, p: P) -> Option<P> {
        if p == self.shown {
            return None;
        }
        let left = self.shown;
        self.forward.clear();
        if p == self.home {
            // Home empties the way back (F77); the page left and what was on the way back keep
            // where they were first begun, so a flow among them begun from Home still ends there.
            let mut back = std::mem::take(&mut self.back);
            back.push(left);
            self.kept.retain(|k| !back.contains(k));
            self.kept.extend(back);
            let kept = &self.kept;
            self.begun.retain(|(flow, _)| kept.contains(flow));
            self.came_to(p);
            return Some(left);
        }
        // A page opened again while it is still behind (a flow resumed from a search, Files or a
        // wallet's card), or while it was when Home emptied the way back, keeps the page it was
        // first begun from (F77 as amended).
        if !self.back.contains(&p) && !self.kept.contains(&p) {
            self.begun_from(p, left);
        }
        self.back.push(left);
        self.came_to(p);
        Some(left)
    }

    /// Where a flow on the shown page lands when it ends (Back from its first step, Cancel, a
    /// Done that goes back): the page it was first begun from while that page is still behind,
    /// else the page behind (06 §4.3).
    pub fn leave_to(&self) -> Option<P> {
        self.begun
            .iter()
            .find(|(flow, _)| *flow == self.shown)
            .map(|(_, from)| *from)
            .filter(|from| self.back.contains(from))
            .or_else(|| self.behind())
    }

    /// The page `flow` was first begun from, as `open` recorded it: what a flow with no tab of
    /// its own lights, and where its Back leaves to.
    pub fn begun_of(&self, flow: P) -> Option<P> {
        self.begun
            .iter()
            .find(|(f, _)| *f == flow)
            .map(|(_, from)| *from)
    }

    /// A flow on the shown page ended: shows the page it was first begun from, what was opened
    /// between them and the flow's page dropped from the way back, as [`Nav::back`] does
    /// otherwise; the page left.
    pub fn leave(&mut self) -> Option<P> {
        let shown = self.shown;
        let from = self
            .begun
            .iter()
            .find(|(flow, _)| *flow == shown)
            .map(|(_, from)| *from);
        self.begun.retain(|(flow, _)| *flow != shown);
        self.kept.retain(|k| *k != shown);
        // The page just before the flow's first place on the way back is the one it was begun
        // from; else the last place of that page.
        let at = self
            .back
            .iter()
            .position(|p| *p == shown)
            .and_then(|i| i.checked_sub(1))
            .filter(|i| Some(self.back[*i]) == from)
            .or_else(|| from.and_then(|from| self.back.iter().rposition(|p| *p == from)));
        let Some(at) = at else {
            return self.back();
        };
        let to = self.back[at];
        self.back.truncate(at);
        // The flow ended: it is no longer on the way back.
        self.back.retain(|p| *p != shown);
        self.forward.push(shown);
        self.came_to(to);
        Some(shown)
    }

    /// Goes back to `p` where it is behind, done with what was opened after it for something `p`
    /// needed (an Unlock, Set the time): none of it stays on the way back or is Forward's to
    /// reopen. The page left; none where `p` is not behind.
    pub fn return_to(&mut self, p: P) -> Option<P> {
        let at = self.back.iter().rposition(|b| *b == p)?;
        let left = self.shown;
        self.back.truncate(at);
        self.forward.clear();
        self.came_to(p);
        Some(left)
    }

    /// Goes back one page; the page left, or none at the first page.
    pub fn back(&mut self) -> Option<P> {
        let to = self.back.pop()?;
        let left = self.shown;
        self.forward.push(left);
        self.came_to(to);
        Some(left)
    }

    /// Reopens the page Back left; the page left, or none when Back left none.
    pub fn forward(&mut self) -> Option<P> {
        let to = self.forward.pop()?;
        let left = self.shown;
        self.back.push(left);
        self.came_to(to);
        Some(left)
    }

    /// The page shown.
    pub fn shown(&self) -> P {
        self.shown
    }

    /// Whether Back has a page to go to.
    pub fn can_back(&self) -> bool {
        !self.back.is_empty()
    }

    /// Whether Forward has a page to reopen.
    pub fn can_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    /// The page behind the shown one: where Back goes.
    pub fn behind(&self) -> Option<P> {
        self.back.last().copied()
    }

    /// Records that `flow` was begun from `from`.
    pub fn begun_from(&mut self, flow: P, from: P) {
        self.begun.retain(|(f, _)| *f != flow);
        self.begun.push((flow, from));
    }

    /// The Starter's `Page::Demo` entries.
    pub fn drop_where(&mut self, f: fn(&P) -> bool) {
        self.back.retain(|p| !f(p));
        self.forward.retain(|p| !f(p));
        self.kept.retain(|p| !f(p));
        self.begun.retain(|(flow, from)| !f(flow) && !f(from));
    }
}

/// The frame sheets by kind (06 §4.4); the stack's order is `Ord`.
#[derive(Public, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrameSheet {
    /// The sheet that asks before a lock.
    LockAsk,
    /// The warning that the idle lock is near.
    IdleWarn,
    /// The sheet that takes a new input device.
    NewInput,
    /// What the process after a lock tells. A held device used while it shows is answered over it,
    /// and it comes back once the device is let in or kept out.
    Lock,
    /// The devices sheet.
    Devices,
    /// The power sheet.
    Power,
    /// The guide sheet.
    Guide,
    /// The word-list sheet: BIP-39's words and the EFF lists, searched by word, number and code.
    WordList,
    /// The restart sheet.
    Restart,
    /// The uninstall sheet.
    Uninstall,
    /// The sheet that lets a device through.
    LetThrough,
    /// The sheet that tells how.
    How,
    /// The top app bar's ⋮ menu: among the lowest of the stack (06 §4.5).
    Menu,
    /// The top app bar's power button's menu: Lock, Restart, Power off (06 §4.5, F304).
    PowerMenu,
    /// The mode pill's sheet: the modes the app offers (06 §4.5, `docs/MODES.md` §3).
    ModeMenu,
    /// Home's Start button's menu: New wallet, Restore, Spend from a backup (06 §4.5).
    StartMenu,
}

impl FrameSheet {
    /// A menu of the top app bar (the ⋮, the power button, the mode pill) or Home's Start button: the lowest sheets of
    /// the stack, one at a time, put away by any press the app routes.
    #[must_use]
    pub fn is_menu(self) -> bool {
        matches!(
            self,
            FrameSheet::Menu | FrameSheet::PowerMenu | FrameSheet::ModeMenu | FrameSheet::StartMenu
        )
    }
}

/// Which child holds the camera, recorded by each composite from its children's outs.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Holder(pub u8);

/// The frame around the pages.
#[derive(Public)]
pub struct Frame<P: Copy + Eq + Public> {
    nav: Nav<P>,
    sheets: Vec<FrameSheet>,
    camera: Option<Holder>,
}

impl<P: Copy + Eq + Public> Frame<P> {
    /// A frame showing `home`, with no sheet and no camera holder.
    pub fn new(home: P) -> Self {
        Frame {
            nav: Nav::new(home),
            sheets: Vec::new(),
            camera: None,
        }
    }

    /// The frame's page stack.
    pub fn nav(&self) -> &Nav<P> {
        &self.nav
    }

    /// The frame's page stack, to change.
    pub fn nav_mut(&mut self) -> &mut Nav<P> {
        &mut self.nav
    }

    /// The sheets on show, the top one first (the order of `FrameSheet`).
    pub fn sheets(&self) -> &[FrameSheet] {
        &self.sheets
    }

    /// `Out::Front`: a sheet comes up in its place of the stack, or, with `None`, the top one
    /// is put away.
    pub fn front(&mut self, sheet: Option<FrameSheet>) {
        match sheet {
            Some(sheet) => {
                if !self.sheets.contains(&sheet) {
                    self.sheets.push(sheet);
                    self.sheets.sort();
                }
            }
            None => {
                if !self.sheets.is_empty() {
                    self.sheets.remove(0);
                }
            }
        }
    }

    /// The sheet taken out of the stack, whatever is over it; the others keep their places.
    pub fn take_out(&mut self, sheet: FrameSheet) {
        self.sheets.retain(|s| *s != sheet);
    }

    /// Every menu of the top app bar put away (a press the app routes does it before it acts,
    /// 06 §4.5 S17); the other sheets keep their places.
    pub fn take_menus(&mut self) {
        self.sheets.retain(|s| !s.is_menu());
    }

    /// A menu left on top of the stack after what stood over it went is put away: a menu hidden
    /// under another sheet does not come back.
    pub fn unhide_menu(&mut self) {
        if self.sheets.first().is_some_and(|s| s.is_menu()) {
            self.sheets.remove(0);
        }
    }

    /// The menu of the top app bar standing, if one does.
    #[must_use]
    pub fn menu(&self) -> Option<FrameSheet> {
        self.sheets.iter().copied().find(|s| s.is_menu())
    }

    /// Which child holds the camera, if one does.
    pub fn camera(&self) -> Option<Holder> {
        self.camera
    }

    /// Records which child holds the camera.
    pub fn hold_camera(&mut self, holder: Option<Holder>) {
        self.camera = holder;
    }
}

#[cfg(test)]
mod tests {
    use super::Nav;

    /// Invariant: A flow that ends lands on the page it was first begun from, though it was opened again from another page while it was still behind (a search, Files, a wallet's card), and neither the flow nor what was opened between them is still on the way back; a flow begun afresh after it ended lands on its new page, and with nothing kept the end is Back.
    /// Regression: The end goes back one page and lands on the page it was resumed from (Sign begun from Home's search, opened again from Tools, lands on Tools), or the first page is kept after the flow ended.
    /// Owner: app
    #[test]
    fn a_flow_ends_on_the_page_it_was_first_begun_from() {
        let (home, sign, files, tools) = (0u8, 1, 2, 3);
        let mut nav = Nav::new(home);
        nav.open(sign);
        nav.open(files);
        nav.open(home);
        nav.open(tools);
        nav.open(sign);
        assert_eq!((nav.behind(), nav.leave_to()), (Some(tools), Some(home)));
        assert_eq!(nav.leave(), Some(sign));
        assert_eq!(nav.shown(), home);
        assert!(
            !nav.can_back(),
            "what was opened between them and the flow are dropped"
        );
        nav.open(files);
        nav.open(sign);
        assert_eq!(nav.leave_to(), Some(files), "begun afresh from Files");
        nav.leave();
        assert_eq!(nav.shown(), files);
        nav.open(tools);
        nav.back();
        nav.back();
        assert_eq!(nav.leave_to(), None);
        assert_eq!(nav.leave(), None, "Home has nothing behind");
    }

    /// Invariant: Home opened empties the way back and what Forward would reopen; a flow in progress then, resumed from another page, ends on the page it was first begun from while that page is behind it (Home, or a page opened since), else on the page behind; a flow ended and begun afresh after Home lands on its new first page.
    /// Regression: Back from Home goes on to the pages seen before it, or a flow begun from Home and resumed after it ends on the page it was resumed from, or a flow ended before Home keeps its old first page when begun afresh.
    /// Owner: app
    #[test]
    fn home_empties_the_way_back() {
        let (home, sign, files, tools) = (0u8, 1, 2, 3);
        let mut nav = Nav::new(home);
        nav.open(tools);
        nav.open(sign);
        nav.open(files);
        nav.back();
        assert_eq!(nav.open(home), Some(sign));
        assert!(
            !nav.can_back() && !nav.can_forward(),
            "Home empties the way back"
        );
        assert_eq!(nav.back(), None);
        nav.open(files);
        nav.open(sign);
        assert_eq!(
            nav.leave_to(),
            Some(files),
            "begun from Tools, which Home took off the way back: the page behind"
        );
        nav.open(home);
        nav.open(files);
        assert_eq!(nav.behind(), Some(home));
        nav.open(tools);
        nav.open(sign);
        assert_eq!(nav.leave_to(), Some(tools));
        nav.leave();
        assert_eq!(nav.shown(), tools);
        nav.open(home);
        nav.open(sign);
        assert_eq!(nav.leave_to(), Some(home), "begun afresh from Home");
    }

    /// Invariant: Going back to a page behind for good drops what was opened after it: the way back stands as it did when that page was shown, and Forward reopens nothing.
    /// Regression: An Unlock or a vault made on the way stayed on the trail, so Back from the page that asked opened Vaults again (main 3f3b64116)
    /// Owner: app
    #[test]
    fn returning_to_a_page_drops_what_was_gone_to_on_the_way() {
        let (home, tool, vaults, create) = (0u8, 1, 2, 3);
        let mut nav = Nav::new(home);
        nav.open(tool);
        nav.open(vaults);
        nav.open(create);
        assert_eq!(nav.return_to(tool), Some(create));
        assert_eq!((nav.shown(), nav.behind()), (tool, Some(home)));
        assert!(!nav.can_forward());
        assert_eq!(nav.return_to(create), None, "not behind");
    }
}
