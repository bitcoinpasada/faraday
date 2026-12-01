//! The texts a change carries into the session, which `update` does not word (A30).

use faraday_port::Text;

/// What the session shows as the source of a wallet this tool added.
pub(crate) fn wallet_source() -> Text {
    Text::of(faraday_strings::EN.vanity_vanity_search)
}

/// The label of the key a passphrase find makes: the loaded key's own, then "vanity passphrase".
pub(crate) fn passphrase_key(label: &str) -> Text {
    Text::fill(faraday_strings::EN.vanity_vanity_passphrase, &[label])
}
