use faraday_kernel::{Ending, FlowMsg, Message, ScanFor, WalletId};
use faraday_present::{FlowPress, Pressed};

use crate::{CheckOwn, CheckStep, Format, Page, SignOwn, SignStep};

#[derive(Message)]
pub enum Msg {
    Sign(FlowMsg<SignStep, SignOwn>),
    Check(FlowMsg<CheckStep, CheckOwn>),
    /// Show a page of the feature: its flow stands as it was left.
    Show(Page),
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
    Scan,
    Format(Format),
    Sign,
    Another,
}

impl From<SignPress> for SignOwn {
    fn from(press: SignPress) -> SignOwn {
        match press {
            SignPress::Wallet(id) => SignOwn::Wallet(id),
            SignPress::Index(by) => SignOwn::Index(by),
            SignPress::Scan => SignOwn::Scan,
            SignPress::Format(f) => SignOwn::Format(f),
            SignPress::Sign => SignOwn::Sign,
            SignPress::Another => SignOwn::Another,
        }
    }
}

/// What a press on Check a signed message's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum CheckPress {
    Scan,
    Another,
    OpenWallet,
}

impl From<CheckPress> for CheckOwn {
    fn from(press: CheckPress) -> CheckOwn {
        match press {
            CheckPress::Scan => CheckOwn::Scan,
            CheckPress::Another => CheckOwn::Another,
            CheckPress::OpenWallet => CheckOwn::OpenWallet,
        }
    }
}

/// What a press on this feature's page sends: the flow shown's.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    Sign(FlowPress<SignStep, SignPress>),
    Check(FlowPress<CheckStep, CheckPress>),
}
