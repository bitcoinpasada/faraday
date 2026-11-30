use faraday_kernel::{Gate, Message};
use faraday_keys::vault::VaultId;
use faraday_port::event::Key;
use faraday_present::Pressed;

#[derive(Message)]
pub enum Msg {
    Press(Press),
    /// A key typed in the search box.
    #[withheld]
    Key(Key),
    /// A vault was kept open: its page is shown, with the name its tab carries.
    #[withheld]
    Open(VaultId, faraday_text::Text),
    /// A vault was closed (its slot is gone): its tab goes.
    #[withheld]
    Closed(VaultId),
    /// The page is shown for a vault already open (View contents).
    #[withheld]
    Show(VaultId),
    /// The records changed under the page: what costly work found is made again.
    Refresh,
    /// The device check cleared the press that would show a secret.
    Cleared(Gate),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// A press that would show a secret: the device check answers `Cleared` (06 §7).
    Reveal(Gate),
}

/// A secret of a record, behind an eye.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Secret {
    /// A key's words.
    Words,
    /// A key's or a passphrase record's BIP-39 passphrase.
    Passphrase,
    /// A note's text.
    Note,
    /// An entry's password.
    Password,
    /// An entry's notes.
    EntryNotes,
    /// An entry's TOTP secret.
    Totp,
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// The tab of the `i`th vault open.
    Tab(usize),
    /// A kind of record, an index of the kinds.
    Kind(usize),
    /// The page of the record at this index.
    Item(usize),
    /// Back from an item to the list of its kind.
    ItemBack,
    /// The eye of one secret of the selected record.
    Eye(Secret),
    /// The search box, to type in it.
    Search,
    /// The search box emptied.
    SearchClear,
    /// Leave the contents page.
    Back,
}
