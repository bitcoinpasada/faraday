use faraday_kernel::Message;
use faraday_port::event::Typed;
use faraday_present::Pressed;

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the page's controls.
    Press(Press),
    /// The Send text field's own message: a press on it, a key or what the last frame drew.
    /// Withheld: it carries typed text.
    #[withheld]
    Field(faraday_text_field::Msg),
    /// A key typed in the Send text field, as its route sends it. Withheld: it is typed text.
    #[withheld]
    Typed(Typed),
    /// The computer's answer to Open folder: whether the folder opened.
    Opened(bool),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        match press {
            Press::Field(p) => Msg::Field(faraday_text_field::Msg::Press(p)),
            Press::Typing(typed) => Msg::Typed(typed),
            other => Msg::Press(other),
        }
    }
}

/// What the feature tells its parent: nothing.
#[derive(Message)]
pub enum Out {}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// The Send text field's box: typing goes to it.
    Field(faraday_text_field::Press),
    /// A key typed in the Send text field, as the field's route sends it.
    Typing(Typed),
    /// Clear: the text goes, and its code with it.
    Clear,
    /// Show as QR: the text's code under the field.
    Show,
    /// The code shown is put away.
    Hide,
    /// Open folder: the Downloads folder Send lists, on the computer.
    OpenFolder,
}
