//! The texts a change carries into the session, which `update` does not word (A30).

use faraday_port::Text;

/// What the session shows as the source of a wallet this tool added.
pub(crate) fn wallet_source() -> Text {
    Text::of(faraday_strings::EN.vanity_vanity_search)
}
