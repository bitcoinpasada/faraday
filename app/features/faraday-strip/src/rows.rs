//! The Samples sheet's rows as the session stands when it opens (`main`'s `samples_rows`), and
//! how a sample key goes into the session.

use faraday_forms::Form;
use faraday_intake::part_of;
use faraday_kernel::feature::ScanText;
use faraday_kernel::session::KeyInput;
use faraday_kernel::{Ctx, View};
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_samples::SAMPLES;
use faraday_samples::types::{SampleForm, SampleKey};

use crate::state::Row;

/// The most rows a list holds: a row is picked by a number of one byte.
const MOST: usize = 255;

/// The strip's Samples sheet is on: Practice, with the samples the product gave.
pub(crate) fn on(view: &View<'_>) -> bool {
    view.mode.practice && view.mode.samples.is_some()
}

/// Whether the sheet lists the key: one that loads (a cipher seed loads no key) and that the
/// table of samples lists.
pub(crate) fn tickable(k: &SampleKey) -> bool {
    k.listed && k.plain.is_some()
}

/// Whether the session holds the key, with no passphrase or with `faraday`.
pub(crate) fn held(view: &View<'_>, k: &SampleKey) -> bool {
    [k.plain, k.with_passphrase]
        .into_iter()
        .flatten()
        .any(|fp| view.session.keys().position_of(fp).is_some())
}

/// Costs a wallet read for each sample wallet, once a wallet is loaded. The wallets' rows, then
/// the keys': every sample wallet not loaded yet is ticked, the sample keys are not.
pub(crate) fn sheet_rows(cx: &Ctx<'_>) -> (Vec<Row>, Vec<Row>) {
    let view = &cx.view;
    let have: Vec<Text> = view
        .session
        .wallets()
        .iter()
        .map(|w| w.policy.same_text())
        .collect();
    let wallets = SAMPLES
        .wallets
        .iter()
        .enumerate()
        .take(MOST)
        .map(|(sample, w)| {
            let loaded = !have.is_empty()
                && faraday_intake::wallet::read_wallet(cx.compute, w.text)
                    .is_ok_and(|p| have.iter().any(|h| h.as_str() == p.same_text().as_str()));
            Row {
                sample,
                ticked: !loaded,
                loaded,
            }
        })
        .collect();
    let keys = SAMPLES
        .keys
        .iter()
        .enumerate()
        .filter(|(_, k)| tickable(k))
        .take(MOST)
        .map(|(sample, k)| Row {
            sample,
            ticked: false,
            loaded: held(view, k),
        })
        .collect();
    (wallets, keys)
}

/// The key a sample is, as the session takes it from a typed or scanned key of its form. `None`
/// for a form no sample key loads by (a cipher seed, a Krux code, an extended key).
pub(crate) fn key_input(k: &SampleKey) -> Option<KeyInput> {
    let part = |i: usize| k.parts.get(i).copied().unwrap_or_default();
    match k.form {
        SampleForm::Form(Form::Words) => Some(KeyInput::Words(ScanText::of(part(0)))),
        // The key the parts make, which the sample states.
        SampleForm::Form(Form::Xor) => Some(KeyInput::Words(ScanText::of(k.combined))),
        SampleForm::Form(Form::Slip39) => Some(KeyInput::Shares(
            k.parts.iter().map(|p| ScanText::of(p)).collect(),
        )),
        SampleForm::Form(Form::Codex32) => {
            let parts: Vec<_> = k
                .parts
                .iter()
                .filter_map(|p| match part_of(p) {
                    Some(faraday_intake::Part::Codex32(c)) => Some(c),
                    _ => None,
                })
                .collect();
            let seed = faraday_keys::codex32_seed(&parts).ok()?;
            Some(KeyInput::Seed(Bytes::new(seed.to_vec())))
        }
        SampleForm::Seed => Some(KeyInput::Seed(Bytes::new(unhex(part(0))?))),
        SampleForm::Aezeed | SampleForm::Form(Form::Krux | Form::Xprv | Form::HexSeed) => None,
    }
}

/// The bytes of a hex text; `None` for text that is not hex.
fn unhex(s: &str) -> Option<Vec<u8>> {
    let digit = |b: u8| {
        char::from(b)
            .to_digit(16)
            .and_then(|d| u8::try_from(d).ok())
    };
    s.as_bytes()
        .chunks(2)
        .map(|pair| match *pair {
            [hi, lo] => Some(digit(hi)? << 4 | digit(lo)?),
            _ => None,
        })
        .collect()
}
