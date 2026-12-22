//! The PSBT offered, as a move carries it (05 §7.4, 03 A36): the name of the file or scan it came
//! from, the identity of the stick Import and sign brought it in from, and its bytes, as Spend took
//! them in. A PSBT holds no private key. An entry that does not
//! read whole is none.

use faraday_kernel::{CarryName, CarryValue, Public};
use faraday_port::Text;
use faraday_port::bytes::Bytes;

/// What a move carries of Spend: put only in the build that answered `Moves`.
pub const PSBT: CarryName = CarryName::new("spend.psbt", false, true);

/// The first line of the entry: what it is and its version.
const VERSION: &str = "psbt\t2";

/// A PSBT offered on another network when the session moved: public values only.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct Offered {
    /// The name of the file or scan it came from.
    pub(crate) name: Text,
    /// The stick Import and sign brought it in from, by its identity.
    pub(crate) stick: Option<Text>,
    /// The PSBT's bytes.
    pub(crate) bytes: Vec<u8>,
}

impl CarryValue for Offered {
    /// The version line, the name on a line of its own (a line break in it is a space), the
    /// stick's identity on the next (empty for none, and for one that holds a control character,
    /// which could make a line of its own), then the bytes.
    fn encode(&self) -> Bytes {
        let name: String = self
            .name
            .chars()
            .map(|c| if matches!(c, '\n' | '\r') { ' ' } else { c })
            .collect();
        let stick = self
            .stick
            .as_deref()
            .filter(|s| !s.chars().any(char::is_control))
            .unwrap_or("");
        let mut out =
            Vec::with_capacity(VERSION.len() + name.len() + stick.len() + self.bytes.len() + 3);
        out.extend_from_slice(VERSION.as_bytes());
        out.push(b'\n');
        out.extend_from_slice(name.as_bytes());
        out.push(b'\n');
        out.extend_from_slice(stick.as_bytes());
        out.push(b'\n');
        out.extend_from_slice(&self.bytes);
        Bytes::new(out)
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let rest = bytes
            .strip_prefix(VERSION.as_bytes())?
            .strip_prefix(b"\n")?;
        let mut parts = rest.splitn(3, |b| *b == b'\n');
        let name = core::str::from_utf8(parts.next()?).ok()?;
        let stick = core::str::from_utf8(parts.next()?).ok()?;
        let body = parts.next()?;
        (!body.is_empty()).then(|| Offered {
            name: Text::of(name),
            stick: (!stick.is_empty()).then(|| Text::of(stick)),
            bytes: body.to_vec(),
        })
    }
}
