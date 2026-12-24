//! What the settings owner carries through a lock (05 §7.4): the person's choices, and the mode
//! asked for. A change of mode the person chose keeps the mode alone, as `main` does: the choices
//! are then the boot stick's file's again, or the first start's. Both entries are `Public`.

use faraday_kernel::settings::{Settings, TextSize};
use faraday_kernel::{Carried, CarryName, CarryValue, Mode, Public};
use faraday_text::Text;

use crate::file;

/// The carry's `settings` entry: the choices and the clock, kept across a lock.
pub const SETTINGS: CarryName = CarryName::new("settings.kept", false);

/// The carry's `mode` entry: the mode asked for, which takes effect at this lock and which
/// `Root::mode` reads (05 §7.5).
pub const MODE: CarryName = faraday_kernel::MODE_ASKED;

/// What a session is in: a network, or Practice (the public samples on Testnet). `main`'s
/// `modes::Mode`. The kernel's `Mode` is built only by a product crate (S9), which maps this one.
#[derive(Public, CarryValue, Copy, PartialEq, Eq)]
pub enum ModeAsked {
    /// Practice: the public samples on Testnet.
    Practice,
    /// The Bitcoin main network.
    Mainnet,
    /// The Bitcoin test network.
    Testnet,
    /// The signet test network.
    Signet,
    /// The local regression-test network.
    Regtest,
}

impl ModeAsked {
    /// The number of this mode in `Mode::index` and in `Top::ModeLock`.
    pub(crate) fn index(self) -> u8 {
        match self {
            ModeAsked::Practice => 0,
            ModeAsked::Mainnet => 1,
            ModeAsked::Testnet => 2,
            ModeAsked::Signet => 3,
            ModeAsked::Regtest => 4,
        }
    }

    /// The mode of a `Mode::index` (the kernel's number for the mode a scope is built in).
    #[must_use]
    pub fn of_index(i: u8) -> ModeAsked {
        match i {
            0 => ModeAsked::Practice,
            1 => ModeAsked::Mainnet,
            3 => ModeAsked::Signet,
            4 => ModeAsked::Regtest,
            _ => ModeAsked::Testnet,
        }
    }
}

/// The settings as the carry holds them: the file's body text (read back with the stick's rules
/// off, so an idle time may be never), what the file does not hold, and what the boot stick holds.
#[derive(Public, CarryValue)]
pub struct Kept {
    body: Text,
    offset_secs: i64,
    checked: bool,
    seal_amounts: bool,
    nonce_history: bool,
    on_stick: Option<Text>,
}

impl Kept {
    pub(crate) fn of(s: &Settings, on_stick: Option<&str>) -> Kept {
        Kept {
            body: Text::of(&file::body(s)),
            offset_secs: s.offset_secs,
            checked: s.checked,
            seal_amounts: s.seal_amounts,
            nonce_history: s.nonce_history,
            on_stick: on_stick.map(Text::of),
        }
    }

    /// The settings these hold, over the defaults, and what the boot stick held.
    pub(crate) fn settings(&self) -> (Settings, Option<String>) {
        let mut s = Settings::default();
        file::read_kept(&mut s, self.body.as_str());
        s.offset_secs = self.offset_secs;
        s.checked = self.checked;
        s.seal_amounts = self.seal_amounts;
        s.nonce_history = self.nonce_history;
        (s, self.on_stick.as_ref().map(|t| t.as_str().to_owned()))
    }
}

/// The mode a lock carried (`MODE`), of the product's `modes`: the one whose `Mode::index` it
/// names, else `fallback`, as where none was carried (`docs/MODES.md` §4: no file, or anything
/// else in it, is the default). The entry is taken, so it is read once.
pub fn carried_mode(carried: &mut Carried, modes: &[Mode], fallback: Mode) -> Mode {
    carried
        .take::<ModeAsked>(MODE)
        .and_then(|asked| modes.iter().find(|m| m.index() == asked.index()))
        .copied()
        .unwrap_or(fallback)
}

/// A product's starting text size (Faraday Demo's `--text`, `docs/TEXT-SIZE.md` §6): where no
/// settings were carried, the first build starts from the first-start values with `text`; a
/// build a lock carried settings to keeps the person's.
pub fn start_text(carried: &mut Carried, text: TextSize) {
    start_look(carried, Some(text), false);
}

/// A product's starting look: the text size the settings file kept and whether this computer's
/// own setting is dark (the Starter's, `docs/STARTER.md` §5.2, §5.3). Where no settings were
/// carried, the first build starts from the first-start values with them; a build a lock
/// carried settings to keeps the person's.
pub fn start_look(carried: &mut Carried, text: Option<TextSize>, dark: bool) {
    if text.is_none() && !dark {
        return;
    }
    if let Some(kept) = carried.take::<Kept>(SETTINGS) {
        carried.put(SETTINGS, &kept);
        return;
    }
    let mut s = Settings::default();
    if let Some(text) = text {
        s.appearance.text = text;
    }
    s.appearance.dark = dark;
    carried.put(SETTINGS, &Kept::of(&s, None));
}
