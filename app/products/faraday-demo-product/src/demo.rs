use faraday_bip::keys::Network;
use faraday_kernel::feature::{ScanText, UnlockAnswer, UnlockName, UnlockText};
use faraday_kernel::settings::TextSize;
use faraday_kernel::{Carried, Facts, Gate, Mode, Modes, Public, ScanFor, Show, Ticket, View};
use faraday_organisms::Ui;
use faraday_port::event::{Input, Key};
use faraday_runtime::{Addr, HostFrame, Nothing, Root, Stream, Tops};
use faraday_settings::{MODE, ModeAsked};

use faraday_present::Drawn;

use crate::{Over, Press, practice_samples};

use faraday_online::{Msg, Page};

/// The product value: `impl faraday_runtime::Root`; `App = faraday_online::Online`.
pub struct Demo {
    options: DemoOptions,
}

impl Demo {
    /// The product value for the options the command line gave.
    #[must_use]
    pub fn new(options: DemoOptions) -> Self {
        Demo { options }
    }
}

/// `--text` (the starting text size) and `--transfer` (Transfer shown first).
#[derive(Public)]
pub struct DemoOptions {
    /// The starting text size.
    pub text: Option<TextSize>,
    /// Whether Transfer is shown first.
    pub transfer: bool,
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

impl Root for Demo {
    type Settings = faraday_settings::Settings;
    type Session = faraday_session::Session;
    type Vaults = faraday_vaults::Vaults;
    type App = faraday_online::Online;
    type Outside = Nothing;
    type Press = Press;
    type Options = DemoOptions;
    const OUTSIDE: bool = false;

    /// The mode a lock carried; Practice (which takes the published samples) where none was
    /// asked, and where Mainnet was, since the Demo never offers it. The first build starts at
    /// `--text`'s size, where it was given (`docs/TEXT-SIZE.md` §6).
    fn mode(&self, carried: &mut Carried, _facts: &Facts) -> Mode {
        if let Some(text) = self.options.text {
            faraday_settings::start_text(carried, text);
        }
        let practice = Mode {
            samples: Some(practice_samples()),
            ..MODES[0]
        };
        match carried.take::<ModeAsked>(MODE) {
            Some(ModeAsked::Testnet) => MODES[1],
            Some(ModeAsked::Signet) => MODES[2],
            Some(ModeAsked::Regtest) => MODES[3],
            Some(ModeAsked::Practice | ModeAsked::Mainnet) | None => practice,
        }
    }

    fn press(press: Press) -> Addr<Self> {
        // A word of Generate with dice opens the word list at it, over the page.
        if let Press::Vaults(p) = &press
            && let Some((list, word)) = p.dice_word()
        {
            return Addr::App(Msg::Device(faraday_device::Msg::dice_word(list, word)));
        }
        match press {
            // An open vault's Lock, its card's and its page's, is the app's Lock, which asks first on its Lock sheet and
            // seals every open vault, as Files' Lock on its file does.
            Press::Vaults(
                faraday_vaults::Press::List(faraday_vaults::ListPress::Lock(_))
                | faraday_vaults::Press::Contents(faraday_vaults::ContentsPress::Lock),
            ) => Addr::App(Msg::Device(faraday_device::Msg::Power(
                faraday_power::Msg::Lock { asks_first: true },
            ))),
            // Settings' Lock, Remove every key and Power off buttons are the power feature's.
            Press::Settings(faraday_settings::Press::Lock) => Addr::App(Msg::Device(
                faraday_device::Msg::Power(faraday_power::Msg::Lock { asks_first: true }),
            )),
            Press::Settings(faraday_settings::Press::RemoveEvery) => Addr::App(Msg::Device(
                faraday_device::Msg::Power(faraday_power::Msg::RemoveKeys),
            )),
            // The compact list's Mode row opens the frame's mode sheet.
            Press::Settings(faraday_settings::Press::ModeSheet) => {
                Addr::App(Msg::Press(faraday_online::Press::ModeMenu))
            }
            Press::Settings(faraday_settings::Press::PowerAsk) => Addr::App(Msg::Device(
                faraday_device::Msg::Power(faraday_power::Msg::Show(faraday_power::Which::Power)),
            )),
            // The one search's field and results, drawn on Settings' page, are the frame's.
            Press::Settings(faraday_settings::Press::Session(
                faraday_present::SessionPress::Search(p),
            )) => Addr::App(Msg::Device(faraday_device::Msg::Find(p))),
            // A wallet's row opens the wallet's page from Settings too; a key's opens no details
            // there (SESSION-PANE §2).
            Press::Settings(faraday_settings::Press::Session(
                p @ faraday_present::SessionPress::Wallet(_),
            )) => Addr::App(Msg::Device(faraday_device::Msg::Session(p))),
            // The same for Vaults' list: its search is the frame's, and so is every row of the
            // pane (a key's opens its details, a wallet's its page).
            Press::Vaults(faraday_vaults::Press::List(faraday_vaults::ListPress::Session(
                faraday_present::SessionPress::Search(p),
            ))) => Addr::App(Msg::Device(faraday_device::Msg::Find(p))),
            Press::Vaults(faraday_vaults::Press::List(faraday_vaults::ListPress::Session(p))) => {
                Addr::App(Msg::Device(faraday_device::Msg::Session(p)))
            }
            Press::Settings(p) => Addr::Settings(p.into()),
            Press::Session(p) => Addr::Session(p.into()),
            Press::Vaults(p) => Addr::Vaults(p.into()),
            Press::App(p) => Addr::App(p.into()),
        }
    }

