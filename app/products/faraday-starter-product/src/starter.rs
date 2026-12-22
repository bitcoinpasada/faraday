use faraday_bip::keys::Network;
use faraday_kernel::feature::{ScanText, UnlockAnswer, UnlockName, UnlockText};
use faraday_kernel::settings::TextSize;
use faraday_kernel::{Carried, Facts, Gate, Mode, Modes, Public, ScanFor, Show, Ticket, View};
use faraday_online::OnlineApp;
use faraday_organisms::Ui;
use faraday_port::event::{HostFact, Input, Key, SystemFact};
use faraday_runtime::{Addr, Root, Stream, Tops};
use faraday_text::Text;

use crate::practice::practice_samples;
use crate::{Msg, Outside, Press};

/// The product value: `impl faraday_runtime::Root`; `App = Online`, `Outside = Outside`.
pub struct Starter {
    options: StarterOptions,
}

impl Starter {
    /// The product value for the options the command line gave.
    #[must_use]
    pub fn new(options: StarterOptions) -> Self {
        Starter { options }
    }

    /// The options the command line gave: Uninstall asked, the image for make-stick.
    #[must_use]
    pub fn options(&self) -> &StarterOptions {
        &self.options
    }
}

/// The Starter window's title, for the root to hand the window.
#[must_use]
pub fn window_title() -> &'static str {
    faraday_strings::EN.starter_window_title
}

/// The line `--version` prints, which the installed copy is asked for (`docs/STARTER.md` §5.2).
#[must_use]
pub fn version_line() -> String {
    faraday_settings::version_line(
        faraday_settings::Program::StarterApp,
        faraday_settings::BUILD.unwrap_or(faraday_settings::VERSION),
    )
}

/// `--uninstall` (the Installed page with Uninstall asked), `--image` (an image for make-stick,
/// as if dropped), and what the root read of this computer before the first frame: the text size
/// the installed Starter's settings file keeps and whether the computer's own scheme is dark
/// (`docs/STARTER.md` §5.2, §5.3).
#[derive(Public)]
pub struct StarterOptions {
    /// Whether Uninstall is asked.
    pub uninstall: bool,
    /// The image for make-stick, as if dropped.
    pub image: Option<Text>,
    /// The text size the settings file keeps, if it names one.
    pub text: Option<TextSize>,
    /// Whether this computer's own setting is dark.
    pub dark: bool,
}

impl StarterOptions {
    /// The options of a run with no flag, on a computer that says nothing of its look.
    #[must_use]
    pub fn plain() -> Self {
        StarterOptions {
            uninstall: false,
            image: None,
            text: None,
            dark: false,
        }
    }

    /// The same options on this computer: the settings file's text, where there is one, and
    /// whether the computer's own scheme is dark.
    #[must_use]
    pub fn on_this_computer(mut self, settings: Option<&str>, dark: bool) -> Self {
        self.text = settings.and_then(text_kept);
        self.dark = dark;
        self
    }
}

/// The text size a settings file names: its first `text=` line that names one of the three sizes,
/// as the file is read (`docs/TEXT-SIZE.md` §6); none for a file with no such line.
fn text_kept(file: &str) -> Option<TextSize> {
    file.lines()
        .filter_map(|l| l.trim().strip_prefix("text="))
        .find_map(|name| match name {
            "standard" => Some(TextSize::Standard),
            "large" => Some(TextSize::Large),
            "larger" => Some(TextSize::Larger),
            _ => None,
        })
}

/// S9: Practice (the default; Testnet), Testnet, Signet, Regtest; never Mainnet.
/// The modes the product offers (S9), the list every `Mode` of `MODES` carries.
const OFFERED: Modes = Modes::new(&[0, 2, 3, 4]);

/// The modes the product runs in.
pub const MODES: &[Mode] = &[
    Mode {
        network: Network::Testnet,
        practice: true,
        online: true,
        samples: None,
        offered: OFFERED,
    },
    Mode {
        network: Network::Testnet,
        practice: false,
        online: true,
        samples: None,
        offered: OFFERED,
    },
    Mode {
        network: Network::Signet,
        practice: false,
        online: true,
        samples: None,
        offered: OFFERED,
    },
    Mode {
        network: Network::Regtest,
        practice: false,
        online: true,
        samples: None,
        offered: OFFERED,
    },
];

