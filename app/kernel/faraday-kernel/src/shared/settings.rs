//! The settings owner's state and changes (03 §7.2, §7.3).

use faraday_port::values::Orientation;

use super::change;
use crate::message::Public;

/// The settings owner's pages (06 §4.2). The kernel's, as `vaults::Page` is.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The Settings page.
    Settings,
    /// The page that sets the time.
    SetTime,
}

/// The person's choices: the settings owner's state, lent to `View`.
#[derive(Public)]
pub struct Settings {
    /// Minutes without input before the session locks; 0 for never.
    pub idle_lock_min: u16,
    /// Minutes without input before the machine powers off; 0 for never. Offline only.
    pub idle_off_min: u16,
    /// How long each frame of an animated code stays up.
    pub qr_frame_ms: u32,
    /// The time zone, minutes east of UTC; `None` until the person chooses one.
    pub zone_min: Option<i16>,
    /// Set the time's offset against the adapter's clock.
    pub offset_secs: i64,
    /// The clock was set or kept by the person.
    pub checked: bool,
    /// The look of the screens.
    pub appearance: Appearance,
    /// The size of the screen's content, in percent.
    pub scale_pct: u16,
    /// Which way a panel that can turn shows the app.
    pub rotation: Orientation,
    /// Remembered: the amounts kept with a seal.
    pub seal_amounts: bool,
    /// Remembered: the nonce check's history.
    pub nonce_history: bool,
    /// The running Faraday's version: the settings owner sets it from its `VERSION` (its own
    /// crate's version, which is the product's: `main`'s 0.2.0, the one other crates do not
    /// carry) when it starts; it is not what About shows when a build ID is set. Not a choice, and the file
    /// never holds it. Empty only in a `Settings` no owner has made (the first-start values
    /// below). Empty or `0.0.0` is no version a release can be compared with.
    pub version: &'static str,
    /// A choice differs from what the boot stick holds (or, with no settings file there, from
    /// the first-start values): Files' In Faraday lists a Settings row then, and not before
    /// (`main`'s `settings_changed`). The settings owner works it out after each change; it is
    /// not a choice, and the file never holds it.
    pub differs_from_stick: bool,
}

impl Settings {
    /// Whether a choice is on no stick, so that a start from the boot stick would not have it: one
    /// the settings file holds and the boot stick's does not (`differs_from_stick`), or one of the
    /// two the file never holds, set by the person. The clock is not a choice
    /// ([`Settings::time_set`]).
    #[must_use]
    pub fn kept_nowhere(&self) -> bool {
        let first = Settings::default();
        self.differs_from_stick
            || self.seal_amounts != first.seal_amounts
            || self.nonce_history != first.nonce_history
    }

    /// Whether the person set a time that is not the computer's own clock.
    #[must_use]
    pub fn time_set(&self) -> bool {
        self.offset_secs != 0
    }
}

/// 05 §4.1: the values of a first start, which the settings owner starts from and the runtime
/// lends where that owner is not yet built.
impl Default for Settings {
    fn default() -> Self {
        Settings {
            idle_lock_min: 30,
            idle_off_min: 60,
            qr_frame_ms: 500,
            zone_min: None,
            offset_secs: 0,
            checked: false,
            appearance: Appearance {
                theme: ThemeId(0),
                dark: false,
                contrast: Contrast::Standard,
                text: TextSize::Standard,
                motion: Motion::On,
            },
            scale_pct: 100,
            rotation: Orientation::Landscape,
            seal_amounts: true,
            nonce_history: false,
            version: "",
            differs_from_stick: false,
        }
    }
}

/// The kernel's own appearance values, which the runtime maps to the kit's `Theme` and
/// `TextSize` when it builds the `Ui` (04 §12.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Appearance {
    /// The colour theme.
    pub theme: ThemeId,
    /// Whether the theme is dark.
    pub dark: bool,
    /// The contrast level of the palette.
    pub contrast: Contrast,
    /// The text size.
    pub text: TextSize,
    /// Whether pages, steps and sheets move (`docs/MOTION.md` §3, F352).
    pub motion: Motion,
}

/// A theme by its place in the kit's scheme table.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct ThemeId(pub u8);

/// How strong the contrast is.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Contrast {
    /// The standard contrast.
    Standard,
    /// A stronger contrast.
    Medium,
    /// The strongest contrast.
    High,
}

/// How large the text is.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum TextSize {
    /// The standard text size.
    Standard,
    /// A larger text size.
    Large,
    /// The largest text size.
    Larger,
}

/// The one Motion setting (F352): On by default on every machine and screen. Off is Reduce
/// motion: nothing slides, glides, coasts, stretches or fades.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Motion {
    /// Pages and steps fade; sheets and the guide slide in.
    On,
    /// Everything changes at once.
    Off,
}

/// One choice of `Settings`.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Choice {
    /// The idle time before the device locks.
    IdleLock(u16),
    /// The idle time before the screen turns off.
    IdleOff(u16),
    /// The time one QR frame is shown.
    QrFrame(u32),
    /// The time zone.
    Zone(i16),
    /// The look of the screens.
    Appearance(Appearance),
    /// The scale of the screens.
    Scale(u16),
    /// The screen's orientation.
    Rotation(Orientation),
    /// Whether amounts in a seal are kept.
    SealAmounts(bool),
    /// Whether the nonce history is kept.
    NonceHistory(bool),
}

/// A choice set from outside the settings owner (the Starter's Appearance).
pub struct Set(pub Choice);

/// What the settings owner is asked to change.
pub enum Change {
    /// Sets one choice.
    Set(Set),
}

/// The answers to the settings owner's changes.
pub enum Done {
    /// The choice was set.
    Set(()),
}

/// What the settings owner says changed: the clock set or kept, or any other choice.
pub enum Changed {
    /// The clock changed.
    Clock,
    /// The choices changed.
    Choices,
}

change!(Settings, Set => (), ());
