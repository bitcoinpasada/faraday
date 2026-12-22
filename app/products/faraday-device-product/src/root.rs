use faraday_bip::keys::Network;
use faraday_kernel::feature::{ScanText, UnlockAnswer, UnlockName, UnlockText};
use faraday_kernel::{
    Carried, Facts, FrameSheet, Gate, Mode, Modes, Public, ScanFor, Show, Ticket, View,
};
use faraday_organisms::Ui;
use faraday_port::event::{Input, Key};
use faraday_runtime::{Addr, Nothing, Root, Stream, Tops};

use crate::{App, AppPress, Msg, Page, Press};

/// The product value: `impl faraday_runtime::Root`.
pub struct Device;

/// The device app takes no options (06 §2).
#[derive(Public)]
pub struct NoOptions;

/// S9: Mainnet, Testnet, Signet, Regtest.
/// The modes the product offers (S9), the list every `Mode` of `MODES` carries.
const OFFERED: Modes = Modes::new(&[1, 2, 3, 4]);

/// The modes the product runs in.
pub const MODES: &[Mode] = &[
    Mode {
        network: Network::Mainnet,
        practice: false,
        online: false,
        samples: None,
        offered: OFFERED,
    },
    Mode {
        network: Network::Testnet,
        practice: false,
        online: false,
        samples: None,
        offered: OFFERED,
    },
    Mode {
        network: Network::Signet,
        practice: false,
        online: false,
        samples: None,
        offered: OFFERED,
    },
    Mode {
        network: Network::Regtest,
        practice: false,
        online: false,
        samples: None,
        offered: OFFERED,
    },
];

impl Root for Device {
    type Settings = faraday_settings::Settings;
    type Session = faraday_session::Session;
    type Vaults = faraday_vaults::Vaults;
    type App = App;
    type Outside = Nothing;
    type Press = Press;
    type Options = NoOptions;
    const OUTSIDE: bool = false;
    /// The Pi's panel: a whole frame painted in bands across its cores (`docs/DRAW-COST.md` §6).
    const BANDS_ON_ARM: bool = true;

