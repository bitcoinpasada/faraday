//! What a press on a row of the session pane names. The pane is the session owner's and a page
//! shows it in its own press, which carries this one (`Press::Session`); the pane's model is
//! generic over its press, so the page's press holds what the owner built.

use faraday_kernel::{
    FileId, KeyId, Line, Public, Refused, SelfTest, Show, Tool, View, WalletId, Worded,
};
use faraday_organisms::{Laid, Placement, Pressed};
use faraday_port::values::Typed;
use faraday_text::Text;

/// What a press on the session pane sends. The session answers none of them: the frame routes
/// each to the feature that opens what it names (the key's, the wallet's, Files), and keeps where
/// the page stood.
#[derive(Clone, PartialEq, Pressed)]
pub enum SessionPress {
    /// A key's row: open the key's details in the page's second pane, or close them when they
    /// stand open.
    Key(KeyId),
    /// An offer of an open key's details: open the tool with the key, by its fingerprint, picked.
    Use(Tool, [u8; 4]),
    /// A wallet's row: open the wallet.
    Wallet(WalletId),
    /// The Files row of the Waiting band.
    Files,
    /// A wallet row's Add a key: open Add a key, which takes any key.
    AddKey,
    /// A waiting PSBT's Sign: open the PSBT in Spend.
    Sign(FileId),
    /// The Backups row of the Wallets group: open the backups list.
    Backups,
    /// A key row's Make a wallet (the compact box, `docs/SESSION-PANE.md` §3): open Make a new
    /// wallet with the key, by its fingerprint, in its slot.
    MakeWallet([u8; 4]),
    /// An Electrum key's details' Load its Electrum wallet (`docs/INTEROP.md` §5): add the
    /// single-key wallet Electrum makes from the key's seed type, the key by its fingerprint.
    ElectrumWallet([u8; 4]),
    /// The compact box's All keys row: open Wallets, where the keys are listed.
    AllKeys,
    /// The one search's field or one of its results (it is the frame's, on every menu page).
    Search(SearchPress),
    /// Where the menu page stood beside the pane (the pane container's `Laid::Placed`): the
    /// frame's navigation keeps a page that stood side by side, and every page after it stands
    /// so until Home is shown (`docs/HUB-LAYOUT.md` §3).
    Placed(Laid),
}

impl SessionPress {
    /// Why the press is refused now: Add a key waits while keys cannot be loaded (the one gate
    /// the row's button is drawn from and the frame answers by, 04 V11).
    #[must_use]
    pub fn refuses(&self, view: &View<'_>) -> Option<SessionRefusal> {
        match self {
            SessionPress::AddKey => {
                if !matches!(view.facts.selftest, SelfTest::Passed) {
                    Some(SessionRefusal::SelfTest)
                } else if !view.facts.may_load_keys() {
                    Some(SessionRefusal::Stick(matches!(
                        view.facts.medium,
                        faraday_port::values::Medium::SdCard
                    )))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// Whether it is a menu page's report that it stood side by side.
    #[must_use]
    pub fn stood_beside(&self) -> bool {
        matches!(self, SessionPress::Placed(Laid::Placed(Placement::Beside)))
    }
}

/// What a press on the one search sends: the field, a key typed in it, or a result. The frame
/// holds the words and answers each; the pages answer none.
#[derive(Clone, PartialEq, Pressed)]
pub enum SearchPress {
    /// The field is pressed: the typing goes to it.
    Focus,
    /// The field's x.
    Clear,
    /// A key typed in the field.
    Key(Typed),
    /// A press on the field landed between this many characters of the words and the rest: the
    /// caret goes there (`KeyFn::placed`, 04 §12.6.7).
    At(usize),
    /// A second press on the field soon after one that placed its caret: all the words are
    /// selected, or, where all were, the caret goes between this many and the rest.
    All(usize),
    /// A drag that began in the field reached this many characters: the selection runs from where
    /// the drag began.
    Drag(usize),
    /// A result: the tool, to open.
    Tool(Tool),
    /// A result: a Settings card, by its place in Settings' list, to open Settings.
    Setting(u8),
    /// A result: a guide word, by its place in the glossary, to open the guide at it.
    Word(u32),
}

/// Why a press on the session pane is refused.
#[derive(Public)]
pub enum SessionRefusal {
    /// The self-test has not passed: keys load once it has.
    SelfTest,
    /// A stick is in the way; true where the medium is a card.
    Stick(bool),
}

impl Worded for SessionRefusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            SessionRefusal::SelfTest => Line::Fixed(s.vault_load_after_selftest),
            SessionRefusal::Stick(card) => Line::Filled(Text::fill(
                s.stick_keys_keys_load,
                &[if *card {
                    s.medium_card_or_stick_inline
                } else {
                    s.medium_stick_inline
                }],
            )),
        }
    }
}

impl Refused for SessionRefusal {}
