use faraday_kernel::{Ending, FlowMsg, Message, ScanFor, WalletId};
use faraday_present::Pressed;

use crate::{CheckOwn, CheckStep, Page, SignOwn, SignStep};

#[derive(Message)]
pub enum Msg {
    Sign(FlowMsg<SignStep, SignOwn>),
    Check(FlowMsg<CheckStep, CheckOwn>),
    Press(Press),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        match press {}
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

/// What a press on this feature's page sends. The screens are not built.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {}
