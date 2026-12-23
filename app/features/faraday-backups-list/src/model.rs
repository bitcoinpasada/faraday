use faraday_kernel::{FileId, WalletId};
use faraday_organisms::session_pane::SessionPaneModel;
use faraday_present::SessionPress;
use faraday_strings::EN;
use faraday_templates::panes::{Left, Mode, Narrow, Panes, Tile};
use faraday_text::Text;

use crate::entries::Entry;

/// What `present` works out for the screen (04 §2): every wallet known, and the one shown.
pub struct Model<'s> {
    /// The wallets of the list.
    pub entries: Vec<Entry>,
    /// The wallet shown, as an index into `entries`, held to the list.
    pub at: usize,
    /// The words the page draws (the page names no string).
    pub words: Words,
    /// Which of the page's ways in have their child built.
    pub ways: crate::Ways,
    /// The wallet shown, where it is loaded: what Open the wallet, Back up and a place act on.
    pub wallet: Option<WalletId>,
    /// Its backup was left part way: Back up reads Continue.
    pub part_way: bool,
    /// The locked vault that holds the wallet shown: its file, where Files has one, and its name.
    pub unlock: Option<(Option<FileId>, Text)>,
    /// Whether the wallet's detail stands in the menu pane in place of the list.
    pub open: bool,
    /// The panes the page declares (`docs/HUB-LAYOUT.md` §1).
    pub(crate) panes: Panes,
    /// The session pane at the left, in this page's press, which the frame fills in.
    pub(crate) session: Option<SessionPaneModel<'s, crate::Press>>,
}

/// The page's words: fixed labels, and the two made from what is shown.
pub struct Words {
    pub wallet: &'static str,
    pub no_plan: &'static str,
    pub no_wallet: &'static str,
    pub open_wallet: &'static str,
    pub back_up: &'static str,
    /// Back up's label for a backup left part way.
    pub carry_on: &'static str,
    pub make: &'static str,
    pub restore: &'static str,
    /// Back from a wallet's detail to the list.
    pub back: &'static str,
    /// What the bar's Back chevron names while the detail stands over the list: "Backups" and
    /// "Back to Backups".
    pub back_name: Text,
    pub back_phrase: Text,
    pub previous: &'static str,
    pub next: &'static str,
    /// "Wallet 2 of 3".
    pub count: Text,
    /// "Unlock Main", for the wallet shown when a locked vault holds it.
    pub unlock: Option<Text>,
}

impl Model<'_> {
    /// The model of `entries` with the wallet at `at` shown, held to the list.
    pub(crate) fn of(entries: Vec<Entry>, at: usize, ways: crate::Ways) -> Model<'static> {
        let at = at.min(entries.len().saturating_sub(1));
        let words = Words {
            wallet: EN.backups_wallet,
            no_plan: EN.backups_no_backup_plan,
            no_wallet: EN.backups_no_wallet,
            open_wallet: EN.backups_open_wallet,
            back_up: EN.backups_back_up,
            carry_on: EN.backup_flow_continue,
            make: EN.start_make_a_new_wallet,
            restore: EN.start_restore_an_existing,
            back: EN.tip_back,
            back_name: Text::of(EN.compact_backups),
            back_phrase: Text::fill(EN.bar_back_to, &[EN.compact_backups]),
            previous: EN.backups_previous,
            next: EN.backups_next,
            count: Text::fill(
                EN.backups_wallet_count,
                &[
                    Text::num(at as u64 + 1).as_str(),
                    Text::num(entries.len() as u64).as_str(),
                ],
            ),
            unlock: entries
                .get(at)
                .and_then(|e| e.unlock.as_ref())
                .map(|v| Text::fill(EN.step_unlock, &[v.as_str()])),
        };
        Model {
            entries,
            at,
            words,
            ways,
            wallet: None,
            part_way: false,
            unlock: None,
            open: false,
            panes: Panes {
                left: Left::Session(Mode::Page),
                tile: Tile::Card,
                narrow: Narrow::OneColumn,
                tile_scroll: crate::TILE_SCROLL,
            },
            session: None,
        }
    }
}

impl<'s> Model<'s> {
    /// The same model with the wallet's detail open in the menu pane, or the list.
    #[must_use]
    pub(crate) fn opened(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// The frame fills the session pane in: what the session owner built, in this page's press,
    /// with the rows of the mode the page's panes declare.
    pub fn fill_session(&mut self, pane: SessionPaneModel<'s, SessionPress>) {
        let Left::Session(mode) = self.panes.left;
        self.session = Some(pane.map(crate::Press::Session).in_mode(mode));
    }
}
