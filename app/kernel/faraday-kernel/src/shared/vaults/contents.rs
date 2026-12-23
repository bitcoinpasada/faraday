//! What a vault holds, as the vault owner read it while the vault was open: the wallets by name,
//! shape and id, the plans and the seeds, for a page that lists what a vault keeps while it is
//! locked (`main`'s `VaultSummary`). Public facts only, never a record.

use faraday_text::Text;

use crate::lock::CarryValue;
use crate::message::Public;

/// A wallet a vault holds.
#[derive(Public, CarryValue, PartialEq, Eq)]
pub struct KnownWallet {
    /// Which wallet it is: its policy's id in hex.
    pub id: Text,
    /// The name its record gives it.
    pub name: Text,
    /// Its shape: "2 of 3 · native SegWit multisig".
    pub shape: Text,
    /// Its descriptor checksum.
    pub sum: Text,
}

/// A seed a vault holds.
#[derive(Public, CarryValue, PartialEq, Eq)]
pub struct KnownKey {
    /// The fingerprint its record loads as.
    pub fingerprint: [u8; 4],
    /// All 32 bytes of what tells it from another. `None` where the vault's own record does not
    /// make that key by itself (its passphrase is kept in another vault): it cannot be told.
    pub id: Option<[u8; 32]>,
}

/// What a vault holds.
#[derive(Public, CarryValue, Default, PartialEq, Eq)]
pub struct VaultHolds {
    /// Its wallets whose records read.
    pub wallets: Vec<KnownWallet>,
    /// The ids, in hex, of the wallets it keeps a plan of.
    pub plans: Vec<Text>,
    /// Its seeds; `None` while they are not worked out: what it holds of them is not known.
    pub keys: Option<Vec<KnownKey>>,
}

/// A vault the app remembers and that is not open now (`Read::remembered`).
#[derive(Clone, Copy, Debug)]
pub struct Remembered<'a> {
    /// The name it is shown by.
    pub name: &'a Text,
    /// The SHA-256 of each file seen to be a copy of it.
    pub copies: &'a [[u8; 32]],
    /// What its file held when it was last read or sealed. A change let go with the vault is not
    /// in it.
    pub contents: &'a VaultHolds,
    /// The SHA-256 of the one file `contents` was read of or sealed into: another copy of the
    /// vault may hold other things. `None` where it is not known.
    pub contents_file: Option<[u8; 32]>,
}