impl Root for Starter {
    type Settings = faraday_settings::Settings;
    type Session = faraday_session::Session;
    type Vaults = faraday_vaults::Vaults;
    type App = faraday_online::Online;
    type Outside = Outside;
    type Press = Press;
    type Options = StarterOptions;
    const OUTSIDE: bool = true;

    /// The mode a lock carried (`docs/MODES.md` §4); a power-on, or a mode the Starter does not
    /// offer (Mainnet), is Practice (S9), which takes the published samples as Faraday Demo's
    /// does.
    fn mode(&self, carried: &mut Carried, _facts: &Facts) -> Mode {
        // The first build's look: this computer's scheme and the text size a settings file kept,
        // where no lock carried the person's own.
        faraday_settings::start_look(carried, self.options.text, self.options.dark);
        // `--uninstall`: the first build opens on Installed with Uninstall asked once.
        if self.options.uninstall {
            faraday_starter::ask_uninstall(carried);
        }
        let mode = faraday_settings::carried_mode(carried, MODES, MODES[0]);
        if mode.practice {
            Mode {
                samples: Some(practice_samples()),
                ..mode
            }
        } else {
            mode
        }
    }

    fn press(press: Press) -> Addr<Self> {
        // A word of Generate with dice opens the word list at it, over the page.
        if let Press::Vaults(p) = &press
            && let Some((list, word)) = p.dice_word()
        {
            return Addr::App(faraday_online::Msg::Device(faraday_device::Msg::dice_word(
                list, word,
            )));
        }
        match press {
            // Settings' Lock, Remove every key and Power off buttons are the power feature's.
            Press::Settings(faraday_settings::Press::Lock) => {
                Addr::App(faraday_online::Msg::Device(faraday_device::Msg::Power(
                    faraday_power::Msg::Lock { asks_first: true },
                )))
            }
            Press::Settings(faraday_settings::Press::RemoveEvery) => {
                Addr::App(faraday_online::Msg::Device(faraday_device::Msg::Power(
                    faraday_power::Msg::RemoveKeys,
                )))
            }
            // The compact list's Mode row opens the frame's mode sheet.
            Press::Settings(faraday_settings::Press::ModeSheet) => {
                Addr::App(faraday_online::Msg::Press(faraday_online::Press::ModeMenu))
            }
            Press::Settings(faraday_settings::Press::PowerAsk) => Addr::App(power()),
            // The one search's field and results, drawn on Settings' page, are the frame's.
            Press::Settings(faraday_settings::Press::Session(
                faraday_present::SessionPress::Search(p),
            )) => Addr::App(faraday_online::Msg::Device(faraday_device::Msg::Find(p))),
            // The same for Vaults' list: its search is the frame's.
            Press::Vaults(faraday_vaults::Press::List(faraday_vaults::ListPress::Session(
                faraday_present::SessionPress::Search(p),
            ))) => Addr::App(faraday_online::Msg::Device(faraday_device::Msg::Find(p))),
            Press::Settings(p) => Addr::Settings(p.into()),
            Press::Session(p) => Addr::Session(p.into()),
            Press::Vaults(p) => Addr::Vaults(p.into()),
            Press::App(p) => Addr::App(p.into()),
            Press::Outside(p) => Addr::Outside(p.into()),
        }
    }

    /// While the Demo is shown its keys are its own, as in Faraday Demo, and Back at its Home asks
    /// the Power sheet, whose Quit closes the scope. On the Starter's own pages Back and Escape go
    /// back and Forward goes forward; Tab and Shift-Tab stay with the focus ring.
    fn input(&self, tops: &Tops<'_, Self>, input: &Input) -> Option<Addr<Self>> {
        if tops.outside().demo_shown()
            && let Some(app) = tops.app()
        {
            return demo_input(tops, app, input);
        }
        match input {
            Input::Back | Input::Key(Key::Escape) => Some(Addr::Outside(Msg::Back)),
            Input::Forward => Some(Addr::Outside(Msg::Forward)),
            _ => None,
        }
    }

