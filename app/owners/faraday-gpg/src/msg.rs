use faraday_kernel::vaults::GpgRefusal;
use faraday_kernel::{Gate, Message, Public, ScanFor};
use faraday_keys::gpg::Restored;
use faraday_keys::vault::VaultId;
use faraday_port::Text;
use faraday_port::event::Key;
use faraday_present::Pressed;

#[derive(Message)]
pub enum Msg {
    Press(Press),
    /// A GPG key of an open vault is shown: its page, by vault and place in it.
    #[withheld]
    Show(VaultId, usize),
    /// The device check cleared the gate the paperkey's eye asked (06 §7).
    Cleared(Gate),
    /// A key typed while a paperkey line takes typing.
    #[withheld]
    Key(Key),
    /// A public key's file was chosen to restore from, with the name each open vault shows.
    /// Withheld: it begins a restore, whose lines are secret.
    #[withheld]
    Begin(Vec<u8>, Vec<(VaultId, Text)>),
    /// The vault owner answered an edit of the key's record.
    Edited(Which, Result<(), GpgRefusal>),
    /// The renewed key's public file was offered to the Outbox; whether it went in.
    Placed(bool),
    /// A paperkey code was scanned: its lines are taken at once in place of those typed.
    #[withheld]
    Code(Vec<u8>),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// The paperkey's eye would show a secret: the device check answers `Cleared`; the paperkey
    /// is not made before.
    Reveal(Gate),
    /// "Set the time": the settings owner's page.
    SetTime,
    /// The key may sign at this time (Unix seconds of the clock), in this vault at this place:
    /// the signing page's files are the session's to hand over.
    #[withheld]
    Sign(VaultId, usize, u32),
    /// The key restored from the paperkey, to be kept where the plan says. Withheld: it holds
    /// the key's seeds.
    #[withheld]
    Restored(Box<Restored>),
    /// The camera is asked for a paperkey's code; the answer is `Msg::Code`, taken only while
    /// this ask is out.
    Scan(ScanFor),
}

/// Which edit of the record an answer is for.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Which {
    /// A renewal for this many years (0: never expires).
    Renew(u32),
    /// The key marked revoked.
    Revoke,
    /// The revocation certificate kept with the key.
    Keep,
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// The paperkey's eye: shows it behind the device check, or takes it off the screen.
    Eye,
    /// Sign a file with the key shown.
    Sign,
    /// The paperkey line typed so far ends here.
    Next,
    /// Line `n` of the paperkey and those after it are typed again.
    Again(u32),
    /// Restore the key from the lines checked.
    Restore,
    /// The camera reads the paperkey's code.
    Scan,
    /// The new term, in years (0: never), for Renew.
    Term(u32),
    /// Renew the key for the term chosen.
    Renew,
    /// Mark the key revoked (held).
    MarkRevoked,
    /// Keep the revocation certificate the key lacks.
    KeepRevocation,
}
