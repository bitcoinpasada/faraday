//! What the device app and the online app share (09 §4.6).

use faraday_kernel::{Frame, FrameSheet, Public, Show, View};
use faraday_port::values::Anchor;
use faraday_present::Present;
use faraday_templates::screen::FrameModel;

use crate::{Page, Press, State};

pub use faraday_power::FailedModel;

/// The models of the frame sheets of the features this composite holds directly (06 §4.4).
pub enum FrameSheetModel<'s> {
    /// The power sheet.
    Power(faraday_power::Model<'s>),
    /// The devices sheet.
    Devices(faraday_devices::Model<'s>),
    /// The guide sheet.
    Guide(Box<faraday_guide_sheet::Model<'s>>),
}

/// The model of the frame sheet that is open, and of the frame around the page.
pub fn frame_model<'s>(
    _state: &'s State,
    _frame: &'s Frame<Page>,
    _view: &View<'s>,
    _show: &Show<'s>,
) -> FrameModel<'s, Press> {
    todo!()
}

/// The frame sheets of the stack, each with its anchor, the lowest first (06 §4.4). `stack` is
/// the frame's, the top sheet first. The power feature's four sheets are one model: its state
/// says which is on show.
pub fn sheets<'s>(
    state: &'s State,
    stack: &[FrameSheet],
    view: &View<'s>,
    show: &Show<'s>,
) -> Vec<(Anchor, FrameSheetModel<'s>)> {
    let mut out = Vec::new();
    let mut power_shown = false;
    for sheet in stack.iter().rev() {
        match sheet {
            FrameSheet::Lock | FrameSheet::LockAsk | FrameSheet::IdleWarn | FrameSheet::Power => {
                if let (false, Some(which)) = (power_shown, state.power.sheet()) {
                    power_shown = true;
                    out.push((
                        which.anchor(),
                        FrameSheetModel::Power(faraday_power::Power::present(
                            &state.power,
                            view,
                            show,
                        )),
                    ));
                }
            }
            FrameSheet::Guide => {
                let model = faraday_guide_sheet::GuideSheet::present(&state.guide, view, show);
                if model.is_open() {
                    out.push((
                        faraday_guide_sheet::ANCHORS[0],
                        FrameSheetModel::Guide(Box::new(model)),
                    ));
                }
            }
            FrameSheet::Devices => out.push((
                faraday_devices::ANCHORS[0],
                FrameSheetModel::Devices(faraday_devices::Devices::present_devices(
                    &state.devices,
                    view,
                    show,
                )),
            )),
            FrameSheet::NewInput => out.push((
                faraday_devices::ANCHORS[1],
                FrameSheetModel::Devices(faraday_devices::Devices::present_input(
                    &state.devices,
                    view,
                    show,
                )),
            )),
            // The ⋮ menu is the product's: the screen template draws it from the bar's model.
            FrameSheet::Menu => {}
            // The other kinds' sheets are not built.
            _ => todo!(),
        }
    }
    out
}

/// Every child that may hold a secret, for the leak crate's exhaustive match (07 TS18).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Child {
    /// The Home page.
    Home,
    /// The power sheet.
    Power,
    /// The devices sheet.
    Devices,
    /// The scan feature.
    Scan,
    /// The guide sheet the frame holds.
    GuideSheet,
    /// The New key feature.
    KeyGen,
    /// The randomness feature.
    Randomness,
    /// The codex32 shares feature.
    CodexShares,
    /// The Add a key feature.
    AddKey,
    /// The Krux feature.
    Krux,
    /// The BIP-85 feature.
    Bip85,
    /// The Convert feature.
    Convert,
    /// The vanity feature.
    Vanity,
    /// The secure boot feature.
    SecureBoot,
    /// The wallets feature.
    Wallets,
    /// The Create feature.
    Create,
    /// The Restore feature.
    Restore,
    /// The seeds feature.
    Seeds,
    /// The public files feature.
    PublicFiles,
    /// The core import feature.
    CoreImport,
    /// The addresses feature.
    Addresses,
    /// The silent payments feature.
    Silent,
    /// The backup feature.
    Backup,
    /// The backup flow, which shows a seed or a wallet to be written down.
    BackupFlow,
    /// The list of backups the person can open.
    BackupsList,
    /// The spend backup feature.
    SpendBackup,
    /// The Spend feature.
    Spend,
    /// The Decode feature.
    Decode,
    /// The messages feature.
    Messages,
    /// The seed checks feature.
    SeedChecks,
    /// The calculators feature.
    Calculators,
    /// The Lightning feature.
    Lightning,
    /// The OTS check feature.
    OtsCheck,
    /// The boot import feature.
    BootImport,
    /// The stick visit feature.
    StickVisit,
    /// The zeroing feature.
    Zeroing,
}
