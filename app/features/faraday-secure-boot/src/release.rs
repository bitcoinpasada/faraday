//! A boot program taken as a Faraday release's own (F134): `main`'s `sb_release_now`,
//! `release_keys`, `refusal_text`. The check reads bytes the caller took from the Inbox; it
//! never reads a file itself.

use faraday_kernel::Public;
use faraday_port::Text;
use faraday_sb::release::{self, Refusal, Release, ReleaseKey};

/// The Faraday that is checking: a release must be at least as new. The product's own version
/// is not yet a fact of the view, so this is the crate's (the workspace gives each crate the
/// same until a release sets them).
pub(crate) const RUNNING: &str = env!("CARGO_PKG_VERSION");

/// The test release key (`tools/vectors/release-sums`), in this crate's own tests alone.
#[cfg(test)]
pub(crate) const TEST_CERTIFICATE: &[u8] =
    include_bytes!("../../../../tools/vectors/release-sums/release-key.asc");

/// The release keys a boot program's sums are checked with: those built into Faraday, and in
/// this crate's tests the test release key as well. Never in a shipped build.
fn keys() -> Vec<ReleaseKey<'static>> {
    let built = release::KEYS.iter().copied();
    #[cfg(test)]
    let built = built.chain([ReleaseKey {
        certificate: TEST_CERTIFICATE,
        fingerprint: [
            0xBA, 0xFE, 0x0C, 0xDD, 0x02, 0x1B, 0x72, 0xA8, 0x43, 0x66, 0x81, 0x83, 0x66, 0x28,
            0x46, 0xB9, 0x76, 0x71, 0x65, 0x84,
        ],
    }]);
    built.collect()
}

/// What the check found of an Inbox image, as a value the page keeps and words.
#[derive(Public, PartialEq, Eq)]
pub enum Judged {
    /// The image is the boot program of this release, checked against its signed sums.
    Release(Text),
    /// The file does not read as an EFI image (`main`'s `NotImage`).
    NotImage,
    /// `SHA256SUMS` or `SHA256SUMS.asc` is not in the Inbox.
    NoSums,
    /// The sums' signature does not verify with a release key.
    NotSigned,
    /// A genuine release older than the Faraday running: its version, then this one's.
    Older(Text, Text),
    /// The sums do not list this file.
    NotListed(Text),
}

impl Judged {
    /// Whether the image may be signed.
    pub fn passed(&self) -> bool {
        matches!(self, Judged::Release(_))
    }
}

impl From<&Refusal> for Judged {
    fn from(r: &Refusal) -> Judged {
        match r {
            Refusal::NotImage => Judged::NotImage,
            Refusal::NoSums => Judged::NoSums,
            Refusal::NotSigned => Judged::NotSigned,
            Refusal::Older { version, running } => {
                Judged::Older(Text::of(version), Text::of(running))
            }
            Refusal::NotListed { version } => Judged::NotListed(Text::of(version)),
        }
    }
}

/// Costs a hash of the sums and three Ed25519 verifications for each release key, and a
/// SHA-256 of `image`. The image as a release's boot program, at least as new as this Faraday,
/// against the sums and signature taken beside it. `is_efi` is whether the Inbox classified
/// the file as an EFI image: `main` took a SHA-256 for such a file alone, and the rest was
/// `NotImage`.
pub(crate) fn check(
    is_efi: bool,
    image: &[u8],
    sums: Option<&[u8]>,
    signature: Option<&[u8]>,
) -> Result<Release, Refusal> {
    if !is_efi {
        return Err(Refusal::NotImage);
    }
    release::check(
        &faraday_crypto::sha256(image),
        sums,
        signature,
        &keys(),
        RUNNING,
    )
}

/// The check, as what the page keeps.
pub(crate) fn judge(
    is_efi: bool,
    image: &[u8],
    sums: Option<&[u8]>,
    signature: Option<&[u8]>,
) -> Judged {
    match check(is_efi, image, sums, signature) {
        Ok(r) => Judged::Release(Text::of(r.version())),
        Err(r) => Judged::from(&r),
    }
}
