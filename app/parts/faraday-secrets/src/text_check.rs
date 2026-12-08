//! What a text holds that may not leave the device or be compared: a
//! secret (F236). The device's own classifier, reused: the whole text is
//! put through [`faraday_scan_part::secret_kind`] and read as a file, and so is
//! every part of it a secret can hide in (a token, a run of digits, a run
//! of words, an armoured key). Transfer's Send text refuses what it finds,
//! and so does My seed makes my wallet's Compare with the wallet app's.

use faraday_scan_part::{Kind, LineForm, classify, line_form};

use crate::kind::{Exposure, SecretKind, exposure};
use faraday_bip::bip39::Language;
use faraday_crypto::work::Compute;
use faraday_kernel::session::FileKind;
use faraday_text::Text;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// The most text sent: at the medium part size and the default speed
/// about a hundred frames (F236). More goes as a file.
pub const MAX_TEXT: usize = 16 * 1024;

/// What the check found in the text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextCheck {
    /// Nothing is refused: empty, or fit to show.
    Fine,
    /// Over [`MAX_TEXT`] bytes.
    TooLong,
    /// The whole text is this secret.
    Secret(SecretKind),
    /// This secret is in the text.
    Inside(SecretKind),
    /// Part of a code that can hold a secret, and the rest is missing.
    Partial,
    /// Bare hex of the length of BIP-39 entropy or a BIP-32 seed.
    SeedHex,
}

/// Costs a classification of the whole text as a file and, per part of
/// it, what `faraday_scan_part::secret_kind` costs: a checksum or a parse for a
/// part that can be a secret, a lookup for each word. What is refused in
/// `text`: the device's classifier on the whole and on every part a secret
/// can hide in, a part of the shape of a key whether or not its checksum
/// holds, a text over [`MAX_TEXT`]. A 64-digit hex string is not refused:
/// a SHA-256, a transaction id and a block hash are that (F236).
pub fn check(c: &Compute, text: &str) -> TextCheck {
    let t = text.trim();
    if t.is_empty() {
        return TextCheck::Fine;
    }
    if t.len() > MAX_TEXT {
        return TextCheck::TooLong;
    }
    let cleaned = without_invisible(t);
    let t = cleaned.as_deref().unwrap_or(t).trim();
    if let Some(kind) = named(faraday_scan_part::secret_kind(c, t.as_bytes())) {
        // A key among other words is found in the text, not the text.
        if kind == SecretKind::Xprv && t.split_whitespace().nth(1).is_some() {
            return TextCheck::Inside(kind);
        }
        return TextCheck::Secret(kind);
    }
    let file = classify(c, "text.txt", t.as_bytes());
    // Bare hex the Inbox lists as a hex seed is shown or refused by its
    // length below (a 64-digit hash is not refused): only a file is held.
    let hex_line = line_form(c, t) == Some(LineForm::HexSeed);
    if exposure(file) == Exposure::Secret && !hex_line {
        return TextCheck::Secret(file_secret(file));
    }
    inside(c, t).unwrap_or(TextCheck::Fine)
}

/// The text without the characters that show nothing and could split a
/// word the checks read: a zero-width space, joiner or non-joiner, a word
/// joiner, a byte order mark and a soft hyphen, or `None` when it has none.
pub fn without_invisible(t: &str) -> Option<Text> {
    let hidden = |ch: char| {
        matches!(
            ch,
            '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{2060}' | '\u{FEFF}' | '\u{00AD}'
        )
    };
    if t.contains(hidden) {
        let mut out = Text::with_room(t.len());
        for ch in t.chars().filter(|&ch| !hidden(ch)) {
            out.push(ch);
        }
        Some(out)
    } else {
        None
    }
}

