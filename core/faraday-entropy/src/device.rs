//! The device's own generator: the bytes the shell answered the entropy request with.

use crate::{Error, RawEntropy, Strength, Warnings};
use faraday_crypto::{Wipe, Zeroize, sha256};

/// The 32 bytes the shell answered the core's entropy request with
/// (`faraday_shell_api::Command::RequestEntropy`), taken as a key's
/// entropy.
///
/// The entropy is SHA-256 of those bytes, truncated to the strength, so
/// that the key is not the shell's bytes themselves and one definition
/// covers both word counts. This source trusts the device: nobody
/// watching can tell a faulty or a rigged generator from a good one.
#[derive(Wipe)]
pub struct DeviceRandom {
    bytes: [u8; 32],
    have: bool,
}

impl Default for DeviceRandom {
    fn default() -> Self {
        Self::new()
    }
}

impl DeviceRandom {
    /// Nothing answered yet.
    pub fn new() -> Self {
        DeviceRandom {
            bytes: [0u8; 32],
            have: false,
        }
    }

    /// The shell answered.
    pub fn set(&mut self, bytes: &[u8; 32]) {
        self.bytes = *bytes;
        self.have = true;
    }

    /// Whether an answer is in.
    pub fn is_enough(&self, _strength: Strength) -> bool {
        self.have
    }

    /// Forgets the answer.
    pub fn clear(&mut self) {
        self.zeroize();
    }

    /// SHA-256 of the bytes.
    pub fn commitment(&self) -> [u8; 32] {
        sha256(&self.bytes)
    }

    /// The commitment truncated to the strength.
    pub fn entropy(&self, strength: Strength) -> Result<RawEntropy, Error> {
        if !self.have {
            return Err(Error::TooFew { have: 0, need: 1 });
        }
        let mut hash = self.commitment();
        let e = RawEntropy::new(&hash[..strength.bytes()]);
        hash.zeroize();
        Ok(e)
    }

    /// The sanity flags: whether an answer is in, and nothing else. No
    /// test of a generator's output tells anyone whether to trust it.
    pub fn warnings(&self, strength: Strength) -> Warnings {
        Warnings {
            too_few: !self.is_enough(strength),
            ..Warnings::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Error, Strength};

    /// Invariant: No entropy is made from the device before its answer is set, nor after it is cleared.
    /// Regression: The check of an answer is dropped, so a key is made from the hash of 32 zero bytes.
    /// Owner: domain
    #[test]
    fn no_key_is_made_from_the_device_before_its_answer_or_after_clear() {
        let mut a = DeviceRandom::new();
        assert!(a.warnings(Strength::Bits128).too_few);
        assert_eq!(
            a.entropy(Strength::Bits128).err(),
            Some(Error::TooFew { have: 0, need: 1 })
        );
        a.set(&[1u8; 32]);
        assert!(a.entropy(Strength::Bits256).is_ok());
        a.clear();
        assert!(a.entropy(Strength::Bits256).is_err());
    }
}
