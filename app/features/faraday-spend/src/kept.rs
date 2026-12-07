//! The PSBT offered, as a move carries it (05 §7.4, 03 A36): the name of the file or scan it came
//! from and its bytes, as Spend took them in. A PSBT holds no private key. An entry that does not
//! read whole is none.

use faraday_kernel::{CarryName, CarryValue, Public};
use faraday_port::Text;
use faraday_port::bytes::Bytes;

/// What a move carries of Spend: put only in the build that answered `Moves`.
pub const PSBT: CarryName = CarryName::new("spend.psbt", false, true);

/// The first line of the entry: what it is and its version.
const VERSION: &str = "psbt\t1";

/// A PSBT offered on another network when the session moved: public values only.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct Offered {
    /// The name of the file or scan it came from.
    pub(crate) name: Text,
    /// The PSBT's bytes.
    pub(crate) bytes: Vec<u8>,
}

impl CarryValue for Offered {
    /// The version line, the name on a line of its own (a line break in it is a space), then the
    /// bytes.
    fn encode(&self) -> Bytes {
        let name: String = self
            .name
            .chars()
            .map(|c| if matches!(c, '\n' | '\r') { ' ' } else { c })
            .collect();
        let mut out = Vec::with_capacity(VERSION.len() + name.len() + self.bytes.len() + 2);
        out.extend_from_slice(VERSION.as_bytes());
        out.push(b'\n');
        out.extend_from_slice(name.as_bytes());
        out.push(b'\n');
        out.extend_from_slice(&self.bytes);
        Bytes::new(out)
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let rest = bytes
            .strip_prefix(VERSION.as_bytes())?
            .strip_prefix(b"\n")?;
        let end = rest.iter().position(|b| *b == b'\n')?;
        let name = core::str::from_utf8(&rest[..end]).ok()?;
        let body = &rest[end + 1..];
        (!body.is_empty()).then(|| Offered {
            name: Text::of(name),
            bytes: body.to_vec(),
        })
    }
}