/// The secret kind the scanner named, as Send text names it: the scanner's classifier is the one,
/// so what a scan calls a secret this refuses. A kind of the scanner that is no secret cannot come
/// from its secret classifier.
fn named(kind: Option<Kind>) -> Option<SecretKind> {
    Some(match kind? {
        Kind::SeedWords => SecretKind::SeedWords,
        Kind::SeedQr => SecretKind::SeedQr,
        Kind::CompactSeedQr => SecretKind::CompactSeedQr,
        Kind::Codex32Secret => SecretKind::Codex32Secret,
        Kind::Codex32Share => SecretKind::Codex32Share,
        Kind::Slip39Share => SecretKind::Slip39Share,
        // Electrum's words are words whose BIP-39 checksum fails, to a text field.
        Kind::BadChecksum | Kind::ElectrumSeed => SecretKind::BadChecksum,
        Kind::Aezeed => SecretKind::Aezeed,
        Kind::Wif => SecretKind::Wif,
        Kind::Xprv => SecretKind::Xprv,
        Kind::UrSeed => SecretKind::UrSeed,
        Kind::Nostr => SecretKind::Nostr,
        Kind::SpendKey => SecretKind::SpendKey,
        Kind::Paperkey => SecretKind::Paperkey,
        Kind::Totp => SecretKind::Totp,
        Kind::Entries => SecretKind::Entries,
        Kind::Psbt
        | Kind::Transaction
        | Kind::Wallet
        | Kind::SplitSheets
        | Kind::AccountKey
        | Kind::Address
        | Kind::PaymentRequest
        | Kind::SilentAddress
        | Kind::Message
        | Kind::Gpg
        | Kind::File
        | Kind::Labels
        | Kind::Invoice
        | Kind::Web
        | Kind::Kef
        | Kind::Text
        | Kind::Unreadable => return None,
    })
}

/// What a file kind that is a secret is called.
fn file_secret(kind: FileKind) -> SecretKind {
    use FileKind as F;
    match kind {
        F::Words => SecretKind::SeedWords,
        F::SeedPart => SecretKind::Codex32Share,
        F::Entries => SecretKind::Entries,
        F::SecretWallet | F::KeyWithSecret => SecretKind::Wallet,
        _ => SecretKind::Wif,
    }
}

/// Costs what [`check`] costs for the parts. What some part of `t` is, if
/// it is a secret.
fn inside(c: &Compute, t: &str) -> Option<TextCheck> {
    armour(t)
        .or_else(|| digits(t))
        .map(TextCheck::Inside)
        .or_else(|| tokens(c, t))
        .or_else(|| words(c, t).map(TextCheck::Inside))
}

/// An armoured private key (PEM, PGP).
fn armour(t: &str) -> Option<SecretKind> {
    let upper = Text::ascii_uppercase(t);
    (upper.contains("-----BEGIN") && upper.contains("PRIVATE KEY")).then_some(SecretKind::Wif)
}

/// A run of 48 or 96 digits, or of 12 or 24 groups of four: a SeedQR.
fn digits(t: &str) -> Option<SecretKind> {
    let plain = t
        .split(|ch: char| !ch.is_ascii_digit())
        .any(|run| matches!(run.len(), 48 | 96));
    let mut groups = 0;
    let mut grouped = false;
    for tok in t.split_whitespace() {
        if tok.len() == 4 && tok.bytes().all(|b| b.is_ascii_digit()) {
            groups += 1;
            grouped |= groups >= 12;
        } else {
            groups = 0;
        }
    }
    (plain || grouped).then_some(SecretKind::SeedQr)
}

/// The signs that join a value to its name or are put round it.
const JOINS: &str = ",;=?&#%()[]{}<>\"'|";

/// The types of UR known to be public: a PSBT. Parts of any other type
/// are not shown until the message is whole and read.
fn ur_is_public(ur_type: &str) -> bool {
    let t = Text::ascii_lowercase(ur_type);
    matches!(t.as_str(), "psbt" | "crypto-psbt")
}

/// The types of UR that hold a private key or a seed's share, and that
/// the registry does not read: one is refused whole.
fn ur_is_secret(ur_type: &str) -> bool {
    let t = Text::ascii_lowercase(ur_type);
    let t = t.strip_prefix("crypto-").unwrap_or(&t);
    matches!(t, "eckey" | "sskr")
}