    fn input(&self, tops: &Tops<'_, Self>, input: &Input) -> Option<Addr<Self>> {
        let app = tops.app()?;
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
            Addr::App(Msg::Device(faraday_device::Msg::Find(
                faraday_present::SearchPress::Key(faraday_port::values::Typed {
                    key,
                    by: faraday_port::event::KeyBy::Hardware,
                }),
            )))
        };
        // The idle warning takes the next key and puts itself away, and the key does nothing
        // else.
        if let Some(msg) = faraday_device::frame::warning_keys(app.frame().sheets(), input) {
            return Some(Addr::App(Msg::Device(msg)));
        }
        // Typing on Set the time goes to its fields, and Back to Settings: while no sheet is up.
        let set_time = no_sheet
            && matches!(shown, Page::Settings(_))
            && tops.settings().page() == faraday_settings::Page::SetTime;
        // The word list's keys: while its sheet is the top one every key is the sheet's.
        if let Some(msg) = faraday_device::frame::word_list_keys(app.frame().sheets(), input) {
            return Some(Addr::App(Msg::Device(msg)));
        }
        // The guide's keys (06 section 4.4): the sheet over the page takes keys first, then the
        // pane beside it.
        if let Some(msg) =
            faraday_device::frame::guide_keys(app.device(), app.frame().sheets(), input)
        {
            return Some(Addr::App(Msg::Device(msg)));
        }
        // The help key opens the guide where the ? on the bar does: at the open step's section,
        // else the page's.
        let help = match shown {
            Page::Device(page) => Some((Some(page), "")),
            Page::Transfer => Some((None, "transfer")),
            Page::Vaults(page) => Some((None, faraday_device::frame::vaults_key(page))),
            Page::Settings(page) => Some((None, faraday_device::frame::settings_key(page))),
            Page::SelfTestFailed => None,
        };
        if let Some((page, key)) = help
            && let Some(msg) =
                faraday_device::frame::help_key(app.frame().sheets(), input, page, key)
        {
            return Some(Addr::App(Msg::Device(msg)));
        }
        match input {
            // The window gained or lost the keyboard: the focus border follows.
            Input::Focus(on) => Some(Addr::App(Msg::window_focus(*on))),
            Input::Key(Key::Char(c)) if set_time => {
                Some(Addr::Settings(faraday_settings::Msg::Typed(*c)))
            }
            Input::Key(Key::Backspace) if set_time => {
                Some(Addr::Settings(faraday_settings::Msg::Erase))
            }
            // Only where Set the time takes it: with the zone list open or no field focused the
            // focus ring moves instead.
            Input::Key(Key::Tab) if set_time && tops.settings().takes_tab() => {
                Some(Addr::Settings(faraday_settings::Msg::Tab))
            }
            Input::Key(Key::Enter) if set_time => {
                Some(Addr::Settings(faraday_settings::Msg::Enter))
            }
            Input::Key(Key::Escape) if set_time => {
                Some(Addr::Settings(faraday_settings::Msg::Escape))
            }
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
            // Typing on a menu page goes to the one search before the field was pressed; once it
            // is focused the field's own route takes the keys.
            Input::Key(Key::Char(c)) if search_shown => Some(search(Key::Char(*c))),
            Input::Key(Key::Backspace) if search_shown => Some(search(Key::Backspace)),
            // Typing on a page of the device app goes to the feature whose field it holds. Tab
            // and Shift-Tab stay with the focus ring.
            // The Krux tool's dice entry has Enter too, as Use; elsewhere on its page Enter is the
            // focus ring's.
            Input::Key(k)
                if device_page.is_some_and(|page| {
                    device_takes(page, k)
                        || *k == Key::Enter
                            && page == faraday_device::Page::Keys(faraday_keys_area::Page::KefTool)
                            && app.device().keys().krux_rolling()
                }) =>
            {
                device_page.map(|page| Addr::App(Msg::Device(faraday_device::Msg::Key(page, *k))))
            }
            _ => None,
        }
    }

