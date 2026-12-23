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
    /// The word-list sheet.
    WordList(Box<faraday_word_list::Model<'s>>),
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
            FrameSheet::WordList => {
                let model = faraday_word_list::WordList::present(&state.word_list, view, show);
                if model.is_open() {
                    out.push((
                        faraday_word_list::ANCHORS[0],
                        FrameSheetModel::WordList(Box::new(model)),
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
            // The bar's menus are the screen template's: it draws them from the bar's model.
            FrameSheet::Menu
            | FrameSheet::PowerMenu
            | FrameSheet::ModeMenu
            | FrameSheet::StartMenu => {}
            // The Starter's own sheets (06 §4.4): its product draws them over its own pages, and
            // nothing puts one on a device frame's stack.
            FrameSheet::Restart
            | FrameSheet::Uninstall
            | FrameSheet::LetThrough
            | FrameSheet::How => {}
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

/// Whether the session holds nothing a person loaded: no key, wallet, vault or file, and nothing
/// held or under way (`docs/GUIDE-IN-APP.md` section 4.3).
#[must_use]
pub fn nothing_loaded(view: &View<'_>) -> bool {
    let holds = view.facts.holds;
    !(holds.kept || holds.typed || holds.session)
        && view.session.key_ids().is_empty()
        && view.session.wallets().is_empty()
        && view.session.inbox().is_empty()
        && view.session.outbox().is_empty()
        && view.session.waiting().is_empty()
        && view.vaults.current().is_none()
}

/// The guide key of the Tips page, which Home's fourth first action opens (`docs/guide/tips.md`).
/// It is no page's place: a press names it.
pub const TIPS_KEY: &str = "tips";

/// The guide key of Home: First start while nothing is loaded and no flow is under way, else
/// Home's own page. The one place both Home's own Guide row and the products' key functions read.
#[must_use]
pub fn home_key(view: &View<'_>) -> &'static str {
    if nothing_loaded(view) {
        "first-start"
    } else {
        "home"
    }
}

/// The guide key of a page of the device's areas: the page's lead section (a flow's open step
/// names its own, `StepFlow::guide_part`). An exhaustive match, so a page added fails to build
/// until it names its page.
#[must_use]
pub fn page_key(page: crate::Page, view: &View<'_>) -> &'static str {
    use faraday_checks_area::Page as C;
    use faraday_files_area::Page as F;
    use faraday_keys_area::Page as K;
    use faraday_signing_area::Page as S;
    use faraday_tools_area::Page as T;
    use faraday_wallets_area::Page as W;
    match page {
        crate::Page::Home => home_key(view),
        crate::Page::Keys(K::KeyGen) => "keygen",
        crate::Page::Keys(K::Randomness) => "randomness",
        crate::Page::Keys(K::Entry) => "entry",
        crate::Page::Keys(K::KefTool) => "kef-tool",
        crate::Page::Keys(K::Bip85) => "bip85",
        crate::Page::Keys(K::Convert) => "convert",
        crate::Page::Keys(K::Vanity) => "vanity",
        crate::Page::Wallets(W::WalletsStart) => "wallets-start",
        crate::Page::Wallets(W::Wallets) => "wallets",
        crate::Page::Wallets(W::Create) => "create",
        crate::Page::Wallets(W::Restore) => "restore",
        crate::Page::Wallets(W::CoreWallet) => "core-wallet",
        crate::Page::Wallets(W::Explore) => "explore",
        crate::Page::Wallets(W::CheckAddress) => "check-address",
        crate::Page::Wallets(W::Silent) => "silent",
        crate::Page::Wallets(W::Backup) => "backup",
        crate::Page::Wallets(W::BackupFlow) => "backup-flow",
        crate::Page::Wallets(W::Backups) => "backups",
        crate::Page::Wallets(W::SpendBackup) => "spend-from-backup",
        crate::Page::Signing(S::Spend) => "spend",
        crate::Page::Signing(S::Decode) => "decode",
        crate::Page::Signing(S::NonceCheck) => "nonce-check",
        crate::Page::Signing(S::SignerCheck) => "signer-check",
        crate::Page::Signing(S::Message) => "message",
        crate::Page::Signing(S::CheckMessage) => "check-message",
        crate::Page::Checks(C::Check) => "check",
        crate::Page::Checks(C::SeedCheck) => "seed-check",
        crate::Page::Checks(C::MultisigCheck) => "multisig-check",
        crate::Page::Tools(T::Catalog) => "catalog",
        crate::Page::Tools(T::Tools) => "tools",
        crate::Page::Tools(T::Lightning) => "lightning",
        crate::Page::Tools(T::Invoice) => "invoice",
        crate::Page::Tools(T::OtsCheck) => "ots-check",
        crate::Page::Files(F::Files) => "files",
    }
}

/// The guide key of a vaults page.
#[must_use]
pub fn vaults_key(page: faraday_kernel::vaults::Page) -> &'static str {
    use faraday_kernel::vaults::Page as V;
    match page {
        V::Vaults => "vaults",
        V::CreateVault => "create-vault",
        V::Unlock => "unlock",
        V::Contents => "vault-contents",
        V::Codes => "codes",
    }
}

/// The guide key of a settings page.
#[must_use]
pub fn settings_key(page: faraday_kernel::settings::Page) -> &'static str {
    use faraday_kernel::settings::Page as S;
    match page {
        S::Settings => "settings",
        S::SetTime => "set-time",
    }
}

/// The key the guide opens at: the part's section where it is written, else its place's lead
/// section, else none, which opens the contents (`docs/GUIDE-IN-APP.md` section 1.2). The guide
/// never opens empty.
#[must_use]
pub fn guide_resolve(key: &'static str) -> &'static str {
    if faraday_guide::guide_section(key).is_some() {
        return key;
    }
    let place = key.split('.').next().unwrap_or(key);
    if faraday_guide::guide_section(place).is_some() {
        place
    } else {
        ""
    }
}

/// Where the guide stands for the page on show, in the window as it is now: the one place the ?
/// and the root's follows both read, so they never disagree. `key` is the page's or the step's
/// section (`StepFlow::guide_part`, else the destination's page), `place_free` is false on a
/// page that keeps the supporting pane's place for its own (`State::keeps_pane`).
#[must_use]
pub fn guide_place(
    view: &View<'_>,
    key: &'static str,
    place_free: bool,
) -> faraday_guide_sheet::Place {
    use faraday_templates::screen::GuideFit;
    let fit = faraday_present::help::guide_fit(view);
    faraday_guide_sheet::Place {
        key: faraday_text::Text::of(key),
        how_screen: None,
        how_step: None,
        release: faraday_text::Text::default(),
        room: faraday_guide_sheet::Room {
            extra_large: fit == GuideFit::Pane,
            compact: fit == GuideFit::Sheet,
            held: false,
            place_free,
            narrow: fit == GuideFit::Strip,
        },
    }
}

/// The screen whose How blocks the page at the guide's `key` offers, by the name the blocks list it
/// under: its feature's crate (`docs/CRYPTO-LEARN.md` section 9.2). None where the page works no
/// cryptography of its own.
#[must_use]
pub fn how_screen(key: &str) -> Option<&'static str> {
    Some(match key.split('.').next().unwrap_or(key) {
        "keygen" => "faraday-keygen",
        "randomness" => "faraday-randomness",
        "entry" => "faraday-add-key",
        "kef-tool" => "faraday-krux",
        "bip85" => "faraday-bip85",
        "convert" => "faraday-convert",
        "vanity" => "faraday-vanity",
        "wallets-start" | "wallets" => "faraday-wallets",
        "create" => "faraday-create",
        "restore" => "faraday-restore",
        "core-wallet" => "faraday-core-import",
        "explore" | "check-address" => "faraday-addresses",
        "silent" => "faraday-silent",
        "backup" => "faraday-backup",
        "backup-flow" => "faraday-backup-flow",
        "backups" => "faraday-backups-list",
        "spend-from-backup" => "faraday-spend-backup",
        "spend" => "faraday-spend",
        "decode" | "nonce-check" | "signer-check" => "faraday-decode",
        "message" | "check-message" => "faraday-messages",
        "seed-check" | "multisig-check" => "faraday-seed-checks",
        "tools" => "faraday-calculators",
        "lightning" | "invoice" => "faraday-lightning",
        "ots-check" => "faraday-ots-check",
        "files" => "faraday-files-area",
        "transfer" => "faraday-transfer",
        "vaults" | "create-vault" => "faraday-vault-list",
        "unlock" => "faraday-vault-unlock",
        "vault-contents" => "faraday-vault-contents",
        "codes" => "faraday-totp",
        "settings" => "faraday-settings",
        _ => return None,
    })
}

/// The message that moves an open guide to the page and window as they are now, or none while
/// it holds that place already, is closed or another sheet than its own is over the page. The
/// root sends it after a change of page, of a flow's step or of the window. `release` is the
/// running build as Settings names it, which a How block puts before the code it names.
#[must_use]
pub fn guide_follow(
    state: &State,
    sheets: &[FrameSheet],
    view: &View<'_>,
    key: &'static str,
    place_free: bool,
    release: fn() -> String,
) -> Option<crate::Msg> {
    if sheets.iter().any(|sheet| *sheet != FrameSheet::Guide) {
        return None;
    }
    if !state.guide.open() {
        return None;
    }
    let screen = how_screen(key);
    let mut place = guide_place(view, key, place_free);
    place.how_screen = screen.map(faraday_text::Text::of);
    // Only Spend's blocks are offered from a step on.
    place.how_step = (screen == Some("faraday-spend"))
        .then(|| state.signing.spend_step())
        .flatten();
    state.guide.follows(&place).then(|| {
        place.release = faraday_text::Text::of(&release());
        crate::Msg::Guide(faraday_guide_sheet::Msg::Follow(place))
    })
}

/// What the guide does with a key or the back button where it holds them (06 section 4.4): the
/// sheet over the page takes keys first, and beside the page Escape, the back key and the help key
/// put the pane away. Find's typing comes by its own route once it is pressed; on the sheet it
/// takes typing before that too.
#[must_use]
pub fn guide_keys(
    state: &State,
    sheets: &[FrameSheet],
    input: &faraday_port::event::Input,
) -> Option<crate::Msg> {
    use faraday_guide_sheet::Msg as G;
    use faraday_port::event::{Input, Key};
    let guide = &state.guide;
    let sheet = sheets.first() == Some(&FrameSheet::Guide);
    let pane = sheets.is_empty() && guide.pane_shown();
    if !sheet && !pane {
        return None;
    }
    let typing = guide.on_contents() && sheet;
    let msg = match input {
        Input::Key(Key::Char(c)) if typing => G::Typed(*c),
        Input::Key(Key::Backspace) if typing => G::Erase,
        // The help key puts the guide away where it stands, as the ? does beside the page and
        // Done does on the sheet.
        Input::Key(Key::Help) => G::Press(faraday_guide_sheet::Press::Close),
        Input::Key(Key::Escape) if pane || guide.find_typed() => G::Escape,
        Input::Key(Key::Escape) | Input::Back => G::Cancel,
        _ => return None,
    };
    Some(crate::Msg::Guide(msg))
}

/// What the word list does with a key or the back button while its sheet is the top one: every key
/// is the sheet's (06 section 4.4), so none reaches the page under it. Characters and Backspace go
/// into the search, Escape and Back put the sheet away, and the other keys and the mouse's forward
/// button are taken and do nothing (the arrows scroll the rows, which the frame does before the
/// root hears them). Tab and Shift-Tab stay with the focus ring over the sheet.
#[must_use]
pub fn word_list_keys(
    sheets: &[FrameSheet],
    input: &faraday_port::event::Input,
) -> Option<crate::Msg> {
    use faraday_port::event::{Input, Key};
    use faraday_word_list::Msg as W;
    if sheets.first() != Some(&FrameSheet::WordList) {
        return None;
    }
    let msg = match input {
        Input::Key(Key::Char(c)) => W::Typed(*c),
        Input::Key(Key::Backspace) => W::Erase,
        Input::Key(Key::Escape) | Input::Back => W::Cancel,
        Input::Key(Key::Tab | Key::BackTab) => return None,
        Input::Key(_) | Input::Forward => W::Taken,
        _ => return None,
    };
    Some(crate::Msg::WordList(msg))
}

/// What the help key (F1) does where no sheet stands over the page: opens the guide at the
/// section the ? on the bar names for the page on show, or puts it away where it stands beside
/// the page. `page` is the device's page on show, which names its step's section; else `key` is
/// the section the product names for the page (a vault page, Settings). Both products ask this
/// after the guide's own keys.
#[must_use]
pub fn help_key(
    sheets: &[FrameSheet],
    input: &faraday_port::event::Input,
    page: Option<crate::Page>,
    key: &'static str,
) -> Option<crate::Msg> {
    use faraday_port::event::{Input, Key};
    (sheets.is_empty() && matches!(input, Input::Key(Key::Help)))
        .then_some(crate::Msg::GuideHelp(page, key))
}

/// What the idle warning does with an input where it stands on top of the frame's stack: it takes
/// every key and Back and Forward and puts itself away, and the input does nothing else. The
/// sheet is the top layer, so no press behind it is met. Both products ask this first.
#[must_use]
pub fn warning_keys(
    sheets: &[FrameSheet],
    input: &faraday_port::event::Input,
) -> Option<crate::Msg> {
    use faraday_port::event::Input;
    (sheets.first() == Some(&FrameSheet::IdleWarn)
        && matches!(input, Input::Key(_) | Input::Back | Input::Forward))
    .then_some(crate::Msg::Power(faraday_power::Msg::Press(
        faraday_power::Press::Away,
    )))
}

/// The press that opens the guide at `key` (or puts it away where it stands beside the page): the
/// ? on the bar, the rail's and the sidebar's Guide, the ⋮'s row. It names the window as it
/// stands now, so the guide opens as the pane, the strip or the sheet that fits it.
#[must_use]
pub fn guide_open(view: &View<'_>, key: &'static str, place_free: bool) -> crate::Press {
    crate::Press::Guide(faraday_guide_sheet::Press::Open(
        faraday_guide_sheet::Opens {
            key,
            room: guide_place(view, key, place_free).room,
        },
    ))
}

/// The press behind the sidebar's and the rail's Scan: the scan sheet on anything the camera
/// reads, offered while the adapter lists a camera and not otherwise (none found, or
/// `--no-camera`).
#[must_use]
pub fn scan_open(view: &View<'_>) -> Option<crate::Press> {
    (!view.facts.cameras.is_empty()).then_some(crate::Press::OpenScan)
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
    let s = show.strings();
    Some(faraday_organisms::nav::BarTool {
        icon: faraday_organisms::Icon::Help.into(),
        tip: Shown::plain(s.tip_guide),
        row: Shown::plain(s.bar_menu_guide),
        press: lift(guide_open(view, key, place_free)),
        lit: false,
        goes: 0,
        folds: false,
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

#[cfg(test)]
mod how_tests {
    /// Invariant: Every page the guide has a section for and that names a screen names one the How blocks list, so its Cryptography tab has blocks.
    /// Regression: A feature's crate was renamed, or a page named a screen no block lists, and the tab went from that page with nothing said.
    /// Owner: app
    #[test]
    fn every_screen_a_page_names_has_blocks() {
        let mut named = 0;
        for page in faraday_guide::guide_groups()
            .iter()
            .flat_map(|g| g.pages.iter())
        {
            if let Some(screen) = super::how_screen(page.place.as_str()) {
                named += 1;
                assert!(
                    faraday_guide::how::offered(screen),
                    "{}: {screen}",
                    page.place.as_str()
                );
            }
        }
        assert!(named > 25, "{named}");
    }
}
