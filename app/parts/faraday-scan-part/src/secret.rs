//! The secret a code is (`main`'s `scan_read::secret_kind`, `secret_text_kind` and
//! `message_secret_kind`): a seed in any of its forms, a share of one, words of a BIP-39 list
//! that are no seed, a private key, a paperkey, a TOTP setup code or vault entries.

use faraday_bip::bip39::Language;
use faraday_crypto::Zeroize;
use faraday_crypto::work::Compute;
use faraday_port::Text;

use crate::Kind;

/// Costs a mnemonic's checksum, a codex32 and a SLIP-39 parse, a WIF's checksum and a CRC-24
/// over a paperkey's lines. The secret kind one code read is, if it is one.
pub fn secret_kind(c: &Compute, bytes: &[u8]) -> Option<Kind> {
    if faraday_keys::gpg::is_paperkey(bytes) {
        return Some(Kind::Paperkey);
    }
    // A CompactSeedQR is 16 or 32 bytes of entropy that no text kind took.
    if faraday_codec::classify::is_compact_seedqr(bytes) {
        return Some(Kind::CompactSeedQr);
    }
    let text = Text::of(Text::from_utf8_lossy(bytes).trim());
    secret_text_kind(c, &text)
}

/// 16 or 32 bytes of valid UTF-8 that no text kind takes: a CompactSeedQR to a seed scanner,
/// plain text to the message scanner (`docs/SCANNING.md` §4.3).
pub fn is_compact_text(bytes: &[u8]) -> bool {
    faraday_codec::classify::is_compact_seedqr(bytes) && core::str::from_utf8(bytes).is_ok()
}

/// Costs what [`secret_text_kind`] costs. [`secret_kind`] for Sign a message's scanner: 16 or 32
/// bytes of text no other kind takes are the message, but a key written as text is still
/// refused.
pub fn message_secret_kind(c: &Compute, bytes: &[u8]) -> Option<Kind> {
    if faraday_keys::gpg::is_paperkey(bytes) {
        return Some(Kind::Paperkey);
    }
    if is_compact_text(bytes) {
        let text = Text::of(Text::from_utf8_lossy(bytes).trim());
        return secret_text_kind(c, &text);
    }
    secret_kind(c, bytes)
}

/// Whether a read extended private key is one bare key of one line, which Add a key's form
/// takes; a key inside a descriptor or after an origin is named a private key and never loaded.
pub fn bare_xprv(text: &str) -> bool {
    let t = text.trim();
    !t.is_empty() && !t.contains(|c: char| c.is_whitespace() || matches!(c, '(' | '[' | ']' | '/'))
}

