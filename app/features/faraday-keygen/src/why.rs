//! Why the session refused the key added, kept as plain facts (`main`'s `Refusal::text`).

use faraday_bip::keys::{Fingerprint, Network};
use faraday_kernel::Public;
use faraday_strings::EN;
use faraday_text::Text;

/// Why the session refused the key added: the facts `main` worded, kept public.
#[derive(Public)]
pub enum Why {
    /// A stick is in the way.
    Stick,
    Duplicate(Fingerprint),
    Words(Text),
    NotAllowed(Text),
    Network(Network, Network),
    /// The session is moving to another network and takes no key until it has (03 §7.4).
    Moving,
    /// A refusal that is about a wallet or a file and not about the key: worded already.
    Wallet(Text),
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
            R::WrongKey { wanted, got } => {
                Why::Wallet(Text::fill(EN.wallet_these_words_give, &[got, wanted]))
            }
            R::NotOfWallet { got, wallet } => {
                Why::Wallet(Text::fill(EN.wallet_these_words, &[got, wallet]))
            }
            R::NotAWallet(e) => Why::Wallet(Text::fill(EN.wallet_not_a_wallet, &[e])),
            R::SilentDiffers(fp) => Why::Wallet(Text::fill(EN.wallet_silent_differs, &[fp])),
            R::SilentOtherKey { key, record } => {
                Why::Wallet(Text::fill(EN.wallet_silent_other_key, &[key, record]))
            }
            R::NotYourKey(fp) => Why::Wallet(Text::fill(EN.wallet_not_your_key, &[fp])),
            R::NotBackedUp(fp) => Why::Wallet(Text::fill(EN.wallet_not_backed_up, &[fp])),
            R::Unconfirmed => Why::Wallet(Text::of(EN.wallet_confirm_unconfirmed)),
            R::AccountUnchosen => Why::Wallet(Text::of(EN.wallet_account_unchosen)),
            R::MuSigOneSeed => Why::Wallet(Text::of(EN.wallet_musig_one_seed)),
            R::NameTaken(_)
            | R::NoSuchFile
            | R::OtherBytes(_)
            | R::SigningUnavailable
            | R::SecretNotHeld => Why::Wallet(
                refusal
                    .file_text()
                    .unwrap_or_else(|| Text::of(EN.wallet_no_such_file)),
            ),
        }
    }
}