    /// The device facts go to the Demo's device check while the scope is built; the camera's to
    /// the Demo's holder while it is shown, else to the Starter's own scan while it holds the
    /// camera, and a file dragged over the window edges the Demo's frame. A file dropped while
    /// Transfer is shown is sent by it, and anywhere else (the Demo not shown) is looked at by
    /// Make's finder.
    fn fact(&self, tops: &Tops<'_, Self>, fact: Stream) -> Option<Addr<Self>> {
        let demo = tops.outside().demo_shown();
        match fact {
            Stream::Camera(fact) if !demo => tops
                .outside()
                .camera_held()
                .then(|| Addr::Outside(Msg::Starter(faraday_starter::Msg::CameraFact(fact)))),
            Stream::Camera(fact) => {
                tops.app()
                    .filter(|app| app.frame().camera().is_some())
                    .map(|_| {
                        Addr::App(faraday_online::Msg::Device(
                            faraday_device::Msg::CameraFact(fact),
                        ))
                    })
            }
            Stream::Devices(fact) => tops.app().map(|_| {
                Addr::App(faraday_online::Msg::Device(faraday_device::Msg::Devices(
                    fact.into(),
                )))
            }),
            Stream::Host(HostFact::Hovered(on)) if demo => tops
                .app()
                .map(|_| Addr::App(faraday_online::Msg::file_dragged(on))),
            Stream::Host(HostFact::Dropped { path, size }) if tops.outside().transfer_shown() => {
                Some(Addr::Outside(Msg::Starter(
                    faraday_starter::Msg::file_dropped(path, size),
                )))
            }
            // Anywhere else a file dropped is Make's: its finder looks at it with Downloads.
            Stream::Host(HostFact::Dropped { path, .. }) if !demo => Some(Addr::Outside(
                Msg::Starter(faraday_starter::Msg::image_dropped(path)),
            )),
            // The write's progress goes to the make flow, whichever page is shown.
            Stream::System(SystemFact::WriteProgress {
                stage, done, total, ..
            }) => Some(Addr::Outside(Msg::Starter(
                faraday_starter::Msg::write_progress(stage, done, total),
            ))),
            Stream::Host(_) | Stream::System(_) => None,
        }
    }

    /// The Starter's own pages keep what was pressed in place; the Demo's do not.
    fn keeps_pressed(&self, tops: &Tops<'_, Self>) -> bool {
        !tops.outside().demo_shown()
    }

    /// An open guide of the Demo's follows the page, the step and the window (06 section 4.4), as
    /// Faraday Demo's does.
    fn follows(&self, tops: &Tops<'_, Self>, view: &View<'_>) -> Vec<Addr<Self>> {
        let Some(app) = tops.app().filter(|_| tops.outside().demo_shown()) else {
            return Vec::new();
        };
        let (key, free) = faraday_online::guide_spot(app, faraday_online::shown(app, view), view);
        faraday_device::frame::guide_follow(app.device(), app.frame().sheets(), view, key, free)
            .map(|m| Addr::App(faraday_online::Msg::Device(m)))
            .into_iter()
            .chain(tops.vaults().and_then(|vaults| {
                faraday_vaults::Msg::gpg_backups(vaults, app.device().gpg_backups())
                    .map(Addr::Vaults)
            }))
            .collect()
    }

    /// A mode change shows the Lock sheet, which asks first (the device composite's, inside the
    /// online app). Every mode in `MODES` is one the person may ask for; the root falls back to
    /// the default for a mode not on the list.
    fn mode_lock_asked(&self, mode: u8) -> Option<Addr<Self>> {
        Some(Addr::App(faraday_online::Msg::Device(
            faraday_device::Msg::Power(faraday_power::Msg::ModeLock(mode)),
        )))
    }

    /// An empty session moves: the settings owner takes the mode, and no sheet is asked.
    fn mode_moved(&self, mode: u8) -> Addr<Self> {
        Addr::Settings(faraday_settings::Msg::Moved(mode))
    }

    /// The mode change's Lock sheet closed without locking: the asked mode is given up.
    fn mode_cancel_asked(&self) -> Option<Addr<Self>> {
        Some(Addr::Settings(faraday_settings::Msg::Press(
            faraday_settings::Press::ModeCancel,
        )))
    }

