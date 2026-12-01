use faraday_kernel::{Ending, FlowMsg, Gate, Message, ScanFor, WalletId};
use faraday_present::Pressed;

use crate::{Page, Step};

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    /// Begin Back up of a wallet (03 §6.1).
    Begin { wallet: WalletId, from: From },
    /// The plan is made into the checklist.
    Checklist,
    /// Open the checklist's row `n`.
    Open(usize),
    /// Row `n` is done: on to the next.
    Next(usize),
    /// The descriptor was shown to the watch-only software.
    Shown,
    /// Seed `seed`'s copy by hand matched.
    Copied { seed: usize },
    /// Seed `seed`'s passphrase on paper matched.
    Phrased { seed: usize },
    /// Seed XOR part `part` of seed `seed` was typed back right.
    PartChecked { seed: usize, part: usize },
    /// Seed `seed` was split again into Seed XOR parts with these master fingerprints, in the
    /// order of the parts: they are the seed's set now, and its old set is kept where the plan
    /// can keep it.
    PartsMade { seed: usize, parts: Vec<[u8; 4]> },
}

/// Where a backup was begun from (03 §6.1).
#[derive(Message)]
pub enum From {
    /// The wallet done card of Make a new wallet.
    Create,
    /// A wallet's page or the Backups list: Back goes to the wallet.
    Wallet,
    /// A vault's contents: Back goes to the vault.
    Vault,
}

/// What the flow tells its parent.
#[derive(Message)]
pub enum Out {
    /// Show one of its pages (06 §4.3).
    Open(Page),
    /// The flow ended.
    Leave(Ending),
    /// Ask for a scan.
    Scan(ScanFor),
    /// A press that would show a secret.
    Reveal(Gate),
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the flow's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Make the checklist.
    Checklist,
    /// Open the checklist's row `n`.
    Open(usize),
    /// Row `n` is done: on to the next.
    Next(usize),
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::Checklist => Own::Checklist,
            Press::Open(n) => Own::Open(n),
            Press::Next(n) => Own::Next(n),
        }
    }
}
