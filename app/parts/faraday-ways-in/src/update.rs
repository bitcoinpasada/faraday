//! The ways in's messages: the form pick, and what the word grid under it is sent.

use faraday_forms::Form;
use faraday_kernel::{Ctx, Effects, Message, Never, Public};
use faraday_text_field as field;
use faraday_word_grid as grid;

use crate::state::State;

/// What a press on this part sends; its owner's `Press` holds it.
#[derive(Public, PartialEq)]
pub enum Press {
    /// A form chosen from the chips, by its code in the table of forms.
    Form(u8),
    /// Other forms: the rest of the forms are shown, or put away again.
    OtherForms,
    /// Scan a code; the owner asks the scanner.
    Scan,
    /// A SeedQR; the owner opens what reads one.
    SeedQr,
    /// Add a key; the owner opens it.
    AddAKey,
    /// An LND aezeed; the owner opens what reads one.
    Aezeed,
    /// A press on the word grid.
    Grid(grid::Press),
    /// A press on the text field of the forms typed as text: typing goes to it, or its caret is
    /// placed.
    Field(field::Press),
}

/// The messages of the ways in.
#[derive(Message)]
pub enum Msg {
    /// A press on the part.
    Press(Press),
    /// A message for the word grid: a key, a fill, a clear.
    Grid(grid::Msg),
    /// A message for the text field: a key, a fill, a clear. Taken only while the form being
    /// typed is one the field types.
    Field(field::Msg),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// Handles one message and gives the effects.
pub fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Never> {
    match msg {
        Msg::Press(Press::Form(code)) => {
            if let Some(form) = Form::from_code(code) {
                state.choose_form(form);
            }
        }
        // The chevron opens the rows of the other forms and, pressed again, puts them away.
        Msg::Press(Press::OtherForms) => state.other_forms = !state.other_forms,
        // The owner acts on these: the part holds nothing for them.
        Msg::Press(Press::Scan | Press::SeedQr | Press::AddAKey | Press::Aezeed) => {}
        Msg::Press(Press::Grid(press)) => {
            let _ = grid::update(&mut state.grid, grid::Msg::Press(press), cx);
        }
        Msg::Press(Press::Field(press)) => field_msg(state, field::Msg::Press(press), cx),
        Msg::Grid(msg) => {
            let _ = grid::update(&mut state.grid, msg, cx);
        }
        Msg::Field(msg) => field_msg(state, msg, cx),
    }
    Effects::none()
}

/// The text field's message, where the form being typed is typed in it: the forms of the word
/// grid have no text to take a key.
fn field_msg(state: &mut State, msg: field::Msg, cx: &Ctx<'_>) {
    if state.types_in_field() {
        let _ = field::update(&mut state.field, msg, cx);
    }
}