    /// A vault page's press would show a secret: the Demo's device check is asked.
    fn reveal_asked(&self, gate: Gate) -> Option<Addr<Self>> {
        Some(Addr::App(faraday_online::Msg::Device(
            faraday_device::Msg::Devices(faraday_devices::Msg::Reveal(gate)),
        )))
    }

    /// The device check cleared a gate: the vault owner's space of gates is its own.
    fn cleared(&self, gate: Gate) -> Option<Addr<Self>> {
        gate.is_vaults()
            .then_some(Addr::Vaults(faraday_vaults::Msg::Cleared(gate)))
    }

    /// The vault owner's own pages: the codes screen is opened with its device check, and Vaults
    /// pressed with no vault file to list opens Make a new vault.
    fn vaults_shown(&self, page: faraday_vaults::Page) -> Option<Addr<Self>> {
        match page {
            faraday_vaults::Page::Codes => Some(Addr::Vaults(faraday_vaults::Msg::Codes)),
            faraday_vaults::Page::Vaults => Some(Addr::Vaults(faraday_vaults::Msg::Pressed)),
            _ => None,
        }
    }

    /// Make a new vault was left: the bar's menu goes, and where it opened by itself the page
    /// behind is shown again.
    fn vaults_back(&self, alone: bool) -> Option<Addr<Self>> {
        Some(Addr::App(if alone {
            faraday_online::Msg::Leave
        } else {
            faraday_online::Msg::Away(faraday_kernel::FrameSheet::Menu)
        }))
    }

    /// The vault owner's camera ask: the Demo's scan opens, and what it reads goes back to the
    /// owner with this ticket.
    fn scan_asked(&self, ticket: Ticket, scan: ScanFor) -> Option<Addr<Self>> {
        Some(Addr::App(faraday_online::Msg::Device(
            faraday_device::Msg::AreaAsked(
                faraday_device::Area::Vaults(ticket),
                faraday_device::Ask::Scan(scan),
            ),
        )))
    }

    /// A secret the vault owner shows as a code: the Demo's code sheet opens with it, marked
    /// Secret.
    fn secret_code(
        &self,
        title: faraday_kernel::feature::CodeTitle,
        text: ScanText,
    ) -> Option<Addr<Self>> {
        Some(Addr::App(faraday_online::Msg::Device(
            faraday_device::Msg::SecretCode(title, text),
        )))
    }

    /// A secret the vault owner made (a GPG key's revocation certificate): the Demo's Secret out
    /// sheet takes it.
    fn secret_offered(&self, secret: Box<faraday_kernel::SecretOut>) -> Option<Addr<Self>> {
        Some(Addr::App(faraday_online::Msg::Device(
            faraday_device::Msg::secrets_offer(*secret),
        )))
    }

    /// A record's page in an open vault leads to the page of the wallet or key it loaded.
    fn vault_leads(&self, lead: faraday_kernel::feature::VaultLead) -> Option<Addr<Self>> {
        Some(Addr::App(faraday_online::Msg::Device(
            faraday_device::Msg::VaultLeads(lead),
        )))
    }

    /// A Secure Boot record of an open vault was chosen: the device's Secure Boot keys sheet comes
    /// over its page.
    fn secure_boot(&self, record: faraday_kernel::feature::SecureBootRecord) -> Option<Addr<Self>> {
        Some(Addr::App(faraday_online::Msg::Device(
            faraday_device::Msg::SecureBoot(record),
        )))
    }

    /// A public text of the vault owner's (a GPG public key): the code sheet opens with it.
    fn public_code(&self, code: faraday_kernel::PublicCode) -> Option<Addr<Self>> {
        Some(Addr::App(faraday_online::Msg::Device(
            faraday_device::Msg::public_code(code),
        )))
    }

    /// Vault contents' Add of a key its backup flow makes: the wallets area's flow begins or
    /// resumes.
    fn key_flow(&self, flow: faraday_kernel::feature::KeyFlow) -> Option<Addr<Self>> {
        Some(Addr::App(faraday_online::Msg::Device(
            faraday_device::Msg::key_flow(flow),
        )))
    }

    /// What the camera read for the vault owner's ask.
    fn scan_read(&self, ticket: Ticket, text: ScanText) -> Option<Addr<Self>> {
        Some(Addr::Vaults(faraday_vaults::Msg::Scanned(ticket, text)))
    }

