//! A key's details' **Scan my copy** (`main`'s `key_copy_scan` and `copy_scanned`): the SeedQR the
//! camera read is compared word by word with the key's words, by the one comparison Back up's
//! copy item answers by, and what it found is told as a line; nothing is loaded or kept.

use faraday_copy_check::Scanned;
use faraday_kernel::{Ctx, Effects, Public};

use crate::{Msg, Out};

/// What a scanned copy found, told over the page the details stand on.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Told {
    /// Every word is the key's.
    Matches,
    /// The first word that differs, counting from one.
    WordDiffers(usize),
    /// The copy is another seed's.
    AnotherSeed,
    /// The code is no SeedQR.
    NotSeedQr,
}

/// Costs a parse of the key's words. The code the camera read for key `fp`'s copy, told. A key
/// that is no longer here has nothing to compare with.
pub(crate) fn scanned(fp: [u8; 4], code: &[u8], cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(place) = cx
        .view
        .session
        .keys()
        .position(faraday_bip::keys::Fingerprint(fp))
    else {
        return Effects::none();
    };
    let told = match faraday_copy_check::scanned(code, place, cx) {
        Scanned::Matches => Told::Matches,
        Scanned::WrongWord(k) => Told::WordDiffers(k),
        Scanned::AnotherSeed => Told::AnotherSeed,
        Scanned::NotSeedQr => Told::NotSeedQr,
    };
    Effects::none().note(told)
}
