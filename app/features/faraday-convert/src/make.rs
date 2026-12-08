//! The conversions: each is `faraday-keys`', which reads its result back first; a code is read
//! back once more here, through the scanner's decoder (`main`'s `make`, `scan_reads`).

use faraday_bip::bip39::Language;
use faraday_codec::qr::QrMatrix;
use faraday_crypto::Zeroizing;
use faraday_crypto::work::Compute;
use faraday_keys::operations::WordsForm;
use faraday_keys::{Convert, Held, Keys, Reveal};

use crate::target::{Target, groups};
use crate::value::Value;

/// The shape a make is asked for: Seed XOR's parts, codex32's k and n, SLIP-39's.
pub(crate) struct Shape<'a> {
    pub(crate) parts: u8,
    pub(crate) k: u8,
    pub(crate) n: u8,
    pub(crate) slip_t: u8,
    pub(crate) slip: &'a [(u8, u8)],
    /// The codex32 identifiers other sets on the device carry (`taken::ids`).
    pub(crate) taken: &'a [[u8; 4]],
}

/// The fresh bytes `target` takes for key `i`'s shape.
pub(crate) fn need(keys: &Keys, i: usize, target: Target, s: &Shape<'_>) -> usize {
    match target {
        Target::SeedXor => faraday_keys::seed_xor_random_len(s.parts),
        Target::Codex32 => faraday_keys::codex32_random_len(s.k),
        Target::SlipSet => faraday_keys::slip39_random_len(
            keys.source_info(i).and_then(|k| k.seed_len).unwrap_or(32),
            s.slip_t,
            &groups(s.slip),
        ),
        _ => 0,
    }
}

/// Costs what the target's operation costs. What `target` writes of key `i`.
pub(crate) fn convert(
    keys: &Keys,
    c: &Compute,
    i: usize,
    target: Target,
    s: &Shape<'_>,
    random: &[u8],
) -> Result<Value, Convert> {
    let why = Reveal::PaperForm;
    let written = |form| keys.words_written(c, i, form, why).map(Value::Text);
    let code = |compact| {
        let (grid, words) = keys.seedqr_written(c, i, compact, why)?;
        if !scan_reads(keys, c, i, &grid, compact) {
            return Err(Convert::NotSameWallet);
        }
        Ok(Value::Code(grid, words))
    };
    match target {
        Target::SeedHex => keys.master_seed_hex(c, i, why).map(Value::Text),
        Target::Xprv => keys.master_xprv(c, i, why).map(Value::Text),
        Target::Words => written(WordsForm::Words),
        Target::SeedQr => code(false),
        Target::CompactSeedQr => code(true),
        Target::HexEntropy => written(WordsForm::HexEntropy),
        Target::WordNumbers => written(WordsForm::Numbers),
        Target::Starts => written(WordsForm::Starts),
        Target::SeedXor => keys
            .seed_xor_converted(c, i, s.parts, random, why)
            .map(Value::Set),
        Target::SlipOne => keys.slip39_one_of_one(c, i, why).map(Value::Text),
        Target::SlipSet => keys
            .slip39_converted(c, i, s.slip_t, &groups(s.slip), random, why)
            .map(Value::Set),
        Target::Codex32 => keys
            .codex32_converted(c, i, s.k, s.n, (random, s.taken), why)
            .map(Value::Set),
    }
}

/// Costs a scan of the code and a parse of the words. Whether a scanner reading `grid`'s
/// modules gets key `i`'s own SeedQR: exactly one code is read, a CompactSeedQR's entropy is
/// written as the words' digits first, and the digits are checked against the key's words.
pub(crate) fn scan_reads(
    keys: &Keys,
    c: &Compute,
    i: usize,
    grid: &Held<Box<QrMatrix>>,
    compact: bool,
) -> bool {
    let (w, h, luma) = grid.to_luma(6, 4);
    let luma = Zeroizing::new(luma);
    let read = faraday_codec::decode::decode_luma(c, w, h, &luma);
    let [one] = read.as_slice() else {
        return false;
    };
    reads_as(keys, c, i, &one.bytes, compact)
}

/// Costs a parse of the words. Whether a code's payload `bytes` is key `i`'s own SeedQR: a
/// CompactSeedQR's entropy is written as the words' digits first, and the store answers only
/// whether the digits are the key's words. Check my copy's scan asks it of the code scanned.
pub(crate) fn reads_as(keys: &Keys, c: &Compute, i: usize, bytes: &[u8], compact: bool) -> bool {
    let digits;
    let payload: &[u8] = if compact {
        let Ok(m) = faraday_keys::words::from_compact_seedqr(bytes, Language::English) else {
            return false;
        };
        digits = faraday_codec::seedqr::to_digits(&m);
        digits.expose().as_bytes()
    } else {
        bytes
    };
    keys.seedqr_reads_as(c, i, payload) == Some(true)
}
