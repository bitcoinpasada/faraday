//! What a Secure Boot record shows, a file's name and the words for what the keys' crate says:
//! `main`'s `secure_boot::{guid_text, shown, is_image, error_text, refusal_text}`.

use faraday_kernel::Public;
use faraday_keys::vault::{RecordView, sb_field as f};
use faraday_port::Text;

/// What the keys' crate refuses (`faraday_sb::Error`), as a value the feature may keep and send:
/// `main`'s `error_text` worded each.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Failure {
    /// A key could not be made, read or used.
    Key,
    /// Not an EFI image this build reads.
    Image,
    /// Not the boot program a release's signed sums list.
    NotRelease,
}

impl From<faraday_sb::Error> for Failure {
    fn from(e: faraday_sb::Error) -> Failure {
        match e {
            faraday_sb::Error::Key => Failure::Key,
            faraday_sb::Error::Image => Failure::Image,
            faraday_sb::Error::NotRelease => Failure::NotRelease,
        }
    }
}

/// A GUID as text (`main`'s `guid_text`): nothing for what is not 16 bytes.
pub fn guid_text(g: &[u8]) -> Text {
    if g.len() != 16 {
        return Text::of("");
    }
    Text::of(&format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{}",
        u32::from_le_bytes([g[0], g[1], g[2], g[3]]),
        u16::from_le_bytes([g[4], g[5]]),
        u16::from_le_bytes([g[6], g[7]]),
        g[8],
        g[9],
        &*faraday_crypto::hex::encode_string(&g[10..])
    ))
}

/// What a Secure Boot record shows of the owner's keys: the owner GUID and the common names of
/// the PK, KEK and db certificates (`main`'s `Shown`).
#[derive(Public, PartialEq, Eq)]
pub struct Shown {
    /// The owner GUID, as text.
    pub owner: Text,
    /// The common names of the PK, KEK and db certificates.
    pub names: [Text; 3],
}

/// What a type-8 record shows, read once when the sheet opens or the vault changes.
pub(crate) fn shown(r: RecordView<'_>) -> Option<Shown> {
    let name = |n: u8| {
        r.public(n)
            .and_then(faraday_sb::common_name)
            .unwrap_or_else(|| Text::of(""))
    };
    Some(Shown {
        owner: guid_text(r.public(f::OWNER)?),
        names: [name(f::PK_CERT), name(f::KEK_CERT), name(f::DB_CERT)],
    })
}

/// Whether an Inbox file is an EFI image, by its name (`main`'s `is_image`).
pub(crate) fn is_image(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".efi")
}
