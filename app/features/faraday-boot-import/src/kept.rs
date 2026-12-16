//! What the boot import carries across a lock: that the boot stick was looked at (F328 point 6, "A
//! lock": the first look is not repeated), so the stick still in after one lists nothing and the
//! process after it holds nothing (`main`'s kept `stick-settings`, whose absence is its first
//! look).

use faraday_kernel::{CarryName, CarryValue, Public};
use faraday_port::bytes::Bytes;

/// "boot_import.looked": not `any_mode`, as `main` kept nothing at a lock that changes the mode.
pub const LOOKED: CarryName = CarryName::new("boot_import.looked", false, false);

/// The boot stick was looked at. Written only where it was.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Looked;

impl CarryValue for Looked {
    fn encode(&self) -> Bytes {
        Bytes::new(vec![1])
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        (bytes == [1]).then_some(Looked)
    }
}