    /// Set the time is the settings owner's page: the Demo shows Settings, which the owner then
    /// puts on Set the time.
    fn set_time_asked(&self) -> Vec<Addr<Self>> {
        vec![
            Addr::App(faraday_online::Msg::Open(faraday_online::Page::Settings(
                faraday_settings::Page::Settings,
            ))),
            Addr::Settings(faraday_settings::Msg::Press(
                faraday_settings::Press::OpenSetTime,
            )),
        ]
    }

    /// GPG's sign sheet asks for Set the time and its way back (F63): the Demo keeps the page
    /// shown and shows Settings, which the owner then puts on Set the time.
    fn set_time_and_back(&self) -> Vec<Addr<Self>> {
        vec![
            Addr::App(faraday_online::Msg::SetTimeAndBack),
            Addr::Settings(faraday_settings::Msg::Press(
                faraday_settings::Press::OpenSetTime,
            )),
        ]
    }

    /// Set the time is done: the Demo shows again the page that asked with its way back, and GPG
    /// asks again for the files whose read the trip dropped.
    fn set_time_done(&self) -> Vec<Addr<Self>> {
        vec![
            Addr::App(faraday_online::Msg::SetTimeDone),
            Addr::Vaults(faraday_vaults::Msg::set_time_done()),
        ]
    }

    /// The window's close returns to Home while the Demo is shown (F126): its Power sheet, as the
    /// close on the Demo's own bar, whose Quit closes the scope, asked only where something would
    /// be lost. Elsewhere it is the Starter's own end, from outside the scope (06 §2): the process
    /// ends.
    fn close_asked(&self, tops: &Tops<'_, Self>) -> Option<Addr<Self>> {
        if tops.outside().demo_shown() && tops.app().is_some() {
            return Some(Addr::App(power()));
        }
        Some(Addr::Outside(Msg::Close))
    }

    /// The Files area's import asks the vault owner to unlock a vault it brought in: the owner
    /// takes it with the ticket, the file and the passphrase.
    fn unlock_asked(
        &self,
        ticket: Ticket,
        file: faraday_kernel::FileId,
        name: UnlockName,
        passphrase: UnlockText,
    ) -> Option<Addr<Self>> {
        Some(Addr::Vaults(faraday_vaults::Msg::UnlockAsked(
            ticket, file, name, passphrase,
        )))
    }

    /// How the vault owner's unlock ended: the Files area, inside the online app's device
    /// composite, takes it with the ticket.
    fn unlock_answered(&self, ticket: Ticket, answer: UnlockAnswer) -> Option<Addr<Self>> {
        Some(Addr::App(faraday_online::Msg::Device(
            faraday_device::Msg::UnlockAnswered(ticket, answer),
        )))
    }

    /// The stick visit's Write with the settings row ticked: the settings owner's text goes to the
    /// device composite, which hands it to the visit.
    fn settings_text(&self, tops: &Tops<'_, Self>) -> Option<Addr<Self>> {
        Some(Addr::App(faraday_online::Msg::Device(
            faraday_device::Msg::settings_text(&tops.settings().file_text()),
        )))
    }

    /// A vault page's press needs the stick out: the device's one Pull sheet asks for it.
    fn pull_asked(&self) -> Option<Addr<Self>> {
        Some(Addr::App(faraday_online::Msg::Device(
            faraday_device::Msg::PullAsked,
        )))
    }

    /// The stick is out: the vault owner's held press carries on.
    fn stick_out(&self) -> Option<Addr<Self>> {
        Some(Addr::Vaults(faraday_vaults::Msg::StickOut))
    }

    /// The visit wrote the settings file over the boot stick's: the settings owner holds it.
    fn settings_written(&self) -> Option<Addr<Self>> {
        Some(Addr::Settings(faraday_settings::Msg::OnStick))
    }

    /// A Tools tile that opens a vault page: the online app shows Vaults, whose owner then opens
    /// the tile.
    fn vault_tool(&self, tool: faraday_kernel::Tool) -> Vec<Addr<Self>> {
        vec![
            Addr::App(faraday_online::Msg::Open(faraday_online::Page::Vaults(
                faraday_vaults::Page::Vaults,
            ))),
            Addr::Vaults(faraday_vaults::Msg::Tool(tool)),
        ]
    }

