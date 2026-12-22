//! Every word Faraday shows, in one file (`docs/DECISIONS.md` F68).
//!
//! [`Strings`] holds them, one static per language ([`EN`]), so that a
//! second language is one more static and a change of wording is a change
//! to one file. Templates carry `{}` placeholders and are filled by
//! [`fill`], in order. The guide's pages and the self-test's check names are
//! the two exceptions (CLAUDE.md).

pub mod bip;
mod en;

pub use en::{EN, Strings, zones};

use faraday_bip::keys::Network;

/// What a network is called on screen.
pub fn network_name(n: Network) -> &'static str {
    match n {
        Network::Mainnet => EN.wallet_mainnet,
        Network::Testnet => EN.wallet_testnet,
        Network::Signet => EN.wallet_signet,
        Network::Regtest => EN.wallet_regtest,
    }
}

/// Fills a template's `{}` placeholders from `args`, in order. A
/// placeholder with no argument is dropped; a spare argument is ignored.
pub fn fill(template: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    let mut next = args.iter();
    while let Some(i) = rest.find("{}") {
        out.push_str(&rest[..i]);
        if let Some(a) = next.next() {
            out.push_str(a);
        }
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: A template's placeholders take the arguments in order; one with no argument is dropped, and an argument with no placeholder is left out.
    /// Regression: The fill loop repeats the first argument, keeps an unfilled `{}` or loses the text after the last placeholder.
    /// Owner: domain
    #[test]
    fn fill_substitutes_in_order() {
        assert_eq!(fill("Word {} of {}", &["7", "12"]), "Word 7 of 12");
        assert_eq!(fill("no placeholder", &["x"]), "no placeholder");
        assert_eq!(fill("{} and {}", &["a"]), "a and ");
    }
}
