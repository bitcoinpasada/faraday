//! The ways in's state: the form being typed, the word grid under it and the text field of the
//! forms typed as text.

use faraday_forms::{Form, Typing};
use faraday_kernel::{AtLock, Holds};
use faraday_text_field as field;
use faraday_word_grid as grid;

/// The most a share's or a Seed XOR part's words take typed, in bytes: 33 words of at most 8
/// letters, spaced, with room.
const SHARE_MOST: usize = 400;
/// The most an LND aezeed's 24 words take typed: 24 words of at most 8 letters, spaced, with room.
const AEZEED_MOST: usize = 250;
/// The most a codex32 string takes typed (its longest is 127 characters).
const CODEX32_MOST: usize = 128;
/// The most an extended key or a hex seed takes typed: well over the 112 characters of the longest
/// key and the 128 digits of a 64-byte seed, and the keys crate refuses what is not one.
const LINE_MOST: usize = 256;

/// What the text field of `form` takes. Every form typed as text is secret: with a stick in the
/// field takes no key (`docs/SECURITY-MODEL.md`).
#[must_use]
pub fn field_rules(form: Form) -> field::Rules {
    let secret = field::Rules::secret();
    match form.typing() {
        Typing::ShareWords | Typing::PartWords => secret.latin().capped(SHARE_MOST),
        Typing::Codex32 => secret.alnum().capped(CODEX32_MOST),
        Typing::OneLine => secret.capped(LINE_MOST),
        // The grid holds what these are typed into; the field stays empty.
        Typing::Words | Typing::ElectrumWords | Typing::NotTyped => secret,
    }
}

/// What the text field of an LND aezeed's words takes: Latin letters and spaces, secret.
#[must_use]
pub fn aezeed_rules() -> field::Rules {
    field::Rules::secret().latin().capped(AEZEED_MOST)
}

/// Whether `form` is typed in the text field: a share's words, a string, a key or a seed on one
/// line. The words forms are typed on the word grid and the Krux form is read, never typed.
#[must_use]
pub fn types_in_field(form: Form) -> bool {
    matches!(
        form.typing(),
        Typing::ShareWords | Typing::PartWords | Typing::Codex32 | Typing::OneLine
    )
}

/// Which form of key is being typed, whether the chips of the other forms are shown, the word grid
/// the words forms type into and the text field the other typed forms use. The form is a plain
/// fact; the grid and the field hold what is typed.
pub struct State {
    pub(crate) form: Form,
    pub(crate) other_forms: bool,
    pub(crate) grid: grid::State,
    pub(crate) field: field::State,
    /// The field is typing an LND aezeed's words, a way the table of forms does not list.
    pub(crate) aezeed: bool,
}

impl Default for State {
    fn default() -> State {
        State::new()
    }
}

impl State {
    /// The words form, the other forms put away.
    #[must_use]
    pub fn new() -> State {
        State {
            form: Form::Words,
            other_forms: false,
            grid: grid::State::new(),
            field: field::State::new(field_rules(Form::Words)),
            aezeed: false,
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

    /// Puts the rows of the other forms away, the form and what is typed as they are.
    pub fn put_away_other_forms(&mut self) {
        self.other_forms = false;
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

    /// The text field of the forms typed as text.
    #[must_use]
    pub fn field(&self) -> &field::State {
        &self.field
    }

    /// The text field, to change.
    pub fn field_mut(&mut self) -> &mut field::State {
        &mut self.field
    }

    /// Whether what is typed goes to the text field: the form being typed is typed as text, or
    /// an aezeed's words are.
    #[must_use]
    pub fn types_in_field(&self) -> bool {
        self.aezeed || types_in_field(self.form)
    }

    /// Whether the field types an LND aezeed's words.
    #[must_use]
    pub fn aezeed(&self) -> bool {
        self.aezeed
    }

    /// Whether the codex32 string's field takes `?` for a character that cannot be read: only
    /// while a correction is wanted (`docs/CODEX32.md` §8.4). What is typed stays.
    pub fn take_unreadable(&mut self, on: bool) {
        if self.form == Form::Codex32 {
            let mark = char::from(faraday_bip::codex32::UNREADABLE);
            let rules = field_rules(Form::Codex32);
            self.field
                .set_rules(if on { rules.alnum_and(mark) } else { rules });
        }
    }

    /// The text field types an LND aezeed's words, empty (Convert's From, whose way the table of
    /// forms does not list); what a form held is forgotten.
    pub fn open_aezeed(&mut self) {
        self.choose_form(Form::Words);
        self.other_forms = false;
        self.aezeed = true;
        self.field = field::State::new(aezeed_rules());
    }

    /// Forgets what the form holds and shows `form` with the chips of the other forms. Electrum's
    /// words are typed on a grid of the English list at its own counts (`docs/KEY-FORMS.md` §8.1).
    pub fn choose_form(&mut self, form: Form) {
        self.grid = match form.typing() {
            Typing::ElectrumWords => grid::State::english_only(&faraday_bip::electrum::WORD_COUNTS),
            _ => grid::State::new(),
        };
        self.field = field::State::new(field_rules(form));
        self.aezeed = false;
        self.form = form;
        self.other_forms = true;
    }
}

impl AtLock for State {
    /// The one text (an aezeed, a key or a share) goes; the grid keeps its words, as `main`'s Add a
    /// key kept them.
    fn stick_arrived(&mut self) {
        self.grid.stick_arrived();
        self.field.stick_arrived();
    }

    fn holds(&self) -> Holds {
        self.grid.holds().merge(self.field.holds())
    }

    fn hide(&mut self) {
        self.grid.hide();
        self.field.hide();
    }

    fn at_lock(&mut self) {
        self.grid.at_lock();
        self.field.at_lock();
        self.field = field::State::new(field_rules(Form::Words));
        self.grid = grid::State::new();
        self.aezeed = false;
        self.form = Form::Words;
        self.other_forms = false;
    }
}
