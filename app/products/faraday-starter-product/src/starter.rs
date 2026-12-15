use faraday_bip::keys::Network;
use faraday_kernel::feature::{UnlockAnswer, UnlockName, UnlockText};
use faraday_kernel::{Carried, Facts, Mode, Modes, Public, Show, Ticket, View};
use faraday_organisms::Ui;
use faraday_port::event::Input;
use faraday_runtime::{Addr, Root, Stream, Tops};
use faraday_text::Text;

use crate::{Outside, Press};

/// The product value: `impl faraday_runtime::Root`; `App = Online`, `Outside = Outside`.
pub struct Starter {
    options: StarterOptions,
}

/// `--uninstall` (the Installed page with Uninstall asked) and `--image` (an image for
/// make-stick, as if dropped).
#[derive(Public)]
pub struct StarterOptions {
    /// Whether Uninstall is asked.
    pub uninstall: bool,
    /// The image for make-stick, as if dropped.
    pub image: Option<Text>,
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
    /// offer (Mainnet), is Practice (S9).
    fn mode(&self, carried: &mut Carried, _facts: &Facts) -> Mode {
        faraday_settings::carried_mode(carried, MODES, MODES[0])
    }

    fn press(_press: Press) -> Addr<Self> {
        todo!()
    }

    fn input(&self, _tops: &Tops<'_, Self>, _input: &Input) -> Option<Addr<Self>> {
        todo!()
    }

    fn fact(&self, _tops: &Tops<'_, Self>, _fact: Stream) -> Option<Addr<Self>> {
        todo!()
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

    fn close_asked(&self) -> Option<Addr<Self>> {
        todo!()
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

    /// A vault file's line in Files: the online app shows Vaults, whose owner then opens the
    /// vault on that file as asked.
    fn vault_file(
        &self,
        file: faraday_kernel::FileId,
        name: UnlockName,
        ask: faraday_kernel::feature::VaultAsk,
    ) -> Vec<Addr<Self>> {
        vec![
            Addr::App(faraday_online::Msg::Open(faraday_online::Page::Vaults(
                faraday_vaults::Page::Vaults,
            ))),
            Addr::Vaults(faraday_vaults::Msg::FileAsked(file, name, ask)),
        ]
    }

    fn frame(
        &self,
        _tops: &Tops<'_, Self>,
        _view: &View<'_>,
        _show: &Show<'_>,
        _ui: &mut Ui<'_, Press>,
    ) {
        todo!()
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
            options: StarterOptions {
                uninstall: false,
                image: None,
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

    /// Invariant: The Starter's import unlock ask goes to the vault owner with its ticket, file, name and passphrase, and the owner's answer goes to the device composite's Files area inside the online app with the ticket.
    /// Regression: The hooks stay at their default, so the import's passphrase is dropped and the import waits on "Unlocking" for ever.
    /// Owner: app
    #[test]
    fn the_import_unlock_ask_and_its_answer_keep_their_ticket() {
        let root = Starter {
            options: StarterOptions {
                uninstall: false,
                image: None,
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