    /// The GPG key tile's Restore from a paperkey: the online app shows Vaults, whose owner then
    /// opens the Restore a GPG key sheet.
    fn restore_gpg(&self) -> Vec<Addr<Self>> {
        vec![
            Addr::App(faraday_online::Msg::Open(faraday_online::Page::Vaults(
                faraday_vaults::Page::Vaults,
            ))),
            Addr::Vaults(faraday_vaults::Msg::RestoreGpg),
        ]
    }

    /// A vault's Unlock left with the vault locked: the page that asked for it is shown again.
    fn unlock_left(&self) -> Option<Addr<Self>> {
        Some(Addr::App(faraday_online::Msg::UnlockDone))
    }

    /// Make a new vault for a backup's plan: the page that asked is kept, to be shown again when
    /// the vault is open.
    fn vaults_and_back(&self) -> Option<Addr<Self>> {
        Some(Addr::App(faraday_online::Msg::UnlockAndBack))
    }

    /// Load with a passphrase from a page short of a key: the vault owner's sheet of the seeds
    /// kept with no passphrase opens over that page.
    fn vault_seeds(&self, wallet: faraday_kernel::WalletId) -> Option<Addr<Self>> {
        Some(Addr::Vaults(faraday_vaults::Msg::seeds(wallet)))
    }

    /// A vault file's line in Files: the online app shows Vaults, whose owner then opens the
    /// vault on that file as asked; Add to vault is answered on Files, which stays shown.
    fn vault_file(
        &self,
        file: faraday_kernel::FileId,
        name: UnlockName,
        ask: faraday_kernel::feature::VaultAsk,
    ) -> Vec<Addr<Self>> {
        let shown = ask.shows_a_vault().then(|| {
            Addr::App(match ask {
                // The page that asked is kept, to be shown again when the vault is open.
                faraday_kernel::feature::VaultAsk::UnlockAndBack => {
                    faraday_online::Msg::UnlockAndBack
                }
                _ => faraday_online::Msg::Open(faraday_online::Page::Vaults(
                    faraday_vaults::Page::Vaults,
                )),
            })
        });
        shown
            .into_iter()
            .chain([Addr::Vaults(faraday_vaults::Msg::FileAsked(
                file, name, ask,
            ))])
            .collect()
    }

    /// The Demo's whole screen while it is the page shown and the scope is built, its session
    /// pane filled from the session owner; else the Starter's own page under its top app bar.
    fn frame(
        &self,
        tops: &Tops<'_, Self>,
        view: &View<'_>,
        show: &Show<'_>,
        ui: &mut Ui<'_, Press>,
    ) {
        let outside = tops.outside();
        if outside.demo_shown()
            && let Some(app) = tops.app()
        {
            let Some(mut screen) =
                crate::present::demo_screen(app, tops.settings(), tops.vaults(), view, show)
            else {
                return;
            };
            // The page declares its session pane; the frame fills it with the session owner's.
            if let Some(session) = tops.session() {
                let pane = <faraday_session::Session as faraday_present::Present>::present(
                    session, view, show,
                )
                .into_pane();
                screen.body.fill_session(pane);
            }
            faraday_present::draw(&screen, ui);
            return;
        }
        faraday_present::draw(&crate::present::screen(outside, view, show), ui);
    }
}

/// The Power sheet of the Demo's device composite: in an online mode its Quit closes the scope.
fn power() -> faraday_online::Msg {
    faraday_online::Msg::Device(faraday_device::Msg::Power(faraday_power::Msg::Show(
        faraday_power::Which::Power,
    )))
}

