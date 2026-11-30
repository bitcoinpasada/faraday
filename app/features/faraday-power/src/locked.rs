//! What the lock feature carries across a lock (05 §7.4, "what was locked"): whether the lock was
//! the idle timer's, and how long the device had been idle, so the Locked sheet and the idle
//! power-off count on from there (`main`'s `idle` entry, `memory/mod.rs:394`).

use faraday_kernel::{CarryName, CarryValue, Public};
use faraday_port::bytes::Bytes;

/// "power.locked": not `any_mode`, so a lock that changes the mode starts the next build with
/// the plain asked lock (no idle time counted on).
pub const LOCKED: CarryName = CarryName::new("power.locked", false, false);

/// What was locked.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Locked {
    /// The person asked, or nothing is known (an entry that cannot be read starts as this).
    Asked,
    /// The idle timer, after this many milliseconds without input.
    Idle(u64),
}

impl CarryValue for Locked {
    /// `0`, or `1` and the milliseconds in eight bytes.
    fn encode(&self) -> Bytes {
        Bytes::new(match *self {
            Locked::Asked => vec![0],
            Locked::Idle(ms) => {
                let mut out = vec![1];
                out.extend_from_slice(&ms.to_le_bytes());
                out
            }
        })
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        match bytes {
            [0] => Some(Locked::Asked),
            [1, rest @ ..] => {
                let ms: [u8; 8] = rest.try_into().ok()?;
                Some(Locked::Idle(u64::from_le_bytes(ms)))
            }
            _ => None,
        }
    }
}
