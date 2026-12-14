//! What a seed's files are called on a stick.

use faraday_forms::Form;
use faraday_plan::{Medium, What, Writing};
use faraday_text::{Text, text};

/// The name seed form `what` of the seed with fingerprint `fp` is written as on a stick:
/// `seed-{fp}.txt`, `seedqr-{fp}.png`, `passphrase-{fp}.txt`, the fingerprint in lower case.
pub(crate) fn seed_stick_name(what: What, fp: &str) -> Option<Text> {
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

/// Whether `name` is a file on a stick of one of the seeds `fps`, in any form
/// ([`seed_stick_name`]).
pub(crate) fn seed_stick_file_of(fps: &[impl AsRef<str>], name: &str) -> bool {
    fps.iter().any(|fp| {
        let fp = fp.as_ref();
        [
            What::seed_file(0),
            What::seed_qr_file(0),
            What::PassphraseFile(0),
        ]
        .into_iter()
        .any(|w| seed_stick_name(w, fp).is_some_and(|n| faraday_fat::same_name(&n, name)))
    })
}
