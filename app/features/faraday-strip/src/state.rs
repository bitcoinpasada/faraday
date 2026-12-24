use faraday_kernel::{AtLock, Public, WalletId};

/// The strip's menus, each opening up from its control.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Menu {
    /// The preview sizes.
    Size,
    /// The sticks the strip's width left no room for, one row each.
    Sticks,
    /// Load samples' sheet: the sample wallets and keys to tick, and Load ticked.
    Samples,
    /// The screen's practice aids the strip's width left no room for, and Samples where it is
    /// narrowest (DESKTOP-HOST §3).
    More,
    /// How many rolls a click of the computer's die makes, on a step that shows the die
    /// (DESKTOP-HOST §3.2).
    Rolls,
}

/// A row of the Samples sheet: a wallet's or a key's place in its list.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Pick {
    /// The wallet at this place in the list.
    Wallet(u8),
    /// The key at this place in the list.
    Key(u8),
}

/// One sample on the sheet: its place in the samples, whether it is ticked and whether the
/// session holds it already (a loaded row stands ticked and takes no press).
#[derive(Public, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) sample: usize,
    pub(crate) ticked: bool,
    pub(crate) loaded: bool,
}

/// What Load ticked has sent and not yet had answered, and what it has added so far.
#[derive(Public)]
pub(crate) struct Tally {
    pub(crate) pending: usize,
    pub(crate) wallets: usize,
    pub(crate) keys: usize,
    /// The first wallet this load added: the one shown when it ends.
    pub(crate) first: Option<WalletId>,
}

/// What the strip keeps: the open menu, the preview size, the sheet's rows and a load under way.
/// All of it public data (the samples are built in), so a lock leaves it.
#[derive(AtLock)]
pub struct State {
    #[lock(public)]
    menu: Option<Menu>,
    /// The preview chosen, in dp; none is the window.
    #[lock(public)]
    preview: Option<(u16, u16)>,
    /// How far the strip's row is scrolled sideways, dp.
    #[lock(public)]
    scroll: u16,
    /// How many times the arrows have asked the row to move: a new ask moves it, a finger's
    /// drag between asks does not.
    #[lock(public)]
    scrolled: u32,
    /// The last menu that was open: its rows stay drawn while it fades out.
    #[lock(public)]
    kept: Option<Menu>,
    /// The window has the keyboard; it opens with it.
    #[lock(public)]
    focused: bool,
    /// A file is dragged over the window.
    #[lock(public)]
    dragged: bool,
    #[lock(public)]
    wallets: Vec<Row>,
    #[lock(public)]
    keys: Vec<Row>,
    /// A load under way: what it has sent and had answered. The wallets' descriptions are read
    /// first, by the load's job; the rows stay for the keys until they come back.
    #[lock(public)]
    tally: Option<Tally>,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            menu: None,
            preview: None,
            scroll: 0,
            scrolled: 0,
            kept: None,
            focused: true,
            dragged: false,
            wallets: Vec::new(),
            keys: Vec::new(),
            tally: None,
        }
    }

    /// The menu that is open.
    #[must_use]
    pub fn menu(&self) -> Option<Menu> {
        self.menu
    }

    /// The preview chosen, in dp; none is the window itself.
    #[must_use]
    pub fn preview(&self) -> Option<(u16, u16)> {
        self.preview
    }

    /// How far the strip's row is scrolled sideways, dp.
    #[must_use]
    pub fn scroll(&self) -> u16 {
        self.scroll
    }

    /// Which ask of the arrows `scroll` is: 0 before any.
    #[must_use]
    pub fn scrolled(&self) -> u32 {
        self.scrolled
    }

    /// The window has the keyboard.
    #[must_use]
    pub fn focused(&self) -> bool {
        self.focused
    }

    /// A file is dragged over the window.
    #[must_use]
    pub fn dragged(&self) -> bool {
        self.dragged
    }

    pub(crate) fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    pub(crate) fn set_dragged(&mut self, dragged: bool) {
        self.dragged = dragged;
    }

    /// The menu to draw: the open one, else the last one while it fades out.
    #[must_use]
    pub fn menu_drawn(&self) -> Option<Menu> {
        self.menu.or(self.kept)
    }

    pub(crate) fn set_scroll(&mut self, scroll: u16) {
        self.scroll = scroll;
        self.scrolled = self.scrolled.wrapping_add(1).max(1);
    }

    pub(crate) fn set_menu(&mut self, menu: Option<Menu>) {
        if menu.is_some() {
            self.kept = menu;
        }
        self.menu = menu;
    }

    pub(crate) fn set_preview(&mut self, preview: Option<(u16, u16)>) {
        self.preview = preview;
    }

    pub(crate) fn wallets(&self) -> &[Row] {
        &self.wallets
    }

    pub(crate) fn keys(&self) -> &[Row] {
        &self.keys
    }

    pub(crate) fn set_rows(&mut self, wallets: Vec<Row>, keys: Vec<Row>) {
        self.wallets = wallets;
        self.keys = keys;
    }

    /// The rows, taken: the sheet is done with them.
    pub(crate) fn take_rows(&mut self) -> (Vec<Row>, Vec<Row>) {
        (
            std::mem::take(&mut self.wallets),
            std::mem::take(&mut self.keys),
        )
    }

    /// Whether any row of the sheet is ticked.
    #[must_use]
    pub fn any_ticked(&self) -> bool {
        self.wallets.iter().chain(&self.keys).any(|r| r.ticked)
    }

    /// Ticks or unticks a row, unless the session holds it already.
    pub(crate) fn tick(&mut self, pick: Pick) {
        let row = match pick {
            Pick::Wallet(i) => self.wallets.get_mut(usize::from(i)),
            Pick::Key(i) => self.keys.get_mut(usize::from(i)),
        };
        if let Some(r) = row.filter(|r| !r.loaded) {
            r.ticked = !r.ticked;
        }
    }

    /// Select all while none is ticked, else Unselect all: every row not loaded.
    pub(crate) fn tick_all(&mut self) {
        let on = !self.any_ticked();
        for r in self.wallets.iter_mut().chain(&mut self.keys) {
            r.ticked = on && !r.loaded;
        }
    }

    pub(crate) fn tally(&mut self) -> &mut Option<Tally> {
        &mut self.tally
    }

    /// A load is under way.
    pub(crate) fn loading(&self) -> bool {
        self.tally.is_some()
    }
}
