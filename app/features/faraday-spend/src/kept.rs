//! The PSBT offered, as a move carries it (05 §7.4, 03 A36): the name of the file or scan it came
//! from, the identity of the stick Import and sign brought it in from, and its bytes, as Spend took
//! them in. A PSBT holds no private key. An entry that does not
//! read whole is none.

use faraday_kernel::{CarryName, CarryValue, Public};
use faraday_port::Text;

/// What a move carries of Spend: put only in the build that answered `Moves`.
pub const PSBT: CarryName = CarryName::new("spend.psbt", false, true);

/// A PSBT offered on another network when the session moved: public values only.
#[derive(Public, CarryValue, PartialEq, Eq)]
#[carry(check = sound)]
pub(crate) struct Offered {
    /// The name of the file or scan it came from.
    pub(crate) name: Text,
    /// The stick Import and sign brought it in from, by its identity.
    pub(crate) stick: Option<Text>,
    /// The PSBT's bytes.
    pub(crate) bytes: Vec<u8>,
}

impl Offered {
    /// An entry with no bytes holds no PSBT.
    fn sound(self) -> Option<Offered> {
        (!self.bytes.is_empty()).then_some(self)
    }
}
