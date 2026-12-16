//! Where a stick's visit goes back to once the stick is pulled (`main`'s `after_visit` and
//! `for_key`), kept by the app that holds the pages.

use faraday_kernel::{Nav, Public};

/// The page a stick's visit left for Files, shown again when the stick is pulled with Files still
/// shown (FLOWS, "Pulling the stick").
#[derive(Public, PartialEq, Eq)]
pub struct AfterVisit<P: Copy + Eq + Public> {
    /// The page kept.
    page: Option<P>,
    /// The visit is Add a key's: the page kept is the one Add a key was opened from, and it is
    /// dropped as Files is left.
    for_key: bool,
}

impl<P: Copy + Eq + Public> Default for AfterVisit<P> {
    fn default() -> AfterVisit<P> {
        AfterVisit {
            page: None,
            for_key: false,
        }
    }
}

impl<P: Copy + Eq + Public> AfterVisit<P> {
    /// A visit leaves the page shown for Files: what it goes back to is kept. The page itself
    /// where a button on it asked for the visit (`asked`), or where it is a flow a stick may come
    /// into midway ([`crate::Page::returns_after_visit`]); from Add a key, the page Add a key was
    /// opened from. A visit that comes while Files is already shown (a second stick) keeps what
    /// was kept. Answers whether the visit is Add a key's.
    pub fn begin(
        &mut self,
        nav: &Nav<P>,
        device: impl Fn(P) -> Option<crate::Page>,
        asked: bool,
    ) -> bool {
        let shown = nav.shown();
        let page = device(shown);
        if page == Some(crate::Page::FILES) {
            return self.for_key;
        }
        self.for_key = page == Some(crate::Page::Keys(faraday_keys_area::Page::Entry));
        self.page = if self.for_key {
            nav.leave_to()
        } else {
            Some(shown).filter(|_| asked || page.is_some_and(|p| p.returns_after_visit()))
        };
        self.for_key
    }

    /// The page `left` was left for `shown`. Add a key's visit is over once Files is left by any
    /// way but its pull. Answers whether the slot Add a key was begun for waits no more: it waits
    /// while Add a key is shown, and while Files stands for its visit (`main`'s
    /// `leave_visit_return`).
    pub fn left(&mut self, left: crate::Page, shown: Option<crate::Page>) -> bool {
        let entry = crate::Page::Keys(faraday_keys_area::Page::Entry);
        if left == crate::Page::FILES && shown != Some(left) && self.for_key {
            *self = AfterVisit::default();
            return shown != Some(entry);
        }
        left == entry && shown != Some(entry) && !self.for_key
    }

    /// The last stick went: the page to show again, taken; none once Files has been left.
    pub fn pulled(&mut self, on_files: bool) -> Option<P> {
        core::mem::take(self).page.filter(|_| on_files)
    }
}
