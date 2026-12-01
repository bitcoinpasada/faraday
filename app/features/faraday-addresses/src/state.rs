use faraday_kernel::{AtLock, Waiting};
use faraday_text_field::{Rules, State as Field};

use crate::explore::Explore;
use crate::explore::state::MakeWhy;
use crate::list::Listed;
use crate::look::Look;
use crate::{FIELD_MAX, Why};

/// What Check an address holds: the text in its field (typed, pasted or scanned; it may be a
/// secret mistyped, so a lock wipes it) and what the check made of it.
#[derive(AtLock)]
pub struct State {
    #[lock(typed)]
    field: Field,
    /// Why the text was not checked, under the field.
    #[lock(public)]
    refusal: Option<Why>,
    /// Why a wallet of the find's account was not made, before the session was asked.
    #[lock(public)]
    make_why: Option<MakeWhy>,
    /// Whether the address was not searched for want of a wallet.
    #[lock(public)]
    load_first: bool,
    /// The check under way or done: where a look further goes on.
    #[lock(public)]
    look: Option<Look>,
    /// The addresses of a file that held several.
    #[lock(public)]
    list: Option<Listed>,
    /// The file asked for.
    #[lock(public)]
    file_ask: Waiting,
    /// The clipboard asked for.
    #[lock(public)]
    paste_ask: Waiting,
    /// The look further under way.
    #[lock(public)]
    look_ask: Waiting,
    /// The wallet made of a find's account.
    #[lock(public)]
    way_ask: Waiting,
    /// Explore: its key, path, search, eyes and made wallet.
    #[lock(typed)]
    explore: Explore,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            field: Field::new(Rules::any().capped(FIELD_MAX)),
            refusal: None,
            make_why: None,
            load_first: false,
            look: None,
            list: None,
            file_ask: Waiting::default(),
            paste_ask: Waiting::default(),
            look_ask: Waiting::default(),
            way_ask: Waiting::default(),
            explore: Explore::new(),
        }
    }

    pub(crate) fn field(&self) -> &Field {
        &self.field
    }

    pub(crate) fn field_mut(&mut self) -> &mut Field {
        &mut self.field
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

    pub(crate) fn refusal(&self) -> Option<Why> {
        self.refusal
    }

    pub(crate) fn load_first(&self) -> bool {
        self.load_first
    }

    pub(crate) fn look(&self) -> Option<&Look> {
        self.look.as_ref()
    }

    pub(crate) fn look_mut(&mut self) -> Option<&mut Look> {
        self.look.as_mut()
    }

    pub(crate) fn list(&self) -> Option<&Listed> {
        self.list.as_ref()
    }

    pub(crate) fn list_mut(&mut self) -> Option<&mut Listed> {
        self.list.as_mut()
    }

    pub(crate) fn make_why(&self) -> Option<&MakeWhy> {
        self.make_why.as_ref()
    }

    pub(crate) fn set_make_why(&mut self, why: MakeWhy) {
        self.make_why = Some(why);
    }

    pub(crate) fn clear_refusal(&mut self) {
        self.refusal = None;
        self.make_why = None;
    }

    pub(crate) fn refuse(&mut self, why: Why) {
        self.refusal = Some(why);
    }

    pub(crate) fn set_load_first(&mut self) {
        self.load_first = true;
    }

    pub(crate) fn set_look(&mut self, look: Look) {
        self.look = Some(look);
    }

    pub(crate) fn set_list(&mut self, list: Listed) {
        self.list = Some(list);
    }

    pub(crate) fn file_ask(&mut self) -> &mut Waiting {
        &mut self.file_ask
    }

    pub(crate) fn paste_ask(&mut self) -> &mut Waiting {
        &mut self.paste_ask
    }

    pub(crate) fn way_ask(&mut self) -> &mut Waiting {
        &mut self.way_ask
    }

    pub(crate) fn look_ask(&mut self) -> &mut Waiting {
        &mut self.look_ask
    }

    /// What was checked and found is forgotten, as the text changes. Whether a look further was
    /// under way: its answer is dropped and the caller stops the job.
    pub(crate) fn forget(&mut self) -> bool {
        self.refusal = None;
        self.make_why = None;
        self.load_first = false;
        self.list = None;
        self.look = None;
        let under_way = self.look_ask.live();
        self.look_ask.forget();
        // A late answer to a Make is not worded in the next check.
        self.way_ask.forget();
        under_way
    }

    /// The page left: the text and everything asked for are gone. Whether a look further was under
    /// way, and whether Explore's search was.
    pub(crate) fn left(&mut self) -> (bool, bool) {
        let explore_under_way = self.explore.left();
        let under_way = self.forget();
        self.file_ask.forget();
        self.paste_ask.forget();
        self.way_ask.forget();
        *self = State {
            file_ask: self.file_ask.clone(),
            paste_ask: self.paste_ask.clone(),
            look_ask: self.look_ask.clone(),
            way_ask: self.way_ask.clone(),
            explore: std::mem::replace(&mut self.explore, Explore::new()),
            ..State::new()
        };
        (under_way, explore_under_way)
    }
}
