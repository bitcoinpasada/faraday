//! A public key as a code (`docs/QR.md` §7.1): what the app's code sheet shows of it.

use faraday_kernel::PublicCode;
use faraday_keys::vault::GpgFacts;
use faraday_pgp::fingerprint_text;
use faraday_port::Text;
use faraday_strings::EN;

/// The armoured public key `text` of the key `facts` names, whose file is `file`, as the code
/// sheet takes it: one code or several in turn, its picture named as the file is, with whose key
/// it is and that it signs nothing (`main`'s `gpg_code`).
pub(crate) fn public_key(facts: &GpgFacts, file: &Text, text: Text) -> PublicCode {
    let stem = file.as_str().trim_end_matches(".asc");
    PublicCode {
        title: Text::of(EN.gpg_gpg_public_key),
        text,
        key: None,
        parts: false,
        whole: false,
        caution: None,
        wallet: None,
        name: Text::formatted(format_args!("{stem}.png")),
        lines: vec![
            facts.user_ids.first().cloned().unwrap_or_default(),
            Text::fill(
                EN.gpg_fingerprint,
                &[&fingerprint_text(&facts.fingerprint)],
            ),
            Text::of(EN.gpg_public_checks_signatures),
        ],
    }
}
