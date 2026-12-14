use faraday_kernel::{Gate, Message};
use faraday_keys::vault::VaultId;
use faraday_port::event::Key;
use faraday_present::Pressed;
use faraday_text::Text;

/// The messages of the codes page.
#[derive(Message)]
pub enum Msg {
    /// A press on the page.
    Press(Press),
    /// A key typed in the search box.
    #[withheld]
    Key(Key),
    /// The codes screen is shown over the vaults open, each with the name its file carries
    /// (sent by the vault composite): the codes are worked out once.
    #[withheld]
    Show(Vec<(VaultId, Text)>),
    /// A vault was closed (its slot is gone): its rows go.
    #[withheld]
    Closed(VaultId),
    /// The device check's answer to the Show that asked for the codes (06 §7), for the screen's
    /// reveal part, which opens only on the answer to its own ask.
    Revealed(faraday_kernel::reveal::Answer),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// A row's press: the entry opens in its vault (Inside a vault, on the record).
    #[withheld]
    OpenEntry(VaultId, usize),
    /// "Set the time": the settings owner's page, opened first when no clock was checked.
    SetTime,
    /// Showing the codes would show secrets: the device check answers with `Msg::Revealed`; no
    /// code is made before it.
    Reveal(Gate),
    /// "Scan a setup code": the camera asks for a TOTP setup code (`ScanFor::Entries`); what it
    /// reads goes to the entry form of the vault last shown (the vault owner's).
    Scan,
    /// "Add an entry": the entry form of the vault last shown (Inside a vault's, which saves it).
    Add,
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// The row at this place in the list drawn.
    Row(usize),
    /// The search box, to type in it.
    Search,
    /// A press on the search box's words: the caret goes where it landed (the text-field part's
    /// own press).
    SearchAt(faraday_text_field::Press),
    /// A key typed in the search box.
    SearchKey(faraday_port::event::Typed),
    /// The search box emptied.
    SearchClear,
    /// The search view put away, by Back or Escape over it on a compact window (04 §12.6.5): the
    /// box is emptied and typing leaves it.
    SearchAway,
    /// Set the time, the top row's button.
    SetTime,
    /// Add an entry.
    Add,
    /// Scan a setup code.
    Scan,
    /// Show the codes: asks the device check, as often as it is pressed while no answer holds.
    Show,
    /// Leave the codes screen.
    Back,
}