/// Puts `piece` in `parts`, trimmed of the punctuation round it, and each
/// piece of it after a label (cut at `:` and `/`) long enough to be a key,
/// whole and trimmed.
fn add_labelled<'a>(parts: &mut Vec<&'a str>, piece: &'a str) {
    let trim = |s: &'a str| s.trim_matches(|ch: char| !ch.is_alphanumeric());
    parts.push(piece);
    parts.push(trim(piece));
    for sub in piece.split([':', '/']).filter(|s| s.len() >= 26) {
        parts.push(sub);
        parts.push(trim(sub));
    }
    for sub in trim(piece).split([':', '/']).filter(|s| s.len() >= 26) {
        parts.push(sub);
        parts.push(trim(sub));
    }
}

/// Costs what `faraday_scan_part::secret_text_kind` costs, for each part of a
/// token long enough to be a key, and a classification for one that
/// holds a private key's letters. Each whitespace-separated token, whole,
/// trimmed of the punctuation round it, cut at the signs that join a
/// value to its name (`,;=?&#%()[]{}<>"'|`, so a payment link's query too), and again at `:` and `/` (a
/// label such as `p2wpkh:` or `nostr:`), as a secret of the classifier or
/// a key's shape; and the `ur:` parts put together.
fn tokens(c: &Compute, t: &str) -> Option<TextCheck> {
    let mut ur = faraday_codec::ur::Decoder::new();
    for tok in t.split_whitespace() {
        if let Some(found) = token(c, &mut ur, tok) {
            return Some(found);
        }
        // A key next to or inside a percent escape (`sweep%20<key>`): the token again with each
        // valid escape decoded, in a wiped copy.
        if let Some(decoded) = percent_decoded(tok) {
            for part in decoded.as_str().split_whitespace() {
                if let Some(found) = token(c, &mut ur, part) {
                    return Some(found);
                }
            }
        }
    }
    // A message of a type not known to be public that never came whole.
    ur.ur_type()
        .is_some_and(|ty| !ur_is_public(&ty))
        .then_some(TextCheck::Partial)
}

/// `tok` as a form-encoded value: each valid `%XX` that is an ASCII character decoded, each one
/// above ASCII read as a space, and in a link's query (a token with a `?`; base64 has none) each
/// `+` too (a key is ASCII, so these only cut it free of what is beside it), or `None` when it has
/// none. The copy is a [`Text`], which wipes what it holds.
fn percent_decoded(tok: &str) -> Option<Text> {
    let bytes = tok.as_bytes();
    let hex = |b: u8| char::from(b).to_digit(16);
    let mut out: Option<Text> = None;
    let mut i = 0;
    let mut from = 0;
    let query = tok.contains('?');
    while i < bytes.len() {
        let (ch, len) = if query && bytes[i] == b'+' {
            (' ', 1)
        } else if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            let ch = if h < 8 {
                char::from_u32(h * 16 + l)
            } else {
                None
            };
            (ch.unwrap_or(' '), 3)
        } else {
            i += 1;
            continue;
        };
        let o = out.get_or_insert_with(|| Text::with_room(tok.len()));
        o.push_str(&tok[from..i]);
        o.push(ch);
        i += len;
        from = i;
    }
    let mut o = out?;
    o.push_str(&tok[from..]);
    Some(o)
}

