//! A seed's files on a stick: what they are called, and its SeedQR as a picture.

use faraday_codec::qr::QrMatrix;
use faraday_crypto::work::Compute;
use faraday_forms::Form;
use faraday_plan::{Medium, What, Writing};
use faraday_port::bytes::Bytes;
use faraday_strings::EN;
use faraday_text::{Text, text};

/// The name seed form `what` of the seed with fingerprint `fp` is written as on a stick:
/// `seed-{fp}.txt`, `seedqr-{fp}.png`, `passphrase-{fp}.txt`, the fingerprint in lower case.
#[must_use]
pub fn seed_stick_name(what: What, fp: &str) -> Option<Text> {
    let fp: Text = fp.chars().flat_map(char::to_lowercase).collect();
    match what {
        What::Written(c) if c.is(Form::Words, Writing::Words, Medium::File) => {
            Some(text!("seed-{}.txt", &*fp))
        }
        What::Written(c) if c.is(Form::Words, Writing::SeedQr, Medium::File) => {
            Some(text!("seedqr-{}.png", &*fp))
        }
        What::PassphraseFile(_) => Some(text!("passphrase-{}.txt", &*fp)),
        _ => None,
    }
}

/// Costs a PNG. The SeedQR `code` of the seed with fingerprint `fp` as a picture, titled with the seed
/// and saying of how many `words` it is and that they are secret.
#[must_use]
pub fn seedqr_png(c: &Compute, code: &QrMatrix, words: usize, fp: &str) -> Bytes {
    let title = Text::fill(EN.secrets_seed, &[fp]);
    let line = Text::fill(EN.secrets_words_secret, &[&Text::num(words as u64)]);
    faraday_organisms::labelled_png(c, code, &title, &[line.as_str()])
}

/// Costs a QR encoding and a PNG. The Codex32QR of `string` as a picture, titled with its share `index`
/// (a bech32 character) and its set, and saying that it is secret; none for a string no Codex32QR is
/// drawn of.
#[must_use]
pub fn codex32qr_png(c: &Compute, string: &str, index: u8) -> Option<Bytes> {
    let code = faraday_codec::qr::codex32qr(c, string)?;
    let share = Text::from_char(char::from(index.to_ascii_uppercase()));
    let set = string.get(4..8).unwrap_or_default();
    let title = Text::fill(EN.c32_picture_title, &[&share, set]);
    let png = faraday_organisms::labelled_png(c, &code, &title, &[EN.c32_picture_line]);
    Some(png)
}
