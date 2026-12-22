//! What a product keeps of the on-screen keyboard (04 §12.6.7, K20): its layers, and whether it was
//! brought up or put away by hand. The device app and Faraday Demo each hold one and fill their
//! frame's keyboard from it; the screen template decides when it is drawn.

use faraday_kernel::Show;
use faraday_organisms::Shown;
use faraday_organisms::keyboard::{Keys, OskPress};
use faraday_templates::screen::Keyboard;

/// What a press of the keyboard's own does to it, as a product's `update` names it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OskAct {
    /// Shift, on or off.
    Shift,
    /// A letter was typed with Shift on: it goes off.
    ShiftOff,
    /// The symbol layer, on or off.
    Symbols,
    /// Show keyboard: up by hand.
    Show,
    /// Hide keyboard: down until a field or Show is pressed.
    Hide,
    /// The wide bar's button: up, or away again.
    Toggle,
}

/// The on-screen keyboard's state on the page shown. A page left and a lock put it away.
#[derive(Default, faraday_kernel::AtLock)]
pub struct Osk {
    /// The next letter is a capital.
    #[lock(session)]
    shift: bool,
    /// The symbol layer stands in place of the letters.
    #[lock(session)]
    symbols: bool,
    /// Brought up by the bar's button, or the small panel's Show keyboard.
    #[lock(session)]
    up: bool,
    /// The small panel's Hide keyboard was pressed, and no field or Show since.
    #[lock(session)]
    down: bool,
}

impl Osk {
    /// One press of the keyboard's own. A letter, Backspace and Done are the field's route.
    pub fn act(&mut self, act: OskAct) {
        match act {
            OskAct::Shift => self.shift = !self.shift,
            OskAct::ShiftOff => self.shift = false,
            OskAct::Symbols => self.symbols = !self.symbols,
            OskAct::Show | OskAct::Hide => {
                self.up = act == OskAct::Show;
                self.down = !self.up;
            }
            OskAct::Toggle => self.up = !self.up,
        }
    }

    /// A page left: the next one's keyboard comes up by itself, with its letters and Shift off.
    pub fn put_away(&mut self) {
        *self = Osk::default();
    }

    /// The frame's keyboard as this state has it: `act` is the press of each of the keyboard's own
    /// keys, `button` the bar button's.
    #[must_use]
    pub fn keyboard<'s, R>(
        &self,
        act: fn(OskPress) -> R,
        button: R,
        show: &Show<'s>,
    ) -> Keyboard<'s, R> {
        let s = show.strings();
        let keys = Keys {
            shift: self.shift,
            symbols: self.symbols,
            ..Keys::default()
        };
        Keyboard {
            up: self.up,
            down: self.down,
            button: Some((button, Shown::plain(s.tip_keyboard))),
            rows: Some((
                Shown::plain(s.bar_menu_show_keyboard),
                Shown::plain(s.bar_menu_hide_keyboard),
            )),
            ..Keyboard::for_fields(Shown::plain(s.app_done), keys, act)
        }
    }
}
