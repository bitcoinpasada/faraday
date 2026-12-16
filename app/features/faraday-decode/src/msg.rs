use faraday_kernel::{Ending, FileId, FlowMsg, Message, ScanFor};
use faraday_port::event::Key;
use faraday_present::{PressOf, Pressed};
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::{
    DecodeFlow, DecodeOwn, DecodeStep, NonceFlow, NonceOwn, NonceStep, SignerFlow, SignerOwn,
    SignerStep,
};

/// What the feature is told: its flow's messages.
#[derive(Message)]
pub enum Msg {
    /// A message of Decode's flow. Withheld whole, as the field's own messages are: a key or a
    /// fill may be a mistyped secret.
    #[withheld]
    Flow(FlowMsg<DecodeStep, DecodeOwn>),
    /// A message of Check a signer's flow. Withheld whole: a file's bytes and a scan's text.
    #[withheld]
    Signer(FlowMsg<SignerStep, SignerOwn>),
    /// A message of the Nonce check's flow. Withheld whole: a file's bytes.
    #[withheld]
    Nonce(FlowMsg<NonceStep, NonceOwn>),
}

impl Msg {
    /// A held transaction or PSBT is decoded: the file is read and the Result card opens on it.
    #[must_use]
    pub fn file(id: FileId) -> Msg {
        Msg::Flow(FlowMsg::Own(DecodeOwn::File(id)))
    }

    /// A key typed on the page, for Type it's field.
    #[must_use]
    pub fn key(key: Key) -> Msg {
        Msg::Flow(FlowMsg::Own(DecodeOwn::Field(
            faraday_text_field::Msg::Key(key),
        )))
    }

    /// A scan's answer, read as if typed and Next pressed.
    #[must_use]
    pub fn scanned(text: SecretText) -> Msg {
        Msg::Flow(FlowMsg::Own(DecodeOwn::Scanned(text)))
    }

    /// Check a signer opens: a kept flow as it was, else on the default pair Files holds.
    #[must_use]
    pub fn signer_open() -> Msg {
        Msg::Signer(FlowMsg::Own(SignerOwn::Open))
    }

    /// Files' ⋮ **Check a signer**: the flow opens afresh with this file as Returned.
    #[must_use]
    pub fn signer_file(id: FileId) -> Msg {
        Msg::Signer(FlowMsg::Own(SignerOwn::File(id)))
    }

    /// Sign a transaction's **Compare**: Check a signer opens afresh on the pair, this file of
    /// Files as Sent and the PSBT under review (`bytes`, named `name`) as Returned.
    #[must_use]
    pub fn signer_pair(id: FileId, bytes: faraday_port::bytes::Bytes, name: Text) -> Msg {
        Msg::Signer(FlowMsg::Own(SignerOwn::Pair(id, bytes, name)))
    }

    /// The Nonce check opens: a file on show as it was, else the files to check.
    #[must_use]
    pub fn nonce_open() -> Msg {
        Msg::Nonce(FlowMsg::Own(NonceOwn::Open))
    }

    /// A scan's answer for Check a signer's card that asked.
    #[must_use]
    pub fn signer_scanned(text: SecretText) -> Msg {
        Msg::Signer(FlowMsg::Own(SignerOwn::Scanned(text)))
    }

    /// A scan's answer for Check a signer's card that asked, as a binary PSBT's bytes.
    #[must_use]
    pub fn signer_scanned_code(code: faraday_port::bytes::Bytes) -> Msg {
        Msg::Signer(FlowMsg::Own(SignerOwn::ScannedCode(code)))
    }

    /// A scan's answer that is no UTF-8 (a binary PSBT), read as a PSBT.
    #[must_use]
    pub fn scanned_code(code: faraday_port::bytes::Bytes) -> Msg {
        Msg::Flow(FlowMsg::Own(DecodeOwn::ScannedCode(code)))
    }

    /// The clipboard's text, for the field.
    #[must_use]
    pub fn pasted(text: SecretText) -> Msg {
        Msg::Flow(FlowMsg::Own(DecodeOwn::Pasted(text)))
    }
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Flow(press.into())
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// Ask for a scan.
    Scan(ScanFor),
    /// Open Files, where a transaction is brought in.
    Files,
    /// **Bring in from** the stick that is in: its visit, from this page.
    Stick,
    /// Load a wallet, from a transaction taken apart while none is loaded: Restore opens.
    LoadWallet,
    /// The transaction as a code on the QR sheet: what it holds and its text.
    Code(faraday_kernel::CodeOf, faraday_text::Text),
    /// The flow ended.
    Leave(Ending),
    /// Check a signer's Result asks for a key by its fingerprint: **Load the seed** on a key that
    /// signed (`seed`), whose seed must make that fingerprint, or **Load {fp}** on a key only the
    /// fee bump names, which any form of the key answers (`docs/SIGNER-CHECK.md` §12, §11.5).
    LoadKey {
        /// The key's master fingerprint.
        fingerprint: [u8; 4],
        /// A key that signed: its seed, checked against the fingerprint.
        seed: bool,
    },
    /// The Nonce check's **Decode it**: Decode opens on this file.
    DecodeFile(FileId),
}

impl From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on Decode's page sends: the flow's.
pub type Press = PressOf<DecodeFlow>;

/// What a press on Check a signer's page sends: its flow's.
pub type SignerOf = PressOf<SignerFlow>;

/// What a press on the Nonce check's page sends: its flow's.
pub type NonceOf = PressOf<NonceFlow>;

impl From<NonceOf> for Msg {
    fn from(press: NonceOf) -> Msg {
        Msg::Nonce(press.into())
    }
}

impl From<SignerOf> for Msg {
    fn from(press: SignerOf) -> Msg {
        Msg::Signer(press.into())
    }
}

/// What a press on Decode's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum DecodePress {
    /// Type it: the field opens.
    TypeIt,
    /// Another transaction: the field again, its text kept to be mended.
    Another,
    /// The field's box: typing goes to it.
    Field(faraday_text_field::Press),
    /// The field's Clear.
    Clear,
    /// The transaction's hex is shown or hidden.
    Hex,
    /// The transaction as a code.
    Code,
    /// A held transaction is chosen.
    File(FileId),
    /// Scan a transaction.
    Scan,
    /// Open Files.
    Files,
    /// **Bring in from** the stick that is in.
    Stick,
    /// Load a wallet.
    LoadWallet,
}

impl From<DecodePress> for DecodeOwn {
    fn from(press: DecodePress) -> DecodeOwn {
        match press {
            DecodePress::TypeIt => DecodeOwn::TypeIt,
            DecodePress::Another => DecodeOwn::Another,
            DecodePress::Field(p) => DecodeOwn::Field(faraday_text_field::Msg::Press(p)),
            DecodePress::Clear => DecodeOwn::Clear,
            DecodePress::Hex => DecodeOwn::Hex,
            DecodePress::Code => DecodeOwn::Code,
            DecodePress::File(id) => DecodeOwn::File(id),
            DecodePress::Scan => DecodeOwn::Scan,
            DecodePress::Files => DecodeOwn::Files,
            DecodePress::Stick => DecodeOwn::Stick,
            DecodePress::LoadWallet => DecodeOwn::LoadWallet,
        }
    }
}
