//! What a sample is called on the Samples sheet: the string of the name its data carries, and the
//! line saying what it is (`main`'s `samples::label` and the two `kind_label`s).

use faraday_forms::Form;
use faraday_port::Text;
use faraday_samples::types::{
    SampleForm, SampleKey, SampleKind, SampleScript, SampleSize, SampleWallet,
};
use faraday_strings::Strings;

/// What a sample is called, from the name its data carries: the string of that name in
/// `faraday-strings`. `None` for a name that is no string there. The repeated-word samples take
/// their word and its count.
pub(crate) fn label(s: &Strings, name: &str, word: &str, count: u8) -> Option<Text> {
    let plain = |t: &str| Some(Text::of(t));
    match name {
        "sample_words" => Some(Text::fill(
            s.sample_words,
            &[word, &Text::num(u64::from(count))],
        )),
        "sample_guide" => plain(s.sample_guide),
        "sample_abandon" => plain(s.sample_abandon),
        "sample_japanese" => plain(s.sample_japanese),
        "sample_slip39_one" => plain(s.sample_slip39_one),
        "sample_slip39_two_of_three" => plain(s.sample_slip39_two_of_three),
        "sample_slip39_groups" => plain(s.sample_slip39_groups),
        "sample_codex32_secret" => plain(s.sample_codex32_secret),
        "sample_codex32_shares" => plain(s.sample_codex32_shares),
        "sample_xor" => plain(s.sample_xor),
        "sample_aezeed" => plain(s.sample_aezeed),
        "sample_savings" => plain(s.sample_savings),
        "sample_spending" => plain(s.sample_spending),
        "sample_taproot" => plain(s.sample_taproot),
        "sample_nested" => plain(s.sample_nested),
        "sample_legacy" => plain(s.sample_legacy),
        "sample_nested_multisig" => plain(s.sample_nested_multisig),
        "sample_legacy_multisig" => plain(s.sample_legacy_multisig),
        "sample_taproot_multisig" => plain(s.sample_taproot_multisig),
        "sample_inheritance" => plain(s.sample_inheritance),
        "sample_tree" => plain(s.sample_tree),
        "sample_musig" => plain(s.sample_musig),
        "sample_three_of_five" => plain(s.sample_three_of_five),
        _ => None,
    }
}

/// What a key is called.
pub(crate) fn key_name(s: &Strings, k: &SampleKey) -> Text {
    label(s, k.name, k.word, k.count).unwrap_or_default()
}

/// What a key is: its form and its size, "BIP-39 · 24 words".
pub(crate) fn key_kind(s: &Strings, k: &SampleKey) -> Text {
    let form = match k.form {
        SampleForm::Form(f) => match f {
            Form::Words => s.sample_form_bip39,
            Form::Slip39 => s.sample_form_slip39,
            Form::Codex32 => s.sample_form_codex32,
            Form::Xor => s.sample_form_xor,
            // A master seed is the hex seed form, by the form's own name; no sample is a Krux
            // code or an xprv.
            Form::Krux | Form::Xprv | Form::HexSeed | Form::Electrum => f.name(),
        },
        SampleForm::Aezeed => s.sample_form_aezeed,
    };
    let n = |n: u8| Text::num(u64::from(n));
    let size = match k.size {
        SampleSize::Words(c) => Text::fill(s.sample_size_words, &[&n(c)]),
        SampleSize::JapaneseWords(c) => Text::fill(s.sample_size_words_japanese, &[&n(c)]),
        SampleSize::Shares(1) => Text::of(s.sample_size_share),
        SampleSize::Shares(c) => Text::fill(s.sample_size_shares, &[&n(c)]),
        SampleSize::Threshold { need, total } => {
            Text::fill(s.sample_size_threshold, &[&n(need), &n(total)])
        }
        SampleSize::GroupShares(c) => Text::fill(s.sample_size_groups, &[&n(c)]),
        SampleSize::Secret => Text::of(s.sample_size_secret),
        SampleSize::Parts(c) => Text::fill(s.sample_size_parts, &[&n(c)]),
        SampleSize::Bytes(c) => Text::fill(s.sample_size_bytes, &[&n(c)]),
    };
    Text::fill(s.sample_type, &[form, &size])
}

/// What a wallet is called.
pub(crate) fn wallet_name(s: &Strings, w: &SampleWallet) -> Text {
    label(s, w.name, "", 0).unwrap_or_default()
}

/// What a wallet is, apart from its name: its kind and its script.
pub(crate) fn wallet_kind(s: &Strings, w: &SampleWallet) -> Text {
    let n = |n: u8| Text::num(u64::from(n));
    let kind = match w.kind {
        SampleKind::Single => Text::of(s.sample_kind_single),
        SampleKind::Multisig { need, total } => {
            Text::fill(s.sample_kind_multisig, &[&n(need), &n(total)])
        }
        SampleKind::MuSig(keys) => Text::fill(s.sample_kind_musig, &[&n(keys)]),
        SampleKind::Timelock => Text::of(s.sample_kind_timelock),
    };
    let script = match w.script {
        SampleScript::Legacy => s.wallet_legacy,
        SampleScript::NestedSegwit => s.wallet_nested_segwit,
        SampleScript::NativeSegwit => s.wallet_native_segwit,
        SampleScript::Taproot => s.wallet_taproot,
        SampleScript::TaprootTree => s.sample_script_tree,
    };
    Text::fill(s.sample_type, &[&kind, script])
}