/// One whitespace-separated token: see [`tokens`].
fn token(c: &Compute, ur: &mut faraday_codec::ur::Decoder, tok: &str) -> Option<TextCheck> {
    {
        let trimmed = tok.trim_matches(|ch: char| !ch.is_alphanumeric());
        let mut parts: Vec<&str> = Vec::new();
        add_labelled(&mut parts, tok);
        add_labelled(&mut parts, trimmed);
        for piece in tok.split(|ch: char| JOINS.contains(ch)) {
            add_labelled(&mut parts, piece);
            if let Some(i) = piece.find("://") {
                let start = piece[..i]
                    .rfind(|ch: char| !(ch.is_ascii_alphanumeric() || "+-.".contains(ch)))
                    .map_or(0, |j| j + 1);
                parts.push(&piece[start..]);
            }
        }
        // The `ur:` strings, at the start of a part or after a sign.
        let mut urs: Vec<&str> = Vec::new();
        for &part in &parts {
            let lower = Text::ascii_lowercase(part);
            for (i, _) in lower.match_indices("ur:") {
                let opens = i == 0
                    || !part[..i]
                        .chars()
                        .next_back()
                        .is_some_and(|ch| ch.is_ascii_alphanumeric());
                if opens && !urs.contains(&&part[i..]) {
                    urs.push(&part[i..]);
                }
            }
        }
        for u in urs {
            if let Some(found) = ur_part(c, ur, u) {
                return Some(found);
            }
        }
        let mut seen: Vec<&str> = Vec::new();
        for part in parts {
            if seen.contains(&part) {
                continue;
            }
            seen.push(part);
            if part.len() < 26 && !part.contains("://") && !faraday_codec::ur::is_ur(part) {
                continue;
            }
            if seed_hex(part) {
                return Some(TextCheck::SeedHex);
            }
            if let Some(kind) =
                named(faraday_scan_part::secret_text_kind(c, part)).or_else(|| shape(part))
            {
                return Some(TextCheck::Inside(kind));
            }
            if Text::ascii_lowercase(part).contains("prv")
                && exposure(classify(c, "part.txt", part.as_bytes())) == Exposure::Secret
            {
                return Some(TextCheck::Inside(SecretKind::Xprv));
            }
        }
    }
    None
}

