use faraday_kernel::session::MessageAt;
use faraday_kernel::{CodeOf, Ending, FileId, FlowMsg, Message, SampleAsk, ScanFor, WalletId};
use faraday_present::{FlowPress, Pressed};
use faraday_text::secret::SecretText;

use crate::{CheckOwn, CheckStep, Format, Page, SignOwn, SignStep};

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A message of the sign flow.
    Sign(FlowMsg<SignStep, SignOwn>),
    /// A message of the check flow.
    Check(FlowMsg<CheckStep, CheckOwn>),
    /// Show a page of the feature: its flow stands as it was left.
    Show(Page),
}

impl Msg {
    /// Sign a message begun at an address Check an address found: a wallet's receive address by
    /// the wallet, any other (a change address, a key's standard account's) at the key's full
    /// path.
    #[must_use]
    pub fn sign_at(at: MessageAt) -> Msg {
        Msg::Sign(FlowMsg::Own(SignOwn::At(at)))
    }

    /// The message to sign, as a scan read it: a secret text from the scan on.
    #[must_use]
    pub fn scanned_message(text: SecretText) -> Msg {
        Msg::Sign(FlowMsg::Own(SignOwn::Scanned(text)))
    }

    /// A read card's **Sign this message**: Sign a message begins afresh with this text, as it was
    /// scanned, as the message.
    #[must_use]
    pub fn sign_text(text: SecretText) -> Msg {
        Msg::Sign(FlowMsg::Own(SignOwn::Text(text)))
    }

    /// Files' **Sign this message** on a text file of the Inbox: Sign a message begins afresh and
    /// takes the file's words as the message.
    #[must_use]
    pub fn sign_file(id: FileId) -> Msg {
        Msg::Sign(FlowMsg::Own(SignOwn::File(id)))
    }

    /// Files' **Check** on a signed message's file: Check a signed message reads it.
    #[must_use]
    pub fn check_file(id: FileId) -> Msg {
        Msg::Check(FlowMsg::Own(CheckOwn::File(id)))
    }
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        match press {
            Press::Sign(p) => Msg::Sign(p.into()),
            Press::Check(p) => Msg::Check(p.into()),
        }
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// Show one of its pages (06 §4.3).
    Open(Page),
    /// Ask for a scan.
    Scan(ScanFor),
    /// A flow ended.
    Leave(Ending),
    /// Open this wallet (Check a signed message found its address in it).
    Wallet(WalletId),
    /// The take-away's Write: this file of the Outbox goes to the stick.
    Write(faraday_text::Text),
    /// Show this text as a code on the public code sheet.
    Code(CodeOf, faraday_text::Text),
    /// Check a signed message's Open Files: the Files page, where a signed message comes in.
    Files,
    /// **Bring in from** the stick that is in: its visit, from this page.
    Stick,
    /// Practice's Use a sample on Check a signed message: the sample signed message comes into
    /// the Inbox.
    Sample(SampleAsk),
}

impl From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on Sign a message's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum SignPress {
    /// A wallet's row.
    Wallet(WalletId),
    /// The receive address one before or after.
    Index(i8),
    /// Scan the message.
    Scan,
    /// The field's box: typing goes to it, the caret where the press landed.
    Field(faraday_text_field::Press),
    /// A key typed in the field, from the route the runtime sends keys through (04 §12.6.7).
    FieldKey(faraday_port::event::Typed),
    /// Pick the signature's format.
    Format(Format),
    /// Sign the message.
    Sign,
    /// Start again with another message.
    Another,
    /// The take-away's Write to the stick.
    Write,
    /// The take-away's Show as QR.
    Qr,
}

impl From<SignPress> for SignOwn {
    fn from(press: SignPress) -> SignOwn {
        match press {
            SignPress::Wallet(id) => SignOwn::Wallet(id),
            SignPress::Index(by) => SignOwn::Index(by),
            SignPress::Scan => SignOwn::Scan,
            SignPress::Field(p) => SignOwn::Field(faraday_text_field::Msg::Press(p)),
            SignPress::FieldKey(t) => SignOwn::Field(faraday_text_field::Msg::Key(t.key)),
            SignPress::Format(f) => SignOwn::Format(f),
            SignPress::Sign => SignOwn::Sign,
            SignPress::Another => SignOwn::Another,
            SignPress::Write => SignOwn::Write,
            SignPress::Qr => SignOwn::Qr,
        }
    }
}

/// What a press on Check a signed message's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum CheckPress {
    /// A signed message's file of the Inbox.
    File(FileId),
    /// Scan a signed message.
    Scan,
    /// Paste a signed message: the clipboard's text is checked.
    Paste,
    /// Open Files, where a signed message comes in.
    Files,
    /// **Bring in from** the stick that is in.
    Stick,
    /// Practice's Use a sample: the sample signed message comes into the Inbox.
    Sample,
    /// Start again with another message.
    Another,
    /// Open the wallet the address was found in.
    OpenWallet,
}

impl From<CheckPress> for CheckOwn {
    fn from(press: CheckPress) -> CheckOwn {
        match press {
            CheckPress::File(id) => CheckOwn::File(id),
            CheckPress::Scan => CheckOwn::Scan,
            CheckPress::Paste => CheckOwn::Paste,
            CheckPress::Files => CheckOwn::Files,
            CheckPress::Stick => CheckOwn::Stick,
            CheckPress::Sample => CheckOwn::Sample,
            CheckPress::Another => CheckOwn::Another,
            CheckPress::OpenWallet => CheckOwn::OpenWallet,
        }
    }
}

/// What a press on this feature's page sends: the flow shown's.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A press on the sign flow's controls.
    Sign(FlowPress<SignStep, SignPress>),
    /// A press on the check flow's controls.
    Check(FlowPress<CheckStep, CheckPress>),
}
