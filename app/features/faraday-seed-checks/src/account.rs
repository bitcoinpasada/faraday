//! The accounts a wallet app makes from one seed, and the coin type of a network
//! (`main`'s `seed_check::Account`, `coin`).

use faraday_bip::keys::Network;
use faraday_strings::EN;
use faraday_text::Text;

/// The accounts a wallet app makes from one seed, in the order the Account card lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Account {
    /// BIP-84, `m/84h/0h/0h`.
    NativeSegwit,
    /// BIP-86, `m/86h/0h/0h`.
    Taproot,
    /// BIP-49, `m/49h/0h/0h`.
    NestedSegwit,
    /// BIP-44, `m/44h/0h/0h`.
    Legacy,
    /// BIP-48, `m/48h/0h/0h/2h`: a cosigner's key.
    Multisig,
}

/// The rows of the Account card.
pub const ACCOUNTS: [Account; 5] = [
    Account::NativeSegwit,
    Account::Taproot,
    Account::NestedSegwit,
    Account::Legacy,
    Account::Multisig,
];

impl Account {
    /// The account's path below `m/`, at account 0 and coin type `coin` (0 on mainnet, 1 on the
    /// test networks).
    #[must_use]
    pub fn path(self, coin: u32) -> Text {
        let (purpose, tail) = match self {
            Account::NativeSegwit => (84, ""),
            Account::Taproot => (86, ""),
            Account::NestedSegwit => (49, ""),
            Account::Legacy => (44, ""),
            Account::Multisig => (48, "/2h"),
        };
        Text::formatted(format_args!("{purpose}h/{coin}h/0h{tail}"))
    }

    /// The row's name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Account::NativeSegwit => EN.explore_native_segwit,
            Account::Taproot => EN.explore_taproot,
            Account::NestedSegwit => EN.explore_nested_segwit,
            Account::Legacy => EN.explore_legacy,
            Account::Multisig => EN.catalog_multisig,
        }
    }

    /// The standard the account is from.
    #[must_use]
    pub fn bip(self) -> &'static str {
        match self {
            Account::NativeSegwit => "BIP-84",
            Account::Taproot => "BIP-86",
            Account::NestedSegwit => "BIP-49",
            Account::Legacy => "BIP-44",
            Account::Multisig => "BIP-48",
        }
    }

    /// How the addresses of the account start on `network`.
    #[must_use]
    pub fn starts(self, network: Network) -> Text {
        let main = network == Network::Mainnet;
        let start = match (self, main) {
            (Account::NativeSegwit, true) => "bc1q",
            (Account::NativeSegwit, false) => "tb1q",
            (Account::Taproot, true) => "bc1p",
            (Account::Taproot, false) => "tb1p",
            (Account::NestedSegwit, true) => "3",
            (Account::NestedSegwit, false) => "2",
            (Account::Legacy, true) => "1",
            (Account::Legacy, false) => EN.seed_check_legacy_test_start,
            (Account::Multisig, _) => return Text::of(EN.seed_check_cosigner),
        };
        Text::fill(EN.seed_check_starts, &[&Text::of(start)])
    }
}

/// The coin type of `network`: 0 on mainnet, 1 on the test networks (a network that is not
/// Mainnet is a test one).
#[must_use]
pub fn coin(network: Network) -> u32 {
    u32::from(network != Network::Mainnet)
}

/// The medium's noun in the stick refusal's line: "stick", or "card or stick" with an SD card.
pub(crate) fn stick_noun(card: bool) -> &'static str {
    let s = &faraday_strings::EN;
    if card {
        s.medium_card_or_stick_inline
    } else {
        s.medium_stick_inline
    }
}