/// Whether `part` is bare hex of 32, 40, 48, 56 or 128 digits (BIP-39
/// entropy, a BIP-32 seed), with or without `0x`. 64 digits (a hash) is not.
fn seed_hex(part: &str) -> bool {
    let bare = part
        .strip_prefix("0x")
        .or_else(|| part.strip_prefix("0X"))
        .unwrap_or(part);
    matches!(bare.len(), 32 | 40 | 48 | 56 | 128) && bare.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A string of the shape of a secret, whether or not its checksum holds
/// (a typo does not make a key safe to show): a WIF's length and first
/// character in base58, and a codex32 string's characters and length.
fn shape(part: &str) -> Option<SecretKind> {
    const BASE58: &str = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
    let first = part.chars().next()?;
    if ((part.len() == 51 && matches!(first, '5' | '9'))
        || (part.len() == 52 && matches!(first, 'K' | 'L' | 'c')))
        && part.chars().all(|ch| BASE58.contains(ch))
    {
        return Some(SecretKind::Wif);
    }
    const BECH32: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    if (48..=127).contains(&part.len())
        && part.get(..3).is_some_and(|p| p.eq_ignore_ascii_case("ms1"))
        && part[3..]
            .chars()
            .all(|ch| BECH32.contains(ch.to_ascii_lowercase()))
    {
        let index = u8::to_ascii_lowercase(&part.as_bytes()[8]);
        return Some(if index == b's' {
            SecretKind::Codex32Secret
        } else {
            SecretKind::Codex32Share
        });
    }
    None
}

/// Costs a CBOR read, and what [`check`] costs for the text of a
/// `ur:bytes`. One `ur:` string fed to the decoder: what it is if it is a
/// secret, or a part of a message of a type that can hold one and is not
/// whole yet (a part of the other message the decoder was reading, when it
/// is dropped for this one).
fn ur_part(c: &Compute, dec: &mut faraday_codec::ur::Decoder, tok: &str) -> Option<TextCheck> {
    use faraday_codec::ur::Message;
    let before = dec.ur_type();
    let Ok(fed) = ur_feed(dec, tok) else {
        return None;
    };
    let message = match fed {
        UrFed::Whole(message) => message,
        UrFed::More { restarted } => {
            return (restarted && before.is_some_and(|ty| !ur_is_public(&ty)))
                .then_some(TextCheck::Partial);
        }
    };
    match message {
        Message::Other { ur_type, .. } if ur_is_secret(&ur_type) => Some(TextCheck::Partial),
        Message::Other { ur_type, cbor } => match faraday_qr::registry::read(&ur_type, &cbor) {
            Err(faraday_qr::registry::Error::Private) => Some(TextCheck::Inside(SecretKind::Xprv)),
            Err(faraday_qr::registry::Error::Seed) => Some(TextCheck::Inside(SecretKind::UrSeed)),
            _ => None,
        },
        Message::Bytes(b) => match check(c, &Text::from_utf8_lossy(&b)) {
            TextCheck::Secret(k) | TextCheck::Inside(k) => Some(TextCheck::Inside(k)),
            r @ (TextCheck::Partial | TextCheck::SeedHex) => Some(r),
            TextCheck::Fine | TextCheck::TooLong => None,
        },
        Message::Psbt(_) => None,
    }
}

/// What one UR part did to the decoder ([`ur_feed`]).
enum UrFed {
    /// The message is whole; the decoder is left empty.
    Whole(faraday_codec::ur::Message),
    /// More parts are wanted. `restarted` when the part began another message, which replaced
    /// the one being read.
    More { restarted: bool },
}

/// One UR part into `decoder`. A part of another message starts that message in an empty
/// decoder, which takes the old one's place; one no decoder reads is refused and leaves the
/// message being read as it was. A message once whole is taken out, so the decoder is empty for
/// the next.
fn ur_feed(decoder: &mut faraday_codec::ur::Decoder, text: &str) -> Result<UrFed, ()> {
    let restarted = match decoder.receive(text) {
        Ok(_) => false,
        Err(faraday_codec::ur::Error::Mismatch) => {
            let mut fresh = faraday_codec::ur::Decoder::new();
            if fresh.receive(text).is_err() {
                return Err(());
            }
            *decoder = fresh;
            true
        }
        Err(_) => return Err(()),
    };
    if decoder.is_complete() {
        return core::mem::take(decoder)
            .into_message()
            .map(UrFed::Whole)
            .ok_or(());
    }
    Ok(UrFed::More { restarted })
}

/// The words of each BIP-39 list Faraday reads, in NFKD and without their
/// accents where a Latin list has them, and the SLIP-39 list.
fn lists() -> &'static (Vec<HashSet<Text>>, HashSet<&'static str>) {
    static LISTS: OnceLock<(Vec<HashSet<Text>>, HashSet<&'static str>)> = OnceLock::new();
    LISTS.get_or_init(|| {
        let bip39 = Language::ALL
            .iter()
            .map(|l| {
                let mut set: HashSet<Text> = HashSet::new();
                for w in l.words_nfkd() {
                    set.extend(
                        faraday_bip::bip39::fold(w).map(|f| f.as_chars().iter().copied().collect()),
                    );
                    set.insert(Text::of(w));
                }
                set
            })
            .collect();
        let slip39 = (0..faraday_bip::slip39::WORDLIST_LEN as u16)
            .map(faraday_bip::slip39::word)
            .collect();
        (bip39, slip39)
    })
}

/// The English BIP-39 words by their first four letters (a word of three
/// letters by itself), which identify each: steel plates carry seeds so.
fn prefixes() -> &'static HashMap<&'static str, &'static str> {
    static PREFIXES: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    PREFIXES.get_or_init(|| {
        let mut map = HashMap::new();
        for w in Language::English.words_nfkd() {
            map.entry(w.get(..4).unwrap_or(w)).or_insert(*w);
        }
        map
    })
}

/// Whether a character is a combining mark, which stays in a word.
fn is_mark(ch: char) -> bool {
    matches!(
        ch as u32,
        0x300..=0x36F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0x3099..=0x309A
            | 0xFE20..=0xFE2F
    )
}