/// Costs what [`secret_kind`] costs but the paperkey's CRC, and an HMAC-SHA512 for English words
/// whose BIP-39 checksum fails. The secret kind a code's text is, if it is one.
pub fn secret_text_kind(c: &Compute, text: &str) -> Option<Kind> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    if matches!(t.len(), 48 | 96) && t.bytes().all(|b| b.is_ascii_digit()) {
        return Some(Kind::SeedQr);
    }
    if faraday_keys::identity::is_wif(t) {
        return Some(Kind::Wif);
    }
    if t.get(..5).is_some_and(|p| p.eq_ignore_ascii_case("nsec1")) {
        return Some(Kind::Nostr);
    }
    match faraday_intake::secret_text(c, t) {
        Some(faraday_intake::TextSecret::Words) => return Some(Kind::SeedWords),
        Some(faraday_intake::TextSecret::ExtendedPrivateKey) => return Some(Kind::Xprv),
        Some(faraday_intake::TextSecret::SilentSpendKey) => return Some(Kind::SpendKey),
        Some(faraday_intake::TextSecret::Wif) => return Some(Kind::Wif),
        None => {}
    }
    let words: Vec<&str> = t.split_whitespace().collect();
    if matches!(words.len(), 12 | 15 | 18 | 21 | 24)
        && let Some(lang) = on_a_word_list(&words)
    {
        // A seed of a list other than English is a seed.
        if checksum_holds(lang, &words) {
            return Some(Kind::SeedWords);
        }
        // 24 words whose BIP-39 checksum fails may be an aezeed, which has its own
        // (`docs/SCANNING.md` §4.2).
        if is_aezeed(&words) {
            return Some(Kind::Aezeed);
        }
        // 12 English words whose BIP-39 checksum fails may be an Electrum seed: Add a key's own
        // Scan opens its form with them in, every other scanner names them
        // (`docs/KEY-FORMS.md` §8.1).
        return Some(if lang == Language::English && is_electrum(&words) {
            Kind::ElectrumSeed
        } else {
            Kind::BadChecksum
        });
    }
    if let Ok(s) = faraday_bip::codex32::Codex32::parse(t) {
        return Some(if s.is_secret() {
            Kind::Codex32Secret
        } else {
            Kind::Codex32Share
        });
    }
    let lower = Text::lowercase(t);
    if faraday_bip::slip39::Share::parse(&lower).is_ok() {
        return Some(Kind::Slip39Share);
    }
    if lower.starts_with("ur:crypto-seed/") || lower.starts_with("ur:seed/") {
        return Some(Kind::UrSeed);
    }
    if faraday_intake::is_otpauth_migration(t) {
        return Some(Kind::Totp);
    }
    if faraday_codec::classify::looks_like_entries(t) {
        let one = t.lines().filter(|l| !l.trim().is_empty()).count() == 1;
        return Some(if one && faraday_codec::otpauth::is_otpauth(t) {
            Kind::Totp
        } else {
            Kind::Entries
        });
    }
    None
}

/// A lookup per word and an HMAC-SHA512. Whether the words are a standard or segwit Electrum
/// seed of a count Electrum's form takes, each word as the English list spells it in any case.
fn is_electrum(words: &[&str]) -> bool {
    use faraday_bip::electrum;
    if !electrum::WORD_COUNTS
        .iter()
        .any(|&n| usize::from(n) == words.len())
    {
        return false;
    }
    let joined = Text::lowercase(&Text::joined(words, " "));
    electrum::sentence(&joined).is_some_and(|s| electrum::seed_type(s.as_str()).is_ok())
}

/// A lookup per word and a CRC-32C over 29 bytes. Whether the words are an LND aezeed: 24 words
/// of the English list, its version byte and its CRC-32C holding.
fn is_aezeed(words: &[&str]) -> bool {
    let mut idx = [0u16; faraday_bip::aezeed::NUM_WORDS];
    if words.len() != idx.len() {
        return false;
    }
    for (slot, w) in idx.iter_mut().zip(words) {
        match Language::English.index_of(&Text::lowercase(w)) {
            Some(i) => *slot = i,
            None => {
                idx.zeroize();
                return false;
            }
        }
    }
    let holds = faraday_bip::aezeed::checksum_holds(&idx);
    idx.zeroize();
    holds
}

/// A lookup per word and list, and a checksum. The BIP-39 list Faraday reads that every word is
/// on, in any case, composed or decomposed, with or without accents; where several lists have
/// every word, the one whose checksum holds, else the first.
pub fn on_a_word_list(words: &[&str]) -> Option<Language> {
    let mut first = None;
    for lang in Language::ALL {
        if !words.iter().all(|w| lang.find_in(w).is_some()) {
            continue;
        }
        if checksum_holds(lang, words) {
            return Some(lang);
        }
        first = first.or(Some(lang));
    }
    first
}

/// A lookup per word. Whether `words`, all on `lang`'s list, are a seed of it by their checksum.
fn checksum_holds(lang: Language, words: &[&str]) -> bool {
    let mut idx = faraday_crypto::Zeroizing::new(Vec::with_capacity(words.len()));
    for w in words {
        match lang.find_in(w) {
            Some(i) => idx.push(i),
            None => return false,
        }
    }
    faraday_keys::words::from_indices(lang, &idx).is_ok()
}