    /// Every device fact goes to the device check; the camera, host and system facts have no
    /// feature here yet.
    /// An open guide follows the page, the step and the window (06 section 4.4), as the device
    /// product's does: the place is the one the ? names.
    fn follows(&self, tops: &Tops<'_, Self>, view: &View<'_>) -> Vec<Addr<Self>> {
        let Some(app) = tops.app() else {
            return Vec::new();
        };
        let (key, free) = faraday_online::guide_spot(app, faraday_online::shown(app, view), view);
        faraday_device::frame::guide_follow(app.device(), app.frame().sheets(), view, key, free)
            .map(|m| Addr::App(Msg::Device(m)))
            .into_iter()
            .chain(tops.vaults().and_then(|vaults| {
                faraday_vaults::Msg::gpg_backups(vaults, app.device().gpg_backups())
                    .map(Addr::Vaults)
            }))
            .collect()
    }

    /// A camera fact goes down the holder's path the frame records (06 §6.2), to the device
    /// composite while it holds the camera; with no holder it is dropped, and a frame wipes as it
    /// drops.
    fn fact(&self, tops: &Tops<'_, Self>, fact: Stream) -> Option<Addr<Self>> {
        match fact {
            Stream::Camera(fact) => tops
                .app()
                .filter(|app| app.frame().camera().is_some())
                .map(|_| Addr::App(Msg::Device(faraday_device::Msg::CameraFact(fact)))),
            Stream::Devices(fact) => Some(Addr::App(Msg::Device(faraday_device::Msg::Devices(
                fact.into(),
            )))),
            // A file dragged over the window edges the app's frame.
            Stream::Host(faraday_port::event::HostFact::Hovered(on)) => {
                Some(Addr::App(Msg::file_dragged(on)))
            }
            Stream::Host(_) | Stream::System(_) => None,
        }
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

    /// A vault page's press would show a secret: the device check is asked.
    fn reveal_asked(&self, gate: Gate) -> Option<Addr<Self>> {
        Some(Addr::App(Msg::Device(faraday_device::Msg::Devices(
            faraday_devices::Msg::Reveal(gate),
        ))))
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

    /// The vault owner's camera ask: the device's scan opens, and what it reads goes back to the
    /// owner with this ticket.
    fn scan_asked(&self, ticket: Ticket, scan: ScanFor) -> Option<Addr<Self>> {
        Some(Addr::App(Msg::Device(faraday_device::Msg::AreaAsked(
            faraday_device::Area::Vaults(ticket),
            faraday_device::Ask::Scan(scan),
        ))))
    }

    /// A secret the vault owner shows as a code: the device's code sheet opens with it, marked
    /// Secret.
    fn secret_code(
        &self,
        title: faraday_kernel::feature::CodeTitle,
        text: ScanText,
    ) -> Option<Addr<Self>> {
        Some(Addr::App(Msg::Device(faraday_device::Msg::SecretCode(
            title, text,
        ))))
    }

    /// A secret the vault owner made (a GPG key's revocation certificate): the device's Secret out
    /// sheet takes it.
    fn secret_offered(&self, secret: Box<faraday_kernel::SecretOut>) -> Option<Addr<Self>> {
        Some(Addr::App(Msg::Device(faraday_device::Msg::secrets_offer(
            *secret,
        ))))
    }

    /// A record's page in an open vault leads to the page of the wallet or key it loaded.
    fn vault_leads(&self, lead: faraday_kernel::feature::VaultLead) -> Option<Addr<Self>> {
        Some(Addr::App(Msg::Device(faraday_device::Msg::VaultLeads(
            lead,
        ))))
    }

    /// A Secure Boot record of an open vault was chosen: the device's Secure Boot keys sheet comes
    /// over its page.
    fn secure_boot(&self, record: faraday_kernel::feature::SecureBootRecord) -> Option<Addr<Self>> {
        Some(Addr::App(Msg::Device(faraday_device::Msg::SecureBoot(
            record,
        ))))
    }

    /// A public text of the vault owner's (a GPG public key): the code sheet opens with it.
    fn public_code(&self, code: faraday_kernel::PublicCode) -> Option<Addr<Self>> {
        Some(Addr::App(Msg::Device(faraday_device::Msg::public_code(
            code,
        ))))
    }

    /// Vault contents' Add of a key its backup flow makes: the wallets area's flow begins or
    /// resumes.
    fn key_flow(&self, flow: faraday_kernel::feature::KeyFlow) -> Option<Addr<Self>> {
        Some(Addr::App(Msg::Device(faraday_device::Msg::key_flow(flow))))
    }

    /// What the camera read for the vault owner's ask.
    fn scan_read(&self, ticket: Ticket, text: ScanText) -> Option<Addr<Self>> {
        Some(Addr::Vaults(faraday_vaults::Msg::Scanned(ticket, text)))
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
        Some(Addr::App(Msg::Device(faraday_device::Msg::UnlockAnswered(
            ticket, answer,
        ))))
    }

    /// The stick visit's Write with the settings row ticked: the settings owner's text goes to the
    /// device composite, which hands it to the visit.
    fn settings_text(&self, tops: &Tops<'_, Self>) -> Option<Addr<Self>> {
        Some(Addr::App(Msg::Device(faraday_device::Msg::settings_text(
            &tops.settings().file_text(),
        ))))
    }

    /// A vault page's press needs the stick out: the device's one Pull sheet asks for it.
    fn pull_asked(&self) -> Option<Addr<Self>> {
        Some(Addr::App(Msg::Device(faraday_device::Msg::PullAsked)))
    }

    /// The stick is out: the vault owner's held press carries on.
    fn stick_out(&self) -> Option<Addr<Self>> {
        Some(Addr::Vaults(faraday_vaults::Msg::StickOut))
    }

    /// The visit wrote the settings file over the boot stick's: the settings owner holds it.
    fn settings_written(&self) -> Option<Addr<Self>> {
        Some(Addr::Settings(faraday_settings::Msg::OnStick))
    }

    /// A Tools tile that opens a vault page: the frame shows Vaults, whose owner then opens the
    /// tile.
    fn vault_tool(&self, tool: faraday_kernel::Tool) -> Vec<Addr<Self>> {
        vec![
            Addr::App(Msg::Open(Page::Vaults(faraday_vaults::Page::Vaults))),
            Addr::Vaults(faraday_vaults::Msg::Tool(tool)),
        ]
    }

    /// The GPG key tile's Restore from a paperkey: the frame shows Vaults, whose owner then opens
    /// the Restore a GPG key sheet.
    fn restore_gpg(&self) -> Vec<Addr<Self>> {
        vec![
            Addr::App(Msg::Open(Page::Vaults(faraday_vaults::Page::Vaults))),
            Addr::Vaults(faraday_vaults::Msg::RestoreGpg),
        ]
    }

    /// A vault's Unlock left with the vault locked: the page that asked for it is shown again.
    fn unlock_left(&self) -> Option<Addr<Self>> {
        Some(Addr::App(Msg::UnlockDone))
    }

    /// Load with a passphrase from a page short of a key: the vault owner's sheet of the seeds
    /// kept with no passphrase opens over that page.
    fn vault_seeds(&self, wallet: faraday_kernel::WalletId) -> Option<Addr<Self>> {
        Some(Addr::Vaults(faraday_vaults::Msg::seeds(wallet)))
    }

    /// A key's details' Add to vault is the vault list's own Save of that key.
    fn vault_save(&self, key: faraday_kernel::KeyId, fp: [u8; 4]) -> Option<Addr<Self>> {
        Some(Addr::Vaults(faraday_vaults::Msg::save_key(
            key,
            faraday_bip::keys::Fingerprint(fp),
        )))
    }

    /// A setup code scanned on another page goes to the vault owner, for the vault named.
    fn setup_code(
        &self,
        ticket: Ticket,
        text: ScanText,
        into: faraday_kernel::feature::SetupInto,
    ) -> Option<Addr<Self>> {
        Some(Addr::Vaults(faraday_vaults::Msg::SetupCode(
            ticket, text, into,
        )))
    }

    /// Its answer: the scan is told, and the frame shows Vaults only where the code was taken.
    fn setup_answered(
        &self,
        ticket: Ticket,
        answer: faraday_kernel::feature::SetupAnswer,
    ) -> Vec<Addr<Self>> {
        let told = Addr::App(Msg::Device(faraday_device::Msg::SetupAnswered(
            ticket, answer,
        )));
        match answer {
            faraday_kernel::feature::SetupAnswer::Taken => vec![
                told,
                Addr::App(Msg::Open(Page::Vaults(faraday_vaults::Page::Vaults))),
            ],
            faraday_kernel::feature::SetupAnswer::Refused => vec![told],
        }
    }

    /// A vault file's line in Files: the frame shows Vaults, whose owner then opens the vault on
    /// that file as asked; Add to vault is answered on Files, which stays shown.
    fn vault_file(
        &self,
        file: faraday_kernel::FileId,
        name: UnlockName,
        ask: faraday_kernel::feature::VaultAsk,
    ) -> Vec<Addr<Self>> {
        let shown = ask.shows_a_vault().then(|| {
            Addr::App(match ask {
                // The page that asked is kept, to be shown again when the vault is open.
                faraday_kernel::feature::VaultAsk::UnlockAndBack => Msg::UnlockAndBack,
                _ => Msg::Open(Page::Vaults(faraday_vaults::Page::Vaults)),
            })
        });
        shown
            .into_iter()
            .chain([Addr::Vaults(faraday_vaults::Msg::FileAsked(
                file, name, ask,
            ))])
            .collect()
    }

    /// Set the time is the settings owner's page: the frame shows Settings, which the owner then
    /// puts on Set the time.
    fn set_time_asked(&self) -> Vec<Addr<Self>> {
        vec![
            Addr::App(Msg::Open(Page::Settings(faraday_settings::Page::Settings))),
            Addr::Settings(faraday_settings::Msg::Press(
                faraday_settings::Press::OpenSetTime,
            )),
        ]
    }

    /// GPG's sign sheet asks for Set the time and its way back (F63): the app keeps the page
    /// shown and shows Settings, which the owner then puts on Set the time.
    fn set_time_and_back(&self) -> Vec<Addr<Self>> {
        vec![
            Addr::App(Msg::SetTimeAndBack),
            Addr::Settings(faraday_settings::Msg::Press(
                faraday_settings::Press::OpenSetTime,
            )),
        ]
    }

    /// Set the time is done: the app shows again the page that asked with its way back, and GPG
    /// asks again for the files whose read the trip dropped.
    fn set_time_done(&self) -> Vec<Addr<Self>> {
        vec![
            Addr::App(Msg::SetTimeDone),
            Addr::Vaults(faraday_vaults::Msg::set_time_done()),
        ]
    }

    /// The window's close asks the Power sheet, which ends with Quit in an online mode.
    fn close_asked(&self, _tops: &Tops<'_, Self>) -> Option<Addr<Self>> {
        Some(Addr::App(Msg::Device(faraday_device::Msg::Power(
            faraday_power::Msg::Show(faraday_power::Which::Power),
        ))))
    }

    /// The page and its sheets; the strip is the window's foot, drawn over them unless its
    /// Samples sheet is open, when it is a sheet of its own.
    fn frame(
        &self,
        tops: &Tops<'_, Self>,
        view: &View<'_>,
        show: &Show<'_>,
        ui: &mut Ui<'_, Press>,
    ) {
        let Some(app) = tops.app() else {
            return;
        };
        let Some(mut screen) =
            crate::present::screen(app, tops.settings(), tops.vaults(), view, show)
        else {
            return;
        };
        // The page declares its session pane; the frame fills it with the session owner's.
        if let Some(session) = tops.session() {
            let jobs = app.device().jobs(view);
            let mut pane = faraday_session::present_with(
                session,
                view,
                show,
                app.device().spend_under_way().as_ref(),
                app.device().landed(),
                &jobs,
            )
            .into_pane();
            // The open row's details stand in the tile's place, the row marked in the pane.
            if let Some(row) = app.open_row() {
                let open = match row {
                    faraday_kernel::session::Opened::Key(key) => {
                        faraday_present::SessionPress::Key(key)
                    }
                    faraday_kernel::session::Opened::File(file) => {
                        faraday_present::SessionPress::File(file)
                    }
                };
                if let Some(details) = faraday_session::details(session, &open, view, show, &jobs) {
                    pane = pane.selecting(&open);
                    screen.body.fill_details(details);
                }
            }
            screen.body.fill_session(pane);
        }
        // Where a preview of another size is shown the strip is the host's, drawn beside the
        // app's frame (`Root::host`); the app's frame is the whole of what is drawn here, and the
        // Samples sheet over it where one is open.
        if previewed(view) {
            let at = screen
                .over
                .iter()
                .position(|(_, o)| matches!(o, Over::Strip(m) if !m.sheet_open()));
            if let Some(at) = at {
                screen.over.remove(at);
            }
            faraday_present::draw(&screen, ui);
            return;
        }
        // The strip rests along the foot, drawn after the page; with its Samples sheet open it
        // stays a sheet of the screen.
        let at = screen
            .over
            .iter()
            .position(|(_, o)| matches!(o, Over::Strip(m) if !m.sheet_open()));
        let strip = at.map(|at| screen.over.remove(at));
        // The page is drawn in the window less the strip, which stands along the foot.
        faraday_online::above_strip(ui, |ui| {
            faraday_present::draw(&screen, ui);
        });
        // Over a sheet the strip is still drawn and is the window's, not the app's: the aids of
        // the sheet on show and More take their presses over it, and the strip's own controls
        // (the sticks, Size, Samples) none of the presses the sheet shields.
        if let Some((_, strip)) = strip {
            if screen.over.is_empty() {
                strip.draw(ui);
            } else {
                let mark = ui.presses_mark();
                strip.draw(ui);
                ui.keep_presses_since(mark, |p| !strip_own(p));
            }
        }
    }

    /// The strip and its menus along the window's foot, with the edge round the app's frame
    /// standing at `frame`, drawn over the window the preview's frame stands in.
    fn host(
        &self,
        tops: &Tops<'_, Self>,
        view: &View<'_>,
        show: &Show<'_>,
        ui: &mut Ui<'_, Press>,
        frame: HostFrame,
    ) {
        let Some(app) = tops.app() else {
            return;
        };
        let Some(mut screen) =
            crate::present::screen(app, tops.settings(), tops.vaults(), view, show)
        else {
            return;
        };
        let Some(at) = screen
            .over
            .iter()
            .position(|(_, o)| matches!(o, Over::Strip(_)))
        else {
            return;
        };
        let (_, Over::Strip(strip)) = screen.over.remove(at) else {
            return;
        };
        let round = (frame.x, frame.y, frame.w, frame.h);
        // Over a sheet the strip is still drawn and is the window's, as in the window's own
        // size: the aids of the sheet on show and More take their presses, the strip's own
        // controls none of the presses the sheet shields.
        if screen.over.is_empty() {
            strip.draw_round(ui, round);
        } else {
            let mark = ui.presses_mark();
            strip.draw_round(ui, round);
            ui.keep_presses_since(mark, |p| !strip_own(p));
        }
    }
}

/// Whether a preview of another size is shown: the app's frame is that size and the strip the
/// host's.
fn previewed(view: &View<'_>) -> bool {
    view.facts
        .display
        .preview
        .is_some_and(|p| p.chosen.is_some())
}

/// A press of the strip's own controls other than More, which a sheet up shields.
fn strip_own(press: &Press) -> bool {
    matches!(press, Press::App(p) if p.strip_own())
}

/// Whether a key typed on this page of the device app goes to its feature rather than the focus
/// ring.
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

    /// Invariant: Faraday Demo asks the Lock sheet for a mode change and gives the pick up when that sheet closes without locking, as the device does.
    /// Regression: The hooks stay at their default, so a mode pick arms the settings owner with no sheet shown and the next plain lock changes the mode.
    /// Owner: app
    #[test]
    fn a_mode_change_asks_the_lock_sheet_and_a_closed_sheet_cancels_it() {
        let root = Demo {
            options: DemoOptions {
                text: None,
                transfer: false,
            },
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

    /// Invariant: Faraday Demo's import unlock ask goes to the vault owner with its ticket, file, name and passphrase, and the owner's answer goes to the device composite's Files area inside the online app with the ticket.
    /// Regression: The hooks stay at their default, so the import's passphrase is dropped and the import waits on "Unlocking" for ever.
    /// Owner: app
    #[test]
    fn the_import_unlock_ask_and_its_answer_keep_their_ticket() {
        let root = Demo {
            options: DemoOptions {
                text: None,
                transfer: false,
            },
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
