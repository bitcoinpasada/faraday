//! The ways in's state: the form being typed and the word grid under it.

use faraday_forms::{Form, Typing};
use faraday_kernel::{AtLock, Holds};
use faraday_word_grid as grid;

/// The word counts Electrum's words are typed at (`faraday_bip::electrum::WORD_COUNTS`).
const ELECTRUM_COUNTS: [u8; 2] = [12, 13];

/// Which form of key is being typed, whether the chips of the other forms are shown, and the word
/// grid the words form types into. The form is a plain fact; the grid holds what is typed.
pub struct State {
    pub(crate) form: Form,
    pub(crate) other_forms: bool,
    pub(crate) grid: grid::State,
}

impl State {
    /// The words form, the other forms put away; `on_keys`: every list's words go on the word
    /// keyboard.
    #[must_use]
    pub fn new(on_keys: bool) -> State {
        State {
            form: Form::Words,
            other_forms: false,
            grid: grid::State::new(on_keys),
        }
    }

    /// The form being typed.
    #[must_use]
    pub fn form(&self) -> Form {
        self.form
    }

    /// The chips of the other forms are shown.
    #[must_use]
    pub fn other_forms(&self) -> bool {
        self.other_forms
    }

    /// The word grid.
    #[must_use]
    pub fn grid(&self) -> &grid::State {
        &self.grid
    }

    /// The word grid, to change.
    pub fn grid_mut(&mut self) -> &mut grid::State {
        &mut self.grid
    }

    /// Forgets what the form holds and shows `form` with the chips of the other forms. Electrum's
    /// words are typed on a grid of the English list at its own counts (`docs/KEY-FORMS.md` §8.1).
    pub fn choose_form(&mut self, form: Form) {
        let on_keys = self.grid.on_keys();
        self.grid = match form.typing() {
            Typing::ElectrumWords => grid::State::english_only(on_keys, &ELECTRUM_COUNTS),
            _ => grid::State::new(on_keys),
        };
        self.form = form;
        self.other_forms = true;
    }
}

impl AtLock for State {
    fn holds(&self) -> Holds {
        self.grid.holds()
    }

    fn hide(&mut self) {
        self.grid.hide();
    }

    fn at_lock(&mut self) {
        self.grid.at_lock();
        let on_keys = self.grid.on_keys();
        self.grid = grid::State::new(on_keys);
        self.form = Form::Words;
        self.other_forms = false;
    }
}
