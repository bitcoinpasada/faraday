//! The name a wallet is made with (`main`'s `create_make` and `FromWallet::name_at`).

use faraday_intake::wallet::{WALLET_NAME_MAX, cut_to};
use faraday_strings::EN;
use faraday_text::{Text, text};

use crate::draft::Draft;
use crate::kind::NewKind;

/// The kind's name, as a wallet takes it and its cosigners read it.
pub(crate) fn kind_name(kind: NewKind) -> &'static str {
    match kind {
        NewKind::NativeSegwit => EN.create_single_key_native,
        NewKind::Taproot => EN.create_single_key_taproot,
        NewKind::NestedSegwit => EN.create_single_key_nested,
        NewKind::Legacy => EN.create_single_key_legacy,
        NewKind::Multi => EN.create_multisig_native,
        NewKind::MultiNested => EN.create_multisig_nested,
        NewKind::MultiLegacy => EN.create_multisig_legacy,
        NewKind::TapMulti => EN.create_multisig_taproot,
        NewKind::MuSig => EN.create_all_keys_musig2,
    }
}

impl Draft {
    /// The name the wallet is made with, the session holding `held` wallets: one made from
    /// another is named after it, or after its kind once that was changed, with the account
    /// (`docs/WALLETS.md` §14); any other is "New wallet" and its number.
    pub(crate) fn wallet_name(&self, held: usize) -> Text {
        let Some(from) = self.from.as_ref() else {
            return Text::fill(EN.create_make_new_wallet, &[&text!("{}", held + 1)]);
        };
        let base = if self.kind != from.kind {
            kind_name(self.kind)
        } else if from.name.is_empty() {
            // A wallet with no name of its own is shown by the default one.
            EN.wallet_default_name
        } else {
            from.name.as_str()
        };
        let account = text!("{}", self.account);
        // The account stays whole: the wallet's own part is what is cut.
        let suffix = Text::fill(EN.create_at_account, &["", &account]).len();
        let base = cut_to(base, WALLET_NAME_MAX.saturating_sub(suffix));
        Text::fill(EN.create_at_account, &[base, &account])
    }
}
