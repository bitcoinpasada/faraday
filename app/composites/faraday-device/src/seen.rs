//! The sticks the person has visited, as a lock carries them: the stick that is still in after a
//! lock is the one seen before it, so the Files badge's dot does not stand for it again
//! (`docs/DESIGN.md` §4.8: the dot stands while a stick "has not been visited since it arrived",
//! and a lock does not make it arrive again).

use faraday_kernel::{CarryName, CarryValue, Public};
use faraday_port::bytes::Bytes;
use faraday_port::storage::StickId;
use faraday_text::Text;

/// The sticks visited, kept across a lock (any mode).
pub const SEEN: CarryName = CarryName::new("device.sticks-seen", false, true);

/// The most sticks carried: a file that lists more is read to this many.
const MOST: usize = 64;

/// The sticks visited as the carried bytes hold them: one id to a line.
#[derive(Public, PartialEq, Eq)]
pub struct Seen(Vec<StickId>);

impl Seen {
    /// The sticks to carry.
    pub fn of(ids: &[StickId]) -> Seen {
        Seen(
            ids.iter()
                .filter(|id| !id.0.contains('\n'))
                .take(MOST)
                .cloned()
                .collect(),
        )
    }

    /// The sticks as they were carried.
    pub fn ids(self) -> Vec<StickId> {
        self.0
    }
}

impl CarryValue for Seen {
    fn encode(&self) -> Bytes {
        let lines: Vec<&str> = self.0.iter().map(|id| id.0.as_str()).collect();
        Bytes::new(lines.join("\n").into_bytes())
    }

    /// A line that is not text, or one past the limit, is dropped: a stick not carried only
    /// shows its dot once more.
    fn decode(bytes: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(bytes).ok()?;
        Some(Seen(
            text.lines()
                .filter(|l| !l.is_empty())
                .take(MOST)
                .map(|l| StickId(Text::of(l)))
                .collect(),
        ))
    }
}