/// The Demo's keys while it is shown, as Faraday Demo's root takes them: the idle warning, the
/// guide and the help key first, then the page's.
fn demo_input(tops: &Tops<'_, Starter>, app: &OnlineApp, input: &Input) -> Option<Addr<Starter>> {
    use faraday_online::Page;
    let sheets = app.frame().sheets();
    let shown = app.frame().nav().shown();
    // The idle warning takes the next key and puts itself away, and the key does nothing else.
    if let Some(msg) = faraday_device::frame::warning_keys(sheets, input) {
        return Some(Addr::App(faraday_online::Msg::Device(msg)));
    }
    // The word list's keys: while its sheet is the top one every key is the sheet's.
    if let Some(msg) = faraday_device::frame::word_list_keys(sheets, input) {
        return Some(Addr::App(faraday_online::Msg::Device(msg)));
    }
    // The guide's keys (06 section 4.4): the sheet over the page takes keys first, then the pane
    // beside it.
    if let Some(msg) = faraday_device::frame::guide_keys(app.device(), sheets, input) {
        return Some(Addr::App(faraday_online::Msg::Device(msg)));
    }
    // The help key opens the guide where the ? on the bar does: at the open step's section, else
    // the page's.
    let help = match shown {
        Page::Device(page) => Some((Some(page), "")),
        Page::Transfer => Some((None, "transfer")),
        Page::Vaults(page) => Some((None, faraday_device::frame::vaults_key(page))),
        Page::Settings(page) => Some((None, faraday_device::frame::settings_key(page))),
        Page::SelfTestFailed => None,
    };
    if let Some((page, key)) = help
        && let Some(msg) = faraday_device::frame::help_key(sheets, input, page, key)
    {
        return Some(Addr::App(faraday_online::Msg::Device(msg)));
    }
    // Back at the Demo's Home, with no sheet up, asks the Power sheet: its Quit closes the
    // scope and the Starter's Home shows again.
    if sheets.is_empty()
        && shown == Page::Device(faraday_device::Page::Home)
        && matches!(input, Input::Back | Input::Key(Key::Escape))
    {
        return Some(Addr::App(power()));
    }
    demo_keys(tops, app, input)
}

/// The Demo's page keys: Set the time's fields, Back and Forward, typing on a vault page, the one
/// search, and a field of the device app.
fn demo_keys(tops: &Tops<'_, Starter>, app: &OnlineApp, input: &Input) -> Option<Addr<Starter>> {
    use faraday_online::Page;
    let no_sheet = app.frame().sheets().is_empty();
    let shown = app.frame().nav().shown();
    let search_shown = no_sheet
        && match shown {
            Page::Device(page) => page.has_search(),
            Page::Settings(_) => tops.settings().page() == faraday_settings::Page::Settings,
            Page::Vaults(_) => tops.vaults().is_some_and(faraday_vaults::on_list),
            _ => false,
        };
    let dice_typed = tops.vaults().is_some_and(faraday_vaults::dice_typed);
    // The vaults' sheet of seeds takes the keys over the page that asked for it.
    let seeds = tops.vaults().is_some_and(faraday_vaults::seeds_asked);
    let vaults_shown = no_sheet && (seeds || matches!(shown, Page::Vaults(_)));
    let device_page = match shown {
        Page::Device(page) if no_sheet && !seeds => Some(page),
        _ => None,
    };
    let search = |key| {
        Addr::App(faraday_online::Msg::Device(faraday_device::Msg::Find(
            faraday_present::SearchPress::Key(faraday_port::values::Typed {
                key,
                by: faraday_port::event::KeyBy::Hardware,
            }),
        )))
    };
    // Typing on Set the time goes to its fields, and Back to Settings: while no sheet is up.
    let set_time = no_sheet
        && matches!(shown, Page::Settings(_))
        && tops.settings().page() == faraday_settings::Page::SetTime;
    match input {
        // The window gained or lost the keyboard: the focus border follows.
        Input::Focus(on) => Some(Addr::App(faraday_online::Msg::window_focus(*on))),
        Input::Key(Key::Char(c)) if set_time => {
            Some(Addr::Settings(faraday_settings::Msg::Typed(*c)))
        }
        Input::Key(Key::Backspace) if set_time => {
            Some(Addr::Settings(faraday_settings::Msg::Erase))
        }
        // Only where Set the time takes it: with the zone list open or no field focused the focus
        // ring moves instead.
        Input::Key(Key::Tab) if set_time && tops.settings().takes_tab() => {
            Some(Addr::Settings(faraday_settings::Msg::Tab))
        }
        Input::Key(Key::Enter) if set_time => Some(Addr::Settings(faraday_settings::Msg::Enter)),
        Input::Key(Key::Escape) if set_time => Some(Addr::Settings(faraday_settings::Msg::Escape)),
        Input::Back if set_time => Some(Addr::Settings(faraday_settings::Msg::Escape)),
        Input::Back | Input::Key(Key::Escape) => {
            Some(Addr::App(faraday_online::Press::Back.into()))
        }
        Input::Forward => Some(Addr::App(faraday_online::Press::Forward.into())),
        // A vault page's fields take their keys by their own route; only Make a new vault's dice
        // entry, which declares none, has them from here. Escape stays Back.
        Input::Key(Key::Char(c)) if vaults_shown && dice_typed => {
            Some(Addr::Vaults(faraday_vaults::Msg::Key(Key::Char(*c))))
        }
        Input::Key(k @ (Key::Backspace | Key::Enter)) if vaults_shown && dice_typed => {
            Some(Addr::Vaults(faraday_vaults::Msg::Key(*k)))
        }
        // Typing on a menu page goes to the one search before the field was pressed; once it is
        // focused the field's own route takes the keys.
        Input::Key(Key::Char(c)) if search_shown => Some(search(Key::Char(*c))),
        Input::Key(Key::Backspace) if search_shown => Some(search(Key::Backspace)),
        // Typing on a page of the device app goes to the feature whose field it holds. Tab and
        // Shift-Tab stay with the focus ring.
        Input::Key(k) if device_page.is_some_and(|page| device_takes(page, k)) => {
            device_page.map(|page| {
                Addr::App(faraday_online::Msg::Device(faraday_device::Msg::Key(
                    page, *k,
                )))
            })
        }
        _ => None,
    }
}

