//! Why a paperkey or a public key was not taken, or a key made was not, as public facts the
//! owner's card words (`docs/GPG-PAPERKEY.md` §4.4). `faraday-pgp`'s and `faraday-keys`' refusals are theirs and are
//! not `Public`, so each is read once into this.

use faraday_kernel::Public;
use faraday_kernel::vaults::PutRefusal;
use faraday_keys::gpg::{CodeRefused, LineError, LineRefused};
use faraday_keys::vault::VaultId;
use faraday_pgp::Refusal;
use faraday_port::Text;

/// What was refused, with what the words name.
#[derive(Public, PartialEq, Eq)]
pub enum Fault {
    /// Not one armoured public key block Faraday takes as public.
    NotPublic,
    /// The public key's file is no longer in Files.
    FileGone,
    /// A key of another algorithm, as `gpg --list-keys` names it.
    Algorithm(Text),
    /// A key of another OpenPGP version.
    Version(u8),
    /// Not an Ed25519 key with one Ed25519 signing subkey.
    Shape,
    /// The certificate has no user ID.
    NoUserId,
    /// A paperkey format other than 0.
    Format(u8),
    /// Line 1 names another key.
    OtherKey([u8; 20]),
    /// The paperkey's subkey is another.
    OtherSubkey([u8; 20]),
    /// More or fewer keys than the certificate.
    Count(usize),
    /// A secret part with a passphrase.
    Protected,
    /// The whole data's CRC does not match.
    CrcAll,
    /// A secret part that does not read.
    Unreadable,
    /// The secret does not make the public key.
    Mismatch,
    /// A signature Faraday does not make the same.
    NotOurs,
    /// A character a line does not take.
    Chars,
    /// The number before the colon is another line's: the line asked for, the line typed.
    Number {
        /// The line that was asked for.
        line: u32,
        /// The line that was typed.
        typed: u32,
    },
    /// A line's CRC does not match.
    Crc(u32),
    /// A code that is neither of paperkey's forms.
    NotPaperkey,
    /// A code that ends before the whole data's CRC.
    CrcMissing,
    /// A code with this line after the CRC of the secret.
    After(u32),
    /// An open vault holds the key already.
    InVault(VaultId),
    /// No vault is open to keep the key in.
    NoVault,
    /// The vault owner did not keep the key in this vault, and why.
    NotKept(PutRefusal, VaultId),
    /// Make a key: the name and the email are both empty (F32: GnuPG refuses an empty user ID).
    NoName,
    /// Make a key: the session gave no randomness for the seeds.
    NoRandomness,
    /// Make a key: a stick came in, or the self-test is not passed, before the seeds came.
    RemoveFirst,
}

impl Fault {
    /// What a refusal of the certificate or of the key says.
    #[must_use]
    pub fn of(r: &Refusal) -> Fault {
        match r {
            Refusal::NotCertificate => Fault::NotPublic,
            Refusal::Algorithm(a) => Fault::Algorithm(a.duplicate()),
            Refusal::Version(v) => Fault::Version(*v),
            Refusal::Shape => Fault::Shape,
            Refusal::NoUserId => Fault::NoUserId,
            Refusal::FormatVersion(v) => Fault::Format(*v),
            Refusal::OtherKey(fp) => Fault::OtherKey(*fp),
            Refusal::OtherSubkey(fp) => Fault::OtherSubkey(*fp),
            Refusal::Count(n) => Fault::Count(*n),
            Refusal::Protected => Fault::Protected,
            Refusal::Crc => Fault::CrcAll,
            Refusal::Unreadable => Fault::Unreadable,
            Refusal::Mismatch => Fault::Mismatch,
            Refusal::NotOurs => Fault::NotOurs,
        }
    }

    /// A line refused; `n` is the line handed in, always the next one.
    pub(crate) fn of_line(n: u32, e: &LineRefused) -> Fault {
        match e {
            LineRefused::Line(LineError::Chars) => Fault::Chars,
            LineRefused::Line(LineError::Number { typed }) => Fault::Number {
                line: n,
                typed: *typed,
            },
            LineRefused::Line(LineError::Crc) => Fault::Crc(n),
            LineRefused::Paperkey(r) => Fault::of(r),
        }
    }

    pub(crate) fn of_code(e: &CodeRefused) -> Fault {
        match e {
            CodeRefused::NotPaperkey => Fault::NotPaperkey,
            CodeRefused::Line(n, e) => Fault::of_line(*n, e),
            CodeRefused::Paperkey(r) => Fault::of(r),
            CodeRefused::Short => Fault::CrcMissing,
            CodeRefused::After(n) => Fault::After(*n),
        }
    }
}
