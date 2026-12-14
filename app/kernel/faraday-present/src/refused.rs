//! The session's own words for a key or wallet it refused (`main`'s `Refusal::text`), every
//! refusal named, for every page that says one: the ones about files are worded by the domain.

use faraday_strings::Strings;
use faraday_text::Text;

/// The session's own words for a wallet it refused (`main`'s `Refusal::text`), every refusal
/// named: the ones about files are worded by the domain.
#[must_use]
pub fn refusal_words(s: &'static Strings, why: &faraday_keys::Refusal) -> Text {
    use faraday_keys::Refusal as R;
    match why {
        R::Words(t) => Text::fill(s.wallet_not_a_valid, &[t]),
        R::Duplicate(fp) => Text::fill(
            s.wallet_is_already_loaded,
            &[&Text::formatted(format_args!("{fp}"))],
        ),
        R::WrongKey { wanted, got } => Text::fill(s.wallet_these_words_give, &[got, wanted]),
        R::NotOfWallet { got, wallet } => Text::fill(s.wallet_these_words, &[got, wallet]),
        R::NotAWallet(e) => Text::fill(s.wallet_not_a_wallet, &[e]),
        R::Network { offered, loaded } => Text::fill(
            s.wallet_is_not_the_network,
            &[
                faraday_strings::network_name(*offered),
                faraday_strings::network_name(*loaded),
            ],
        ),
        R::NotAllowed(t) => Text::fill(s.wallet_is_not_a_key, &[t]),
        R::StickAttached(noun) => Text::fill(s.stick_keys_keys_load, &[*noun]),
        R::SilentDiffers(fp) => Text::fill(s.wallet_silent_differs, &[fp]),
        R::SilentOtherKey { key, record } => Text::fill(s.wallet_silent_other_key, &[key, record]),
        R::NotYourKey(fp) => Text::fill(s.wallet_not_your_key, &[fp]),
        R::NotBackedUp(fp) => Text::fill(s.wallet_not_backed_up, &[fp]),
        R::Unconfirmed => Text::of(s.wallet_confirm_unconfirmed),
        R::AccountUnchosen => Text::of(s.wallet_account_unchosen),
        R::MuSigOneSeed => Text::of(s.wallet_musig_one_seed),
        R::Moving => Text::of(s.wallet_moving),
        R::SelfTest => Text::of(s.vault_load_after_selftest),
        R::NameTaken(_)
        | R::NoSuchFile
        | R::OtherBytes(_)
        | R::SigningUnavailable
        | R::SecretNotHeld
        | R::Unfinished => why
            .file_text()
            .unwrap_or_else(|| Text::of(s.wallet_no_such_file)),
    }
}