/// Whether a key typed on this page of the device app goes to its feature rather than the focus
/// ring, as in Faraday Demo.
fn device_takes(page: faraday_device::Page, key: &Key) -> bool {
    use faraday_keys_area::Page as K;
    match key {
        Key::Char(_) | Key::Backspace | Key::Delete | Key::SelectAll => true,
        Key::Enter => matches!(
            page,
            faraday_device::Page::Keys(K::Vanity | K::Bip85 | K::KeyGen | K::Entry)
                | faraday_device::Page::Files(_)
        ),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: The Starter asks the Lock sheet for a mode change and gives the pick up when that sheet closes without locking, as the device does.
    /// Regression: The hooks stay at their default, so a mode pick arms the settings owner with no sheet shown and the next plain lock changes the mode.
    /// Owner: app
    #[test]
    fn a_mode_change_asks_the_lock_sheet_and_a_closed_sheet_cancels_it() {
        let root = Starter {
            options: StarterOptions::plain(),
        };
        assert!(matches!(
            root.mode_lock_asked(3),
            Some(Addr::App(faraday_online::Msg::Device(
                faraday_device::Msg::Power(faraday_power::Msg::ModeLock(3))
            )))
        ));
        assert!(matches!(
            root.mode_cancel_asked(),
            Some(Addr::Settings(faraday_settings::Msg::Press(
                faraday_settings::Press::ModeCancel
            )))
        ));
    }

    /// Invariant: The Starter's import unlock ask goes to the vault owner with its ticket, file, name and passphrase, and the owner's answer goes to the device composite's Files area inside the online app with the ticket.
    /// Regression: The hooks stay at their default, so the import's passphrase is dropped and the import waits on "Unlocking" for ever.
    /// Owner: app
    #[test]
    fn the_import_unlock_ask_and_its_answer_keep_their_ticket() {
        let root = Starter {
            options: StarterOptions::plain(),
        };
        let ticket = faraday_kernel::Waiting::default().begin();
        let file = faraday_kernel::FileId::minted(3);
        let Some(Addr::Vaults(faraday_vaults::Msg::UnlockAsked(t, f, name, pass))) = root
            .unlock_asked(
                ticket,
                file,
                UnlockName::of("a.kdbx"),
                UnlockText::of("abc"),
            )
        else {
            panic!("the ask goes to the vault owner")
        };
        assert_eq!((t, f), (ticket, file));
        assert_eq!((name.as_str(), pass.as_str()), ("a.kdbx", "abc"));
        let Some(Addr::App(faraday_online::Msg::Device(faraday_device::Msg::UnlockAnswered(
            t,
            UnlockAnswer::Wrong,
        )))) = root.unlock_answered(ticket, UnlockAnswer::Wrong)
        else {
            panic!("the answer goes to the device composite's Files area")
        };
        assert_eq!(t, ticket);
    }
}
