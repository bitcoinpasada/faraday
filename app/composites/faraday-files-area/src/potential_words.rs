//! What the sheet that makes a wallet of a seed or an account key says: the wallet's name, where
//! it came from, and why nothing was made (`main`'s `potential_make` and `xpub_make`).

use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::WalletSource;
use faraday_strings::EN;
use faraday_text::Text;

use crate::potential::Kind;

/// What a single-key kind is called.
pub(crate) fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::NativeSegwit => EN.spend_backup_native_segwit_kind,
        Kind::Taproot => EN.spend_backup_taproot,
        Kind::NestedSegwit => EN.spend_backup_nested_segwit_kind,
        Kind::Legacy => EN.spend_backup_legacy,
    }
}

/// A fingerprint as eight hex digits.
pub(crate) fn fingerprint(fp: Fingerprint) -> Text {
    faraday_keys::fp_text(fp)
}

/// The name of the wallet made of a seed: its key and its kind.
pub(crate) fn wallet_name(fp: Fingerprint, kind: Kind) -> Text {
    Text::formatted(format_args!(
        "{} · {}",
        fingerprint(fp).as_str(),
        kind_name(kind)
    ))
}

/// The name of the watch-only wallet made of an account key.
pub(crate) fn watch_only_name(fp: Fingerprint, kind: Kind) -> Text {
    Text::fill(
        EN.inbox_watch_only,
        &[fingerprint(fp).as_str(), kind_name(kind)],
    )
}

/// Where a wallet made of a seed came from.
pub(crate) fn seed_source() -> WalletSource {
    WalletSource::Named(Text::of(EN.inbox_a_seed_in_files))
}

/// Where a wallet made of an account key came from.
pub(crate) fn account_source() -> WalletSource {
    WalletSource::Named(Text::of(EN.inbox_an_xpub_in_files))
}

/// Why the session did not take the key or the wallet.
pub(crate) fn refused(why: &faraday_keys::Refusal) -> Text {
    faraday_present::refused::refusal_words(&EN, why)
}

/// Why the descriptor makes no wallet.
pub(crate) fn policy(why: &faraday_bip::policy::Error) -> Text {
    faraday_strings::bip::policy_error(why)
}