/// Costs what `faraday_scan_part::secret_text_kind` costs for a run found. Eleven
/// or more words in a row of one BIP-39 list, checksum or not, or nineteen
/// or more of the SLIP-39 list: a seed one word short is most of a seed.
/// Also twelve words in a row of which eleven are on one BIP-39 list, or
/// twenty of which nineteen are on the SLIP-39 list: one misspelt or
/// off-list word anywhere in a seed. And twelve or more words in a row that
/// are each the first four letters of an English word (a three-letter word
/// as it is), the form of a seed on a steel plate.
/// Words are cut at every character that is no letter and no combining
/// mark, so a name or a quote glued to a word (`MNEMONIC="abandon`) does
/// not hide it; numbers and punctuation between the words (a numbered
/// list) do not break a run.
fn words(c: &Compute, t: &str) -> Option<SecretKind> {
    let (bip39, slip39) = lists();
    // As the lists are stored: decomposed, in lower case.
    let ws: Vec<Text> = t
        .split_whitespace()
        .flat_map(|tok| tok.split(|ch: char| !(ch.is_alphabetic() || is_mark(ch))))
        .filter(|w| !w.is_empty())
        .map(|w| faraday_bip::bip39::nfkd_lower(w).collect())
        .collect();
    let slip = faraday_bip::slip39::MIN_WORDS;
    if longest_run(&ws, |w| slip39.contains(w)) >= slip - 1
        || dense_window(&ws, slip, slip - 1, |w| slip39.contains(w)).is_some()
    {
        return Some(SecretKind::Slip39Share);
    }
    // Twelve or more first-four-letter forms of English words in a row.
    let short = prefixes();
    let (mut start, mut best) = (0, (0, 0));
    for end in 0..=ws.len() {
        if end < ws.len() && short.contains_key(ws[end].as_str()) {
            continue;
        }
        if end - start > best.1 - best.0 {
            best = (start, end);
        }
        start = end + 1;
    }
    if best.1 - best.0 >= 12 {
        let full: Vec<Text> = ws[best.0..best.1]
            .iter()
            .map(|w| Text::of(short.get(w.as_str()).unwrap_or(&"")))
            .collect();
        return Some(run_kind(c, &full));
    }
    // A word on a list as it is, or without its accents.
    let on = |list: &HashSet<Text>, w: &str| {
        list.contains(w)
            || faraday_bip::bip39::fold(w)
                .is_some_and(|f| list.contains(&f.as_chars().iter().copied().collect::<Text>()))
    };
    for list in bip39 {
        let mut start = 0;
        for end in 0..=ws.len() {
            if end < ws.len() && on(list, &ws[end]) {
                continue;
            }
            if end - start >= 11 {
                return Some(run_kind(c, &ws[start..end]));
            }
            start = end + 1;
        }
    }
    // A misspelt or off-list word anywhere in a seed's worth of words.
    for list in bip39 {
        if let Some(at) = dense_window(&ws, 12, 11, |w| on(list, w)) {
            return Some(run_kind(c, &ws[at..at + 12]));
        }
    }
    None
}

/// The start of the first window of `size` consecutive words of which at
/// least `need` are on the list: a seed with one word misspelt.
fn dense_window(
    ws: &[Text],
    size: usize,
    need: usize,
    on_list: impl Fn(&str) -> bool,
) -> Option<usize> {
    let hits: Vec<bool> = ws.iter().map(|w| on_list(w)).collect();
    let mut count = 0;
    for (i, &hit) in hits.iter().enumerate() {
        count += usize::from(hit);
        if i >= size {
            count -= usize::from(hits[i - size]);
        }
        if i + 1 >= size && count >= need {
            return Some(i + 1 - size);
        }
    }
    None
}

/// The length of the longest run of words `on_list` holds.
fn longest_run(ws: &[Text], on_list: impl Fn(&str) -> bool) -> usize {
    let (mut best, mut run) = (0, 0);
    for w in ws {
        run = if on_list(w) { run + 1 } else { 0 };
        best = best.max(run);
    }
    best
}

/// Costs what `faraday_scan_part::secret_text_kind` costs, up to ten times. The
/// name of a run of 11 or more words: what the classifier says of its
/// first and its last 12, 15, 18, 21 or 24 words, else words that fail
/// their checksum.
fn run_kind(c: &Compute, run: &[Text]) -> SecretKind {
    for n in [12usize, 15, 18, 21, 24] {
        if n > run.len() {
            break;
        }
        for at in [0, run.len() - n] {
            let joined = Text::joined(&run[at..at + n], " ");
            if let Some(kind) = named(faraday_scan_part::secret_text_kind(c, &joined)) {
                return kind;
            }
        }
    }
    SecretKind::BadChecksum
}