    /// The mode a lock carried (`docs/MODES.md` §4): a lock that changes the mode, or an empty
    /// session's move, comes back in the mode asked for; a power-on, or a mode the device does not
    /// offer, is Mainnet (06 §5.1).
    fn mode(&self, carried: &mut Carried, _facts: &Facts) -> Mode {
        faraday_settings::carried_mode(carried, MODES, MODES[0])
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
            // Settings' Lock, Remove every key and Power off buttons are the power feature's
            // (06 §4.3).
            Press::Settings(faraday_settings::Press::Lock) => Addr::App(Msg::Device(
                faraday_device::Msg::Power(faraday_power::Msg::Lock { asks_first: true }),
            )),
            Press::Settings(faraday_settings::Press::RemoveEvery) => Addr::App(Msg::Device(
                faraday_device::Msg::Power(faraday_power::Msg::RemoveKeys),
            )),
            // The compact list's Mode row opens the frame's mode sheet.
            Press::Settings(faraday_settings::Press::ModeSheet) => {
                Addr::App(Msg::Press(AppPress::ModeMenu))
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
            // The session pane and the one search beside Vaults' list are the frame's: the
            // search's field and results go to it, every row to the device (a key's opens its
            // details, a wallet's its page).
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
        let dice_typed = tops.vaults().is_some_and(faraday_vaults::dice_typed);
        // The vaults' sheet of seeds takes the keys over the page that asked for it.
        let seeds = tops.vaults().is_some_and(faraday_vaults::seeds_asked);
        let vaults_shown = app.frame().sheets().is_empty()
            && (seeds || matches!(app.frame().nav().shown(), Page::Vaults(_)));
        let device_page = match app.frame().nav().shown() {
            Page::Device(page) if app.frame().sheets().is_empty() && !seeds => Some(page),
            _ => None,
        };
        let search_shown = app.frame().sheets().is_empty()
            && match app.frame().nav().shown() {
                Page::Device(page) => page.has_search(),
                Page::Settings(_) => tops.settings().page() == faraday_settings::Page::Settings,
                Page::Vaults(_) => tops.vaults().is_some_and(faraday_vaults::on_list),
                _ => false,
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
        // else (06 gates table; `main`'s `put_away_idle_warning`).
        if let Some(msg) = faraday_device::frame::warning_keys(app.frame().sheets(), input) {
            return Some(Addr::App(Msg::Device(msg)));
        }
        // Over the New input sheet every key that reaches the root stays on it and goes to the
        // device check, which lets a quiet Enter in (F202): the frame took a focused control's
        // Enter, Escape (the sheet is held), a scroll and a pan first. Tab and Back-tab stay the
        // frame's, which moves the focus only where the root takes nothing. The quiet is judged
        // from the runtime's time of the key before (`Clock::prev_key_ms`), so every key restarts
        // the wait, these included.
        if app.frame().sheets().first() == Some(&FrameSheet::NewInput)
            && let Input::Key(k) = input
            && !matches!(k, Key::Tab | Key::BackTab)
        {
            return Some(Addr::App(Msg::Device(faraday_device::Msg::Devices(
                faraday_devices::Msg::SheetKey {
                    enter: *k == Key::Enter,
                },
            ))));
        }
        // Typing on Set the time goes to its fields (06 §4.3), and Back to Settings: while no
        // sheet is up, since Back goes first to the top sheet of the frame's stack.
        let set_time = app.frame().sheets().is_empty()
            && matches!(app.frame().nav().shown(), Page::Settings(_))
            && tops.settings().page() == faraday_settings::Page::SetTime;
        // The word list's keys: while its sheet is the top one every key is the sheet's.
        if let Some(msg) = faraday_device::frame::word_list_keys(app.frame().sheets(), input) {
            return Some(Addr::App(Msg::Device(msg)));
        }
        // The guide's keys (06 section 4.4): the sheet over the page takes keys first; the pane
        // beside it takes Find's typing only once Find was pressed, so a field of the page that
        // holds the focus keeps its own typing, and Escape and the back key put it away.
        if let Some(msg) =
            faraday_device::frame::guide_keys(app.device(), app.frame().sheets(), input)
        {
            return Some(Addr::App(Msg::Device(msg)));
        }
        // The help key opens the guide where the ? on the bar does: at the open step's section,
        // else the page's. Not over the frame's sheets and not on the failed self-test.
        let help = match app.frame().nav().shown() {
            Page::Device(page) => Some((Some(page), "")),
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
            Input::Key(Key::Char(c)) if set_time => {
                Some(Addr::Settings(faraday_settings::Msg::Typed(*c)))
            }
            Input::Key(Key::Backspace) if set_time => {
                Some(Addr::Settings(faraday_settings::Msg::Erase))
            }
            // Only where Set the time takes it: with the zone list open or no field focused the
            // focus ring moves instead. Shift-Tab stays on the ring: `main`'s Set the time had
            // no Shift-Tab.
            Input::Key(Key::Tab) if set_time && tops.settings().takes_tab() => {
                Some(Addr::Settings(faraday_settings::Msg::Tab))
            }
            Input::Key(Key::Enter) if set_time => {
                Some(Addr::Settings(faraday_settings::Msg::Enter))
            }
            Input::Key(Key::Escape) if set_time => {
                Some(Addr::Settings(faraday_settings::Msg::Escape))
            }
            // Back on Set the time goes back to Settings, the owner's page and the nav's.
            Input::Back if set_time => Some(Addr::Settings(faraday_settings::Msg::Escape)),
            Input::Back | Input::Key(Key::Escape) => Some(Addr::App(AppPress::Back.into())),
            Input::Forward => Some(Addr::App(AppPress::Forward.into())),
            // A vault page's fields take their keys by their own route; only Make a new vault's dice
            // entry, which declares none, has them from here. Escape stays Back.
            Input::Key(Key::Char(c)) if vaults_shown && dice_typed => {
                Some(Addr::Vaults(faraday_vaults::Msg::Key(Key::Char(*c))))
            }
            Input::Key(k @ (Key::Backspace | Key::Enter)) if vaults_shown && dice_typed => {
                Some(Addr::Vaults(faraday_vaults::Msg::Key(*k)))
            }
            // Typing on a menu page goes to the one search (06 §4.3) before the field was
            // pressed; once it is focused the field's own route takes the keys.
            Input::Key(Key::Char(c)) if search_shown => Some(search(Key::Char(*c))),
            Input::Key(Key::Backspace) if search_shown => Some(search(Key::Backspace)),
            // Typing on a page of the device app goes to the feature whose field it holds.
            // Tab and Shift-Tab stay with the focus ring; Enter goes only where the feature
            // uses it (Vanity's Start, Child keys' and New key's Next, Add a key's Add, Files' Rename popups).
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

    /// The device check's facts go to the device check (06 §6.1). A camera fact goes down the
    /// holder's path the frame records (06 §6.2), to the device composite while it holds the
    /// camera; with no holder it is dropped, and a frame wipes as it drops. The host and system
    /// facts have no feature in this app yet. A held device's press is placed here (F202).
    fn fact(&self, tops: &Tops<'_, Self>, fact: Stream) -> Option<Addr<Self>> {
        use faraday_port::event::DevicesFact as F;
        let fact = match fact {
            Stream::Devices(fact) => fact,
            Stream::Camera(fact) => {
                return tops
                    .app()
                    .filter(|app| app.frame().camera().is_some())
                    .map(|_| Addr::App(Msg::Device(faraday_device::Msg::CameraFact(fact))));
            }
            Stream::Host(_) | Stream::System(_) => return None,
        };
        let devices = |msg| Some(Addr::App(Msg::Device(faraday_device::Msg::Devices(msg))));
        match fact {
            F::Tapped { id, at } => devices(held_press(tops, id.0, at)),
            F::Usb(_)
            | F::Screen(_)
            | F::Unread(_)
            | F::BootUsb(_)
            | F::NewInput { .. }
            | F::Typed { .. }
            | F::Used { .. }
            | F::Gone { .. }
            | F::Trust { .. } => devices(fact.into()),
        }
    }

    /// An open guide follows the page, the step and the window (06 section 4.4): the one place
    /// it is worked out is `faraday_device::frame::guide_place`, which the ? reads too.
    fn follows(&self, tops: &Tops<'_, Self>, view: &View<'_>) -> Vec<Addr<Self>> {
        let Some(app) = tops.app() else {
            return Vec::new();
        };
        let (key, free) = crate::guide_key::guide_spot(app, app.frame().nav().shown(), view);
        faraday_device::frame::guide_follow(app.device(), app.frame().sheets(), view, key, free)
            .map(|m| Addr::App(Msg::Device(m)))
            .into_iter()
            .chain(tops.vaults().and_then(|vaults| {
                faraday_vaults::Msg::gpg_backups(vaults, app.device().gpg_backups())
                    .map(Addr::Vaults)
            }))
            .collect()
    }

    /// A mode change shows the Lock sheet, which asks first.
    fn mode_lock_asked(&self, mode: u8) -> Option<Addr<Self>> {
        Some(Addr::App(Msg::Device(faraday_device::Msg::Power(
            faraday_power::Msg::ModeLock(mode),
        ))))
    }

    /// An empty session moves: the settings owner takes the mode, and no sheet is asked.
    fn mode_moved(&self, mode: u8) -> Addr<Self> {
        Addr::Settings(faraday_settings::Msg::Moved(mode))
    }

    /// The mode change's Lock sheet closed: the asked mode is given up.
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
            Msg::Leave
        } else {
            Msg::Away(faraday_kernel::FrameSheet::Menu)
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

    /// How the vault owner's unlock ended: the Files area takes it with the ticket.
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

    /// A card a search found: the frame shows Settings, whose owner then opens or focuses it.
    fn settings_found(&self, at: u8) -> Vec<Addr<Self>> {
        let Some(&part) = faraday_settings::CARDS.get(usize::from(at)) else {
            return Vec::new();
        };
        vec![
            Addr::App(Msg::Open(Page::Settings(faraday_settings::Page::Settings))),
            Addr::Settings(faraday_settings::Msg::Found(part)),
        ]
    }

    /// The device has no window.
    fn close_asked(&self, _tops: &Tops<'_, Self>) -> Option<Addr<Self>> {
        None
    }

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
        // The open row's details stand in the tile's place, the row marked in the pane.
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
        faraday_present::draw(&screen, ui);
    }
}

/// What a held device's press at `at` tells the device check (F202). Over any top sheet but its
/// New input sheet it only marks the device used (`Tapped`): it could not aim at what it did not
/// bring up. On that sheet it is placed on the controls the last frame drew, as drawn: its own
/// target is a hit on it, its own Ignore ignores it, and anything else (another device's control,
/// Use this pointer, the list of what was plugged in at start, no control at all) is a press
/// beside. Nothing a held device presses is passed on as the press it landed on.
fn held_press(
    tops: &Tops<'_, Device>,
    id: u32,
    at: faraday_port::values::Point,
) -> faraday_devices::Msg {
    use faraday_devices::{Hit, Msg as D, Press as P};
    let on_its_sheet = tops
        .app()
        .is_some_and(|app| app.frame().sheets().first() == Some(&FrameSheet::NewInput));
    if !on_its_sheet {
        return D::Tapped { id };
    }
    let pressed = match tops.pressed_at(at) {
        Some(Press::App(AppPress::Device(faraday_device::Press::Devices(p)))) => Some(p),
        _ => None,
    };
    match pressed {
        Some(P::Target { id: t, step, of }) if *t == id => D::Hit {
            id,
            hit: Hit::Target {
                step: *step,
                of: *of,
            },
        },
        Some(P::Ignore(t)) if *t == id => D::Press(P::Ignore(id)),
        _ => D::Hit {
            id,
            hit: Hit::Beside,
        },
    }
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

    /// Invariant: Settings' Lock and Power off buttons reach the power feature, which asks first, and every other Settings press stays with the settings owner.
    /// Regression: Lock on Settings locks with no question, or Power off does nothing because the settings owner takes a press that is not its own.
    /// Owner: app
    #[test]
    fn settings_lock_and_power_off_go_to_the_power_feature() {
        let to = |p| <Device as Root>::press(Press::Settings(p));
        assert!(matches!(
            to(faraday_settings::Press::Lock),
            Addr::App(Msg::Device(faraday_device::Msg::Power(
                faraday_power::Msg::Lock { asks_first: true }
            )))
        ));
        assert!(matches!(
            to(faraday_settings::Press::PowerAsk),
            Addr::App(Msg::Device(faraday_device::Msg::Power(
                faraday_power::Msg::Show(faraday_power::Which::Power)
            )))
        ));
        assert!(matches!(
            to(faraday_settings::Press::OpenSetTime),
            Addr::Settings(_)
        ));
    }

    /// Invariant: A vault page's ask for the device check reaches the device check, and its answer goes back to the vault owner.
    /// Regression: the vault area's reveals were dropped, so no eye, Show as QR or code ever showed on the device.
    /// Owner: app
    #[test]
    fn the_vault_owners_reveal_goes_to_the_device_check_and_back() {
        #[expect(
            clippy::disallowed_methods,
            reason = "the test makes a gate of the vault owner's space to see it routed"
        )]
        let gate = Gate::of_vaults(4).unwrap_or(Gate::app(0));
        assert!(Device.cleared(Gate::app(4)).is_none());
        assert!(matches!(
            Device.reveal_asked(gate),
            Some(Addr::App(Msg::Device(faraday_device::Msg::Devices(
                faraday_devices::Msg::Reveal(_)
            ))))
        ));
        assert!(matches!(
            Device.cleared(gate),
            Some(Addr::Vaults(faraday_vaults::Msg::Cleared(_)))
        ));
    }

    /// Invariant: The vault owner's camera ask opens the device's scan for that ticket's asker, and what the scan read goes back to the vault owner with the ticket; no other top state is given it.
    /// Regression: The vault owner's paperkey scan reached no camera, or its answer went to a top state that had not asked.
    /// Owner: app
    #[test]
    fn the_vault_owners_camera_ask_and_its_answer_keep_their_ticket() {
        let ticket = faraday_kernel::Waiting::default().begin();
        let Some(Addr::App(Msg::Device(faraday_device::Msg::AreaAsked(
            faraday_device::Area::Vaults(t),
            faraday_device::Ask::Scan(ScanFor::Text),
        )))) = Device.scan_asked(ticket, ScanFor::Text)
        else {
            panic!("the scan opens for the vault owner")
        };
        assert_eq!(t, ticket);
        let Some(Addr::Vaults(faraday_vaults::Msg::Scanned(t, text))) =
            Device.scan_read(ticket, ScanText::of("00 04 ff"))
        else {
            panic!("the read goes to the vault owner")
        };
        assert_eq!(t, ticket);
        assert_eq!(text.as_str(), "00 04 ff");
    }

    /// Invariant: The import's unlock ask goes to the vault owner with its ticket, file, name and passphrase, and the owner's answer goes to the device's Files area with the ticket; no other top state is given either.
    /// Regression: The import's vault was never given to the vault owner, or its answer went to a top state that had not asked, so a vault stayed locked or the import waited for ever.
    /// Owner: app
    #[test]
    fn the_import_unlock_ask_and_its_answer_keep_their_ticket() {
        let ticket = faraday_kernel::Waiting::default().begin();
        let file = faraday_kernel::FileId::minted(3);
        let Some(Addr::Vaults(faraday_vaults::Msg::UnlockAsked(t, f, name, pass))) = Device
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
        let Some(Addr::App(Msg::Device(faraday_device::Msg::UnlockAnswered(
            t,
            UnlockAnswer::Wrong,
        )))) = Device.unlock_answered(ticket, UnlockAnswer::Wrong)
        else {
            panic!("the answer goes to the device's Files area")
        };
        assert_eq!(t, ticket);
    }

    /// Invariant: The codes screen is opened by the vault owner when the frame shows it, and Set the time from a vault page shows Settings and then puts the settings owner on Set the time.
    /// Regression: The frame showed the codes page without the owner opening it, and Set the time from the codes screen did nothing.
    /// Owner: app
    #[test]
    fn the_codes_screen_and_set_the_time_reach_their_owners() {
        assert!(matches!(
            Device.vaults_shown(faraday_vaults::Page::Codes),
            Some(Addr::Vaults(faraday_vaults::Msg::Codes))
        ));
        assert!(matches!(
            Device.vaults_shown(faraday_vaults::Page::Vaults),
            Some(Addr::Vaults(faraday_vaults::Msg::Pressed))
        ));
        let asked = Device.set_time_asked();
        assert!(matches!(
            asked.as_slice(),
            [
                Addr::App(Msg::Open(Page::Settings(_))),
                Addr::Settings(faraday_settings::Msg::Press(
                    faraday_settings::Press::OpenSetTime
                ))
            ]
        ));
    }
}
