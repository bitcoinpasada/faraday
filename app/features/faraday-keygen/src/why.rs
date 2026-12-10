//! Why the session refused the key added, kept as plain facts (`main`'s `Refusal::text`).

use faraday_bip::keys::{Fingerprint, Network};
use faraday_kernel::Public;
use faraday_text::Text;

/// Why the session refused the key added: the facts `main` worded, kept public.
#[derive(Public)]
pub enum Why {
    /// A stick is in the way.
    Stick,
    /// The key is already held: its fingerprint.
    Duplicate(Fingerprint),
    /// The words are not a valid key: why.
    Words(Text),
    /// The key is not one this wallet takes: why.
    NotAllowed(Text),
    /// The key is of another network than the wallet's: the key's and the wallet's.
    Network(Network, Network),
    /// The session is moving to another network and takes no key until it has (03 §7.4).
    Moving,
    /// The self-test has not passed: no key is taken before it has.
    SelfTest,
    /// The words give another key than the one asked for.
    WrongKey {
        /// The fingerprint asked for.
        wanted: Text,
        /// The fingerprint the words give.
        got: Text,
    },
    /// The words are of no key of the wallet.
    NotOfWallet {
        /// The fingerprint the words give.
        got: Text,
        /// The wallet's name.
        wallet: Text,
    },
    /// The words do not name a wallet: why.
    NotAWallet(Text),
    /// The key differs from the silent record's: its fingerprint.
    SilentDiffers(Text),
    /// The key is not the one the silent record names.
    SilentOtherKey {
        /// The key's fingerprint.
        key: Text,
        /// The record's fingerprint.
        record: Text,
    },
    /// The key is not one of the person's: its fingerprint.
    NotYourKey(Text),
    /// The key has not been backed up: its fingerprint.
    NotBackedUp(Text),
    /// The confirmation was not made.
    Unconfirmed,
    /// No account was chosen.
    AccountUnchosen,
    /// A MuSig wallet takes one seed.
    MuSigOneSeed,
    /// A refusal about a file, which the domain words itself (03 §10), or none.
    File(Option<Text>),
}

impl Why {
    pub(crate) fn of(refusal: &faraday_keys::Refusal) -> Why {
        use faraday_keys::Refusal as R;
        match refusal {
            R::StickAttached(_) => Why::Stick,
            R::Duplicate(fp) => Why::Duplicate(*fp),
            R::Words(t) => Why::Words(t.clone()),
            R::NotAllowed(t) => Why::NotAllowed(t.clone()),
            R::Network { offered, loaded } => Why::Network(*offered, *loaded),
            R::Moving => Why::Moving,
            R::SelfTest => Why::SelfTest,
            R::WrongKey { wanted, got } => Why::WrongKey {
                wanted: wanted.clone(),
                got: got.clone(),
            },
            R::NotOfWallet { got, wallet } => Why::NotOfWallet {
                got: got.clone(),
                wallet: wallet.clone(),
            },
            R::NotAWallet(e) => Why::NotAWallet(e.clone()),
            R::SilentDiffers(fp) => Why::SilentDiffers(fp.clone()),
            R::SilentOtherKey { key, record } => Why::SilentOtherKey {
                key: key.clone(),
                record: record.clone(),
            },
            R::NotYourKey(fp) => Why::NotYourKey(fp.clone()),
            R::NotBackedUp(fp) => Why::NotBackedUp(fp.clone()),
            R::Unconfirmed => Why::Unconfirmed,
            R::AccountUnchosen => Why::AccountUnchosen,
            R::MuSigOneSeed => Why::MuSigOneSeed,
            R::NameTaken(_)
            | R::NoSuchFile
            | R::OtherBytes(_)
            | R::SigningUnavailable
            | R::SecretNotHeld
            | R::Unfinished => Why::File(refusal.file_text()),
        }
    }
}
