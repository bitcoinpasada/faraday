use faraday_kernel::{AnyChange, ChangeId, KeyId, Message, WalletId};
use faraday_port::Failure;
use faraday_port::bytes::Entropy;
use faraday_present::Pressed;

/// The messages of the session owner.
#[derive(Message)]
#[expect(
    clippy::large_enum_variant,
    reason = "the enum carries the domain's real types, which differ in size; a value is moved once"
)]
pub enum Msg {
    /// A press on the page.
    Press(Press),
    /// The answer to a change this owner was given.
    #[withheld]
    Given(ChangeId, AnyChange),
    /// The adapter's answer to the entropy the session asked for itself.
    #[withheld]
    Entropy(Result<Entropy, Failure>),
    /// A passphrase check's job ended: the change it answers and whether the passphrase matched.
    #[withheld]
    PassChecked(ChangeId, bool),
    /// A comparison's job ended: the change it answers and what it found.
    #[withheld]
    Compared(
        ChangeId,
        Result<faraday_kernel::session::Compared, faraday_keys::Refusal>,
        Option<faraday_keys::TakenCheck>,
    ),
    /// A held file's hash job ended: the change it answers and what the file is to the digest.
    #[withheld]
    HeldCompared(ChangeId, faraday_kernel::session::HeldDigest),
    /// A Krux code's open ended: the change it answers and the contents or why there are none.
    #[withheld]
    KefOpened(
        ChangeId,
        Result<faraday_kernel::session::KefOpened, faraday_kernel::session::OpenFailure>,
    ),
    /// A Krux code's seal ended: the change it answers and the code, or why there is none.
    #[withheld]
    KefSealed(
        ChangeId,
        Result<Vec<u8>, faraday_kernel::session::SealFailure>,
    ),
    /// A vanity search's slice ended: the change it answers and the counter the next slice starts
    /// at, or what the search ended in.
    #[withheld]
    Searched(ChangeId, crate::search::Slice),
    /// The timed run ended: the change it answers and whether it ran to its end.
    #[withheld]
    KefTimed(ChangeId, bool),
    /// A job that works out the key a loaded key's words and a passphrase make ended: the change
    /// it answers, what is to be done with the key and the key, whole.
    #[withheld]
    Passphrased(
        ChangeId,
        faraday_kernel::session::PassphraseThen,
        faraday_keys::job::KeysLoaded,
    ),
    /// A signing job ended: the change it answers and what it made, the round in it.
    #[withheld]
    Signed(ChangeId, faraday_keys::job::Signing),
    /// A message-signing job ended: the change it answers, the key's fingerprint (to read its hold
    /// again) and the answer.
    #[withheld]
    MessageSigned(
        ChangeId,
        faraday_bip::keys::Fingerprint,
        Result<faraday_psbt::message::Signed, faraday_kernel::session::MessageRefusal>,
    ),
    /// An aezeed read's job ended: the change it answers and the read, whole.
    #[withheld]
    AezeedRead(ChangeId, faraday_keys::lightning::AezeedRead),
    /// A vault key's load job ended: the change it answers, the fingerprint chosen and the keys,
    /// whole.
    #[withheld]
    VaultKeyLoaded(
        ChangeId,
        faraday_bip::keys::Fingerprint,
        faraday_keys::job::KeysLoaded,
    ),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

pub use faraday_kernel::Top as Out;

/// What a press on the session pane sends. The session answers none of them: the frame routes
/// each to the feature that opens what it names (the key's, the wallet's, Files).
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A key's row: open the key.
    Key(KeyId),
    /// A wallet's row: open the wallet.
    Wallet(WalletId),
    /// The Files row of the Waiting band.
    Files,
}
