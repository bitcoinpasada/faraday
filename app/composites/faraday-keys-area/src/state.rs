use faraday_kernel::{AtLock, Carried, Ctx, Feature};

use crate::asked::Asked;

/// Whether a child is built: its `update`, `notice`, `refuses` and `carry` are no longer stubs.
/// A child that is not built is told nothing and answers nothing, so no message or notice of
/// its reaches a `todo!()`; the ticket that builds a child sets its line to `true` (09 §4.6).
pub(crate) mod built {
    pub(crate) const KEYGEN: bool = true;
    pub(crate) const RANDOMNESS: bool = true;
    pub(crate) const CODEX_SHARES: bool = true;
    pub(crate) const ADD_KEY: bool = true;
    pub(crate) const KRUX: bool = true;
    pub(crate) const BIP85: bool = true;
    pub(crate) const CONVERT: bool = true;
    pub(crate) const VANITY: bool = true;
}

/// What New key opens on once the entries it holds are let go.
#[derive(faraday_kernel::Public, Copy, PartialEq, Eq)]
pub(crate) enum Reopens {
    /// Make a new wallet's codex32 slot.
    Codex32Slot,
    /// Make SLIP-39 shares, from its own tile.
    Shares,
    /// Make codex32 shares, from its own tile.
    Codex32,
    /// Make codex32 shares on the strings Add a key holds: what they make, and the strings in all
    /// chosen before.
    Given(faraday_add_key::More, u8),
}

/// The area's state.
#[derive(AtLock)]
pub struct State {
    #[lock(kept)]
    pub(crate) keygen: faraday_keygen::State,
    #[lock(kept)]
    pub(crate) randomness: faraday_randomness::State,
    #[lock(kept)]
    pub(crate) codex_shares: faraday_codex_shares::State,
    #[lock(kept)]
    pub(crate) add_key: faraday_add_key::State,
    #[lock(kept)]
    pub(crate) krux: faraday_krux::State,
    /// The Krux tool's dice entry, its rolls and roller: apart from Add randomness's page, whose
    /// batch, focus and camera are its own.
    #[lock(kept)]
    pub(crate) krux_dice: faraday_randomness::State,
    /// The sheet that opens a Krux code over any page: a flow of its own that never leaves its
    /// Read step, so what it asks comes back to it and not to the tool.
    #[lock(kept)]
    pub(crate) krux_sheet: faraday_krux::State,
    /// The page the sheet's code is opened for.
    #[lock(public)]
    pub(crate) krux_for: crate::KruxFor,
    #[lock(kept)]
    pub(crate) bip85: faraday_bip85::State,
    #[lock(kept)]
    pub(crate) convert: faraday_convert::State,
    #[lock(kept)]
    pub(crate) vanity: faraday_vanity::State,
    #[lock(kept)]
    pub(crate) secure_boot: faraday_secure_boot::State,
    /// The reveal and the scan in flight, and which child asked each.
    #[lock(kept)]
    pub(crate) asked: Asked,
    /// Add randomness holds the camera (06 §6.2): the camera's facts go to it while it does.
    #[lock(public)]
    pub(crate) camera: bool,
    /// New key was asked for another way while it held entries of its own: the flow's Cancel
    /// asks, and its Discard opens New key that way (`main`'s `keygen_reopen_asks`).
    #[lock(public)]
    pub(crate) reopens: Option<Reopens>,
    /// The identifiers of the codex32 sets the backup in progress places, as the parent, which
    /// holds the wallets area too, last lent them.
    #[lock(public)]
    pub(crate) planned: Vec<[u8; 4]>,
}

impl State {
    /// The parent's word of the identifiers the backup in progress places, before each message:
    /// what makes a codex32 set here takes none of them.
    pub fn plan_carries(&mut self, identifiers: Vec<[u8; 4]>) {
        self.planned = identifiers;
    }

    /// New key's state.
    #[must_use]
    pub fn keygen(&self) -> &faraday_keygen::State {
        &self.keygen
    }

    /// The guide's section of the step the page on show stands at: New key's step, none where
    /// the page is no flow with a section for it.
    #[must_use]
    pub fn guide_part(&self, page: crate::Page) -> Option<&'static str> {
        match page {
            crate::Page::KeyGen => self.keygen.guide_part(),
            crate::Page::Bip85 => self.bip85.guide_part(),
            crate::Page::Convert => self.convert.guide_part(),
            crate::Page::Vanity => self.vanity.guide_part(),
            crate::Page::KefTool => self.krux.guide_part(),
            _ => None,
        }
    }

    /// Add a key's state.
    #[must_use]
    pub fn add_key(&self) -> &faraday_add_key::State {
        &self.add_key
    }

    /// Whether the scan in flight is Add a key's own or New key's: a seed, a share or a Krux code
    /// it reads is routed by its kind.
    #[must_use]
    pub fn key_scans(&self) -> bool {
        self.asked.key_scans()
    }

    /// Convert a seed's state.
    #[must_use]
    pub fn convert(&self) -> &faraday_convert::State {
        &self.convert
    }

    /// Whether the sheet that opens a Krux code is up.
    #[must_use]
    pub fn krux_sheet_up(&self) -> bool {
        faraday_krux::up(&self.krux_sheet)
    }

    /// Whether the page's keys go to the dice entry on the Krux tool's card: to its number of
    /// rolls. Its boxes take their keys by their own route; these are the ones no box took.
    #[must_use]
    pub fn krux_rolling(&self) -> bool {
        self.krux.inner().rolling() && self.krux_dice.count_typed()
    }

    /// The Secure Boot keys sheet's state.
    #[must_use]
    pub fn secure_boot(&self) -> &faraday_secure_boot::State {
        &self.secure_boot
    }

    /// The codex32 worksheet's state.
    #[must_use]
    pub fn codex_shares(&self) -> &faraday_codex_shares::State {
        &self.codex_shares
    }

    /// Every child started from what the last build carried; what a child's start tells is
    /// nothing yet.
    pub(crate) fn start(carried: &mut Carried, cx: &Ctx<'_>) -> State {
        State {
            keygen: <faraday_keygen::KeyGen as Feature>::start(carried, cx).0,
            randomness: <faraday_randomness::Randomness as Feature>::start(carried, cx).0,
            codex_shares: <faraday_codex_shares::CodexShares as Feature>::start(carried, cx).0,
            add_key: <faraday_add_key::AddKey as Feature>::start(carried, cx).0,
            krux: <faraday_krux::Krux as Feature>::start(carried, cx).0,
            // The roller is Faraday Demo's, in Practice (`main`'s `set_roller_offered`).
            krux_dice: faraday_randomness::State::new(faraday_randomness::Offers {
                pointer_keys: false,
                roller: cx.view.mode.online,
            }),
            krux_sheet: <faraday_krux::Krux as Feature>::start(carried, cx).0,
            krux_for: crate::KruxFor::default(),
            bip85: <faraday_bip85::Bip85 as Feature>::start(carried, cx).0,
            convert: <faraday_convert::Convert as Feature>::start(carried, cx).0,
            vanity: <faraday_vanity::Vanity as Feature>::start(carried, cx).0,
            secure_boot: <faraday_secure_boot::SecureBoot as Feature>::start(carried, cx).0,
            asked: Asked::default(),
            camera: false,
            reopens: None,
            planned: Vec::new(),
        }
    }
}
