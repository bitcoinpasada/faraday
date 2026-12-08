//! What the device app and the online app share (09 §4.6).

use faraday_kernel::{FrameSheet, Public, Show, View};
use faraday_organisms::Shown;
use faraday_port::values::Anchor;
use faraday_present::Present;

use crate::State;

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

/// Guide's model while it stands beside the page, as the pane or the strip: the frame's sheets
/// never hold it, so the product frame asks for it here.
pub struct Beside<'s> {
    model: Box<faraday_guide_sheet::Model<'s>>,
}

impl<'s> Beside<'s> {
    /// Which form the screen template is asked to stand: the pane, or the strip.
    #[must_use]
    pub fn kind(&self) -> faraday_templates::screen::GuideKind {
        if self.model.is_pane() {
            faraday_templates::screen::GuideKind::Pane
        } else {
            faraday_templates::screen::GuideKind::Strip
        }
    }

    /// The model the screen template draws, its presses lifted into the product's by `lift`.
    #[must_use]
    pub fn drawn<R: faraday_organisms::Pressed + 's>(
        self,
        lift: fn(crate::Press) -> R,
    ) -> Box<dyn faraday_present::GuideDrawn<R> + 's> {
        Box::new(Lifted { beside: self, lift })
    }
}

struct Lifted<'s, R> {
    beside: Beside<'s>,
    lift: fn(crate::Press) -> R,
}

impl<R: faraday_organisms::Pressed> faraday_present::GuideDrawn<R> for Lifted<'_, R> {
    fn draw(
        &self,
        ui: &mut faraday_organisms::Ui<'_, R>,
        kind: faraday_templates::screen::GuideKind,
        at: (f32, f32, f32, f32),
    ) {
        let model = &self.beside.model;
        ui.within(self.lift, |ui| {
            ui.within(crate::Press::Guide, |ui| match kind {
                faraday_templates::screen::GuideKind::Pane => {
                    faraday_guide_sheet::GuideSheet::draw_pane(model, ui, at);
                }
                faraday_templates::screen::GuideKind::Strip => {
                    faraday_guide_sheet::GuideSheet::draw_strip(model, ui, at);
                }
            });
        });
    }
}

/// The guide while it stands beside the page (the pane or the strip); none while it is closed or
/// the sheet.
#[must_use]
pub fn guide_beside<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Option<Beside<'s>> {
    let model = faraday_guide_sheet::GuideSheet::present(&state.guide, view, show);
    model.is_beside().then(|| Beside {
        model: Box::new(model),
    })
}

/// The ? on the top app bar: opens the guide at `key`, or puts it away where it stands beside
/// the page. The press names the window as it stands now, so the guide opens as the pane, the
/// strip or the sheet that fits it; `place_free` is false on a page that keeps the supporting
/// pane's place for its own.
#[must_use]
pub fn guide_tool<'s, R: faraday_organisms::Pressed>(
    view: &View<'_>,
    show: &Show<'s>,
    key: &'static str,
    place_free: bool,
    lift: impl Fn(crate::Press) -> R,
) -> Option<faraday_organisms::nav::BarTool<'s, R>> {
    use faraday_templates::screen::GuideFit;
    let fit = faraday_present::help::guide_fit(view);
    let s = show.strings();
    Some(faraday_organisms::nav::BarTool {
        icon: faraday_organisms::Icon::Help.into(),
        tip: Shown::plain(s.tip_guide),
        row: Shown::plain(s.bar_menu_guide),
        press: lift(crate::Press::Guide(faraday_guide_sheet::Press::Open(
            faraday_guide_sheet::Opens {
                key,
                room: faraday_guide_sheet::Room {
                    extra_large: fit == GuideFit::Pane,
                    compact: fit == GuideFit::Sheet,
                    held: false,
                    place_free,
                    narrow: fit == GuideFit::Strip,
                },
            },
        ))),
        lit: false,
        goes: 0,
    })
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
