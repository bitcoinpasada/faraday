//! The one place the session asks whether a text may be a secret: a wallet's name, the bytes of a
//! file put in the Outbox without the person's hold. `main` ran the text check of
//! `faraday-core`'s `text_check`; its replacement is `faraday-secrets`' text classifier (`faraday-secrets`),
//! which is being built. Until then this fails closed: it says "secret" for more than the
//! classifier will, never for less.

use faraday_bip::bip39::Language;

/// The longest text a field takes, as `main`'s `text_check::MAX_TEXT`: more is "too long".
pub(crate) const FIELD_MAX: usize = 16 * 1024;

/// The words of a seed phrase, 12 at the fewest.
const PHRASE_MIN: usize = 12;

/// The prefixes of an extended private key, as `main`'s one-line reader knew them.
const XPRV_PREFIXES: [&str; 10] = [
    "xprv", "yprv", "zprv", "tprv", "uprv", "vprv", "Yprv", "Zprv", "Uprv", "Vprv",
];

/// Whether `text` holds a run of 12 or more wordlist words, or an extended private key,
/// anywhere in it (`main`'s `Secret` and `Inside`). The replacement is the `faraday-secrets` text classifier.
pub(crate) fn may_hold_secret(text: &str) -> bool {
    holds_xprv(text) || holds_phrase(text)
}

/// Whether a text is too long for the field.
pub(crate) fn too_long(text: &str) -> bool {
    text.len() > FIELD_MAX
}

fn tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
}

fn holds_xprv(text: &str) -> bool {
    tokens(text).any(|t| XPRV_PREFIXES.iter().any(|p| t.starts_with(p)))
}

fn holds_phrase(text: &str) -> bool {
    Language::ALL.iter().any(|lang| {
        let mut run = 0;
        for token in tokens(text) {
            if lang.find_in(&token.to_lowercase()).is_some() {
                run += 1;
                if run >= PHRASE_MIN {
                    return true;
                }
            } else {
                run = 0;
            }
        }
        false
    })
}
