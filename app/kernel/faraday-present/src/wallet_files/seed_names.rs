//! What a seed's files are called on a stick.

use faraday_forms::Form;
use faraday_plan::{Medium, What, Writing};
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
