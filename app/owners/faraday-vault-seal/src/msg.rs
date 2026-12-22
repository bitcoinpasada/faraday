use faraday_kernel::Message;
use faraday_kernel::session::NoRandomness;
use faraday_keys::Refusal;
use faraday_keys::job::Sealed;
use faraday_keys::vault::VaultId;
use faraday_port::bytes::Bytes;
use faraday_present::Pressed;
use faraday_text::Text;

/// The messages of the seal.
#[derive(Message)]
pub enum Msg {
    /// A press on the page.
    Press(Press),
    /// What this computer has free, MiB, as a vault's seal starts, and the bytes to draw for it.
    Free(usize, Option<u32>),
    /// The session's answer to the draw for the vault being sealed.
    #[withheld]
    Drawn(Result<Bytes, NoRandomness>),
    /// The worker's answer: the sealed file, or why there is none.
    #[withheld]
    Sealed(Box<Done>),
    /// The Outbox took the file, or refused it.
    #[withheld]
    Put(Result<faraday_kernel::session::Placed, Refusal>),
}

/// A seal's answer: the file (encrypted, so public) or why there is none, with the vault and the
/// name it was sealed for.
pub struct Done {
    pub(crate) sealed: Sealed,
    pub(crate) id: VaultId,
    pub(crate) name: Text,
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {}

/// What a press on this feature's page sends: none, the seal has no page of its own.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {}
