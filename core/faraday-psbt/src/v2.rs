//! A BIP-370 (version 2) PSBT, held as its key-value maps, which is the
//! form BIP-375 silent payments arrive in.
//!
//! `bitcoin` reads version 0 only, so this module reads the maps
//! itself and keeps every pair as it came: [`PsbtV2::to_bytes`] writes
//! back exactly what was read plus what was set. Two bridges let the
//! signer the rest of the crate is built around do its work on one:
//! [`PsbtV2::to_v0`] writes the version 0 PSBT of the same transaction,
//! once every output has its script, and [`PsbtV2::merge_signed`] takes
//! the signatures a signing pass added there back into this one.
//! [`PsbtV2::from_v0`] goes the other way: the version 2 PSBT of a
//! version 0 one, which [`PsbtV2::to_v0`] turns back into the same
//! bytes.
//!
//! What it checks on reading is BIP-370's shape: the version is 2, the
//! counts are there and match the maps, no `PSBT_GLOBAL_UNSIGNED_TX`,
//! every input names its previous output and every output its amount
//! and its script (BIP-375 lets a silent payment output, which carries
//! `PSBT_OUT_SP_V0_INFO`, leave the script out), the fallback locktime,
//! the modifiable flags, the sequence and the required locktimes of
//! their sizes, a required time locktime from 500 000 000 and a
//! required height locktime from 1 to 499 999 999, no taproot signature
//! with a sighash byte of 0 (BIP-341), no key twice in a map, no key data on a
//! field BIP-370 defines without any, nothing
//! after the last map. A silent payment (BIP-375) is refused when read
//! for signing.

use alloc::vec::Vec;
use core::fmt;
use core::sync::atomic::{AtomicUsize, Ordering};

use bitcoin::absolute::LockTime;
use bitcoin::hashes::Hash;
use bitcoin::transaction::Version;
use bitcoin::{Amount, OutPoint, ScriptBuf, Sequence, Transaction, TxIn, TxOut, Txid, Witness};
use faraday_crypto::work::{Compute, Work};

use crate::base64;

/// The magic bytes every binary PSBT starts with.
const MAGIC: &[u8; 5] = b"psbt\xff";

/// `PSBT_GLOBAL_UNSIGNED_TX`, which a version 2 PSBT must not carry.
pub const GLOBAL_UNSIGNED_TX: u8 = 0x00;
/// `PSBT_GLOBAL_TX_VERSION`.
pub const GLOBAL_TX_VERSION: u8 = 0x02;
/// `PSBT_GLOBAL_FALLBACK_LOCKTIME`.
pub const GLOBAL_FALLBACK_LOCKTIME: u8 = 0x03;
/// `PSBT_GLOBAL_INPUT_COUNT`.
pub const GLOBAL_INPUT_COUNT: u8 = 0x04;
/// `PSBT_GLOBAL_OUTPUT_COUNT`.
pub const GLOBAL_OUTPUT_COUNT: u8 = 0x05;
/// `PSBT_GLOBAL_TX_MODIFIABLE`.
pub const GLOBAL_TX_MODIFIABLE: u8 = 0x06;
/// `PSBT_GLOBAL_VERSION`.
pub const GLOBAL_VERSION: u8 = 0xfb;

/// `PSBT_IN_NON_WITNESS_UTXO`.
pub const IN_NON_WITNESS_UTXO: u8 = 0x00;
/// `PSBT_IN_WITNESS_UTXO`.
pub const IN_WITNESS_UTXO: u8 = 0x01;
/// `PSBT_IN_PARTIAL_SIG`.
pub const IN_PARTIAL_SIG: u8 = 0x02;
/// `PSBT_IN_SIGHASH_TYPE`.
pub const IN_SIGHASH_TYPE: u8 = 0x03;
/// `PSBT_IN_REDEEM_SCRIPT`.
pub const IN_REDEEM_SCRIPT: u8 = 0x04;
/// `PSBT_IN_BIP32_DERIVATION`.
pub const IN_BIP32_DERIVATION: u8 = 0x06;
/// `PSBT_IN_FINAL_SCRIPTSIG`.
pub const IN_FINAL_SCRIPTSIG: u8 = 0x07;
/// `PSBT_IN_FINAL_SCRIPTWITNESS`.
pub const IN_FINAL_SCRIPTWITNESS: u8 = 0x08;
/// `PSBT_IN_PREVIOUS_TXID`.
pub const IN_PREVIOUS_TXID: u8 = 0x0e;
/// `PSBT_IN_OUTPUT_INDEX`.
pub const IN_OUTPUT_INDEX: u8 = 0x0f;
/// `PSBT_IN_SEQUENCE`.
pub const IN_SEQUENCE: u8 = 0x10;
/// `PSBT_IN_REQUIRED_TIME_LOCKTIME`.
pub const IN_REQUIRED_TIME_LOCKTIME: u8 = 0x11;
/// `PSBT_IN_REQUIRED_HEIGHT_LOCKTIME`.
pub const IN_REQUIRED_HEIGHT_LOCKTIME: u8 = 0x12;
/// `PSBT_IN_TAP_KEY_SIG`.
pub const IN_TAP_KEY_SIG: u8 = 0x13;
/// `PSBT_IN_TAP_SCRIPT_SIG`.
pub const IN_TAP_SCRIPT_SIG: u8 = 0x14;
/// `PSBT_IN_TAP_BIP32_DERIVATION`.
pub const IN_TAP_BIP32_DERIVATION: u8 = 0x16;
/// `PSBT_IN_TAP_INTERNAL_KEY`.
pub const IN_TAP_INTERNAL_KEY: u8 = 0x17;
/// `PSBT_IN_TAP_MERKLE_ROOT`.
pub const IN_TAP_MERKLE_ROOT: u8 = 0x18;

/// `PSBT_OUT_AMOUNT`.
pub const OUT_AMOUNT: u8 = 0x03;
/// `PSBT_OUT_SCRIPT`.
pub const OUT_SCRIPT: u8 = 0x04;
/// BIP-370: a required time locktime is at least this, and a required
/// height locktime below it.
const LOCKTIME_THRESHOLD: u32 = 500_000_000;

/// Whether a pair of an input map is a taproot signature
/// (`PSBT_IN_TAP_KEY_SIG`, `PSBT_IN_TAP_SCRIPT_SIG`) of 65 bytes whose
/// sighash byte is 0: BIP-341 makes it invalid, since the default type
/// is written as 64 bytes.
pub(crate) fn is_zero_sighash_tap_sig(key: &[u8], value: &[u8]) -> bool {
    let tap_sig = key == [IN_TAP_KEY_SIG] || key.first() == Some(&IN_TAP_SCRIPT_SIG);
    tap_sig && is_zero_sighash_schnorr(value)
}

/// Whether a Schnorr signature is 65 bytes with sighash byte 0, which
/// BIP-341 makes invalid; in a PSBT field and in a finalized witness alike.
pub(crate) fn is_zero_sighash_schnorr(sig: &[u8]) -> bool {
    sig.len() == 65 && sig[64] == 0
}

/// `PSBT_GLOBAL_SP_ECDH_SHARE`: BIP-375's silent payment field, which
/// Faraday refuses.
pub const GLOBAL_SP_ECDH_SHARE: u8 = 0x07;
/// `PSBT_GLOBAL_SP_DLEQ`: BIP-375's silent payment field, which Faraday
/// refuses.
pub const GLOBAL_SP_DLEQ: u8 = 0x08;
/// `PSBT_IN_SP_ECDH_SHARE`: BIP-375's silent payment field, which Faraday
/// refuses.
pub const IN_SP_ECDH_SHARE: u8 = 0x1d;
/// `PSBT_IN_SP_DLEQ`: BIP-375's silent payment field, which Faraday
/// refuses.
pub const IN_SP_DLEQ: u8 = 0x1e;
/// `PSBT_OUT_SP_V0_INFO`: BIP-375's silent payment output, whose script
/// may be left out.
pub const OUT_SP_V0_INFO: u8 = 0x09;
/// `PSBT_OUT_SP_V0_LABEL`: BIP-375's silent payment output's label.
pub const OUT_SP_V0_LABEL: u8 = 0x0a;

/// The global fields version 0 does not have, which [`PsbtV2::to_v0`]
/// leaves out: BIP-370's and BIP-375's.
pub(crate) const GLOBAL_V2_ONLY: &[u8] = &[
    GLOBAL_TX_VERSION,
    GLOBAL_FALLBACK_LOCKTIME,
    GLOBAL_INPUT_COUNT,
    GLOBAL_OUTPUT_COUNT,
    GLOBAL_TX_MODIFIABLE,
    GLOBAL_VERSION,
    GLOBAL_SP_ECDH_SHARE,
    GLOBAL_SP_DLEQ,
];
/// The input fields version 0 does not have: BIP-370's and BIP-375's.
pub(crate) const INPUT_V2_ONLY: &[u8] = &[
    IN_PREVIOUS_TXID,
    IN_OUTPUT_INDEX,
    IN_SEQUENCE,
    IN_REQUIRED_TIME_LOCKTIME,
    IN_REQUIRED_HEIGHT_LOCKTIME,
    IN_SP_ECDH_SHARE,
    IN_SP_DLEQ,
];
/// The output fields version 0 does not have: BIP-370's and BIP-375's.
pub(crate) const OUTPUT_V2_ONLY: &[u8] = &[OUT_AMOUNT, OUT_SCRIPT, OUT_SP_V0_INFO, OUT_SP_V0_LABEL];

/// The input fields a signing pass adds, which [`PsbtV2::merge_signed`]
/// takes back: partial signatures, the final scriptSig and witness,
/// taproot key and script signatures, and MuSig2's public nonces and
/// partial signatures (BIP-373).
const SIGNING_FIELDS: &[u8] = &[
    IN_PARTIAL_SIG,
    IN_FINAL_SCRIPTSIG,
    IN_FINAL_SCRIPTWITNESS,
    IN_TAP_KEY_SIG,
    IN_TAP_SCRIPT_SIG,
    crate::musig::IN_PUB_NONCE,
    crate::musig::IN_PARTIAL_SIG,
];

/// Why a version 2 PSBT could not be read or bridged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The text is not valid base64.
    Base64,
    /// The bytes do not start with the PSBT magic.
    NotPsbt,
    /// The bytes end inside a map.
    Truncated,
    /// A compact size is not written in its shortest form.
    NonMinimalSize,
    /// A key appears twice in one map.
    DuplicateKey,
    /// Bytes follow the last map.
    TrailingBytes,
    /// `PSBT_GLOBAL_VERSION` is absent or not 2.
    Version,
    /// A field BIP-370 requires is absent, has the wrong length, or
    /// carries key data it is defined without; the text names it.
    Field(&'static str),
    /// `PSBT_GLOBAL_UNSIGNED_TX` is present, which version 2 excludes.
    UnsignedTx,
    /// An output has no script yet, so there is no transaction to sign.
    NoScript {
        /// Output index.
        output: usize,
    },
    /// The inputs' required locktimes cannot all be met by one
    /// locktime: some ask for a time and others for a height.
    Locktime,
    /// The version 0 PSBT written from this one did not read back.
    Bridge,
    /// The signed version 0 PSBT is not of this transaction, or it
    /// changes a field this one already has.
    Mismatch,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}") // not shown: a developer's text; the app shows no PSBT's parse error
    }
}

impl core::error::Error for Error {}

/// The pairs the maps' searches and walks have stepped over, every
/// thread's: one relaxed addition a call, read by [`pairs_walked`].
static WALKED: AtomicUsize = AtomicUsize::new(0);

/// Notes `n` pairs stepped over.
fn walked(n: usize) {
    WALKED.fetch_add(n, Ordering::Relaxed);
}

/// How many pairs the maps of this process have stepped over so far, in
/// a search, a walk or a change of a map, every thread's. A test compares
/// it before and after reading or writing out a PSBT at two sizes, to hold
/// that the work grows in proportion to the size (spec 07, W2); a search
/// for each pair of a map would make it grow with the square.
pub fn pairs_walked() -> usize {
    WALKED.load(Ordering::Relaxed)
}

/// One map of a PSBT: its key-value pairs in the order they were read,
/// with what was set since at the end.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Map {
    pairs: Vec<(Vec<u8>, Vec<u8>)>,
}

impl Map {
    /// The value under the whole key `key` (type byte and key data).
    pub fn get(&self, key: &[u8]) -> Option<&[u8]> {
        let at = self.pairs.iter().position(|(k, _)| k == key);
        walked(at.map_or(self.pairs.len(), |at| at + 1));
        at.map(|at| self.pairs[at].1.as_slice())
    }

    /// The value under the key that is the type `ty` alone.
    pub fn get_type(&self, ty: u8) -> Option<&[u8]> {
        self.get(&[ty])
    }

    /// Every pair of type `ty`, as (key data, value). `ty` is below
    /// `0xfd`, so it is the key's whole first byte.
    pub fn all_of(&self, ty: u8) -> impl Iterator<Item = (&[u8], &[u8])> {
        walked(self.pairs.len());
        self.pairs
            .iter()
            .filter(move |(k, _)| k.first() == Some(&ty))
            .map(|(k, v)| (&k[1..], v.as_slice()))
    }

    /// Every pair, as (whole key, value).
    pub fn pairs(&self) -> impl Iterator<Item = (&[u8], &[u8])> {
        walked(self.pairs.len());
        self.pairs.iter().map(|(k, v)| (k.as_slice(), v.as_slice()))
    }

    /// Sets `key` to `value`, in place if it is there, at the end if not.
    pub fn set(&mut self, key: Vec<u8>, value: Vec<u8>) {
        walked(self.pairs.len());
        match self.pairs.iter_mut().find(|(k, _)| *k == key) {
            Some((_, v)) => *v = value,
            None => self.pairs.push((key, value)),
        }
    }

    /// Removes `key`, where it is there.
    pub fn remove(&mut self, key: &[u8]) {
        walked(self.pairs.len());
        self.pairs.retain(|(k, _)| k != key);
    }

    /// Removes every pair of type `ty`.
    pub fn remove_type(&mut self, ty: u8) {
        walked(self.pairs.len());
        self.pairs.retain(|(k, _)| k.first() != Some(&ty));
    }

    /// A map of these pairs, in this order.
    pub(crate) fn from_pairs(pairs: Vec<(Vec<u8>, Vec<u8>)>) -> Map {
        Map { pairs }
    }

    /// Writes the map: its pairs, then the separator.
    pub(crate) fn write_to(&self, out: &mut Vec<u8>) {
        self.write(out);
    }

    fn write(&self, out: &mut Vec<u8>) {
        for (k, v) in &self.pairs {
            write_compact(out, k.len() as u64);
            out.extend_from_slice(k);
            write_compact(out, v.len() as u64);
            out.extend_from_slice(v);
        }
        out.push(0);
    }

    /// A copy without the pairs whose type is in `drop`.
    fn without(&self, drop: &[u8]) -> Map {
        Map {
            pairs: self
                .pairs
                .iter()
                .filter(|(k, _)| !k.first().is_some_and(|t| drop.contains(t)))
                .cloned()
                .collect(),
        }
    }
}

/// A reader over the PSBT's bytes.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], Error> {
        let end = self.at.checked_add(n).ok_or(Error::Truncated)?;
        let slice = self.bytes.get(self.at..end).ok_or(Error::Truncated)?;
        self.at = end;
        Ok(slice)
    }

    /// A compact size, which must be written in its shortest form (as
    /// Bitcoin Core and rust-bitcoin require): `fd` holds at least
    /// 0xfd, `fe` over 0xffff and `ff` over 0xffff_ffff.
    fn compact(&mut self) -> Result<u64, Error> {
        let first = self.take(1)?[0];
        let (value, least) = match first {
            0xfd => (
                u64::from(u16::from_le_bytes(
                    self.take(2)?.try_into().expect("two bytes"),
                )),
                0xfd,
            ),
            0xfe => (
                u64::from(u32::from_le_bytes(
                    self.take(4)?.try_into().expect("four bytes"),
                )),
                0x1_0000,
            ),
            0xff => (
                u64::from_le_bytes(self.take(8)?.try_into().expect("eight bytes")),
                0x1_0000_0000,
            ),
            n => return Ok(u64::from(n)),
        };
        if value < least {
            return Err(Error::NonMinimalSize);
        }
        Ok(value)
    }

    fn map(&mut self) -> Result<Map, Error> {
        let mut map = Map::default();
        let mut seen = alloc::collections::BTreeSet::new();
        loop {
            let key_len = self.compact()?;
            if key_len == 0 {
                return Ok(map);
            }
            let key = self.take(usize::try_from(key_len).map_err(|_| Error::Truncated)?)?;
            let key = key.to_vec();
            let value_len = self.compact()?;
            let value = self
                .take(usize::try_from(value_len).map_err(|_| Error::Truncated)?)?
                .to_vec();
            if !seen.insert(key.clone()) {
                return Err(Error::DuplicateKey);
            }
            map.pairs.push((key, value));
        }
    }
}

/// One map of a PSBT's bytes, from `at`, which is moved past it.
pub(crate) fn read_map(bytes: &[u8], at: &mut usize) -> Result<Map, Error> {
    let mut r = Reader { bytes, at: *at };
    let map = r.map()?;
    *at = r.at;
    Ok(map)
}

/// The fields BIP-370 defines with no key data, by map, and the unsigned
/// transaction's type, which BIP-174 defines with none: a pair of one of
/// these types whose key is longer than the type byte is refused by both
/// readers, as Bitcoin Core and HWI refuse it. BIP-375's fields are not
/// listed: a file with one is refused when read for signing.
const GLOBAL_UNKEYED: &[(u8, &str)] = &[
    (GLOBAL_UNSIGNED_TX, "PSBT_GLOBAL_UNSIGNED_TX"),
    (GLOBAL_TX_VERSION, "PSBT_GLOBAL_TX_VERSION"),
    (GLOBAL_FALLBACK_LOCKTIME, "PSBT_GLOBAL_FALLBACK_LOCKTIME"),
    (GLOBAL_INPUT_COUNT, "PSBT_GLOBAL_INPUT_COUNT"),
    (GLOBAL_OUTPUT_COUNT, "PSBT_GLOBAL_OUTPUT_COUNT"),
    (GLOBAL_TX_MODIFIABLE, "PSBT_GLOBAL_TX_MODIFIABLE"),
    (GLOBAL_VERSION, "PSBT_GLOBAL_VERSION"),
];
const INPUT_UNKEYED: &[(u8, &str)] = &[
    (IN_PREVIOUS_TXID, "PSBT_IN_PREVIOUS_TXID"),
    (IN_OUTPUT_INDEX, "PSBT_IN_OUTPUT_INDEX"),
    (IN_SEQUENCE, "PSBT_IN_SEQUENCE"),
    (IN_REQUIRED_TIME_LOCKTIME, "PSBT_IN_REQUIRED_TIME_LOCKTIME"),
    (
        IN_REQUIRED_HEIGHT_LOCKTIME,
        "PSBT_IN_REQUIRED_HEIGHT_LOCKTIME",
    ),
];
const OUTPUT_UNKEYED: &[(u8, &str)] = &[
    (OUT_AMOUNT, "PSBT_OUT_AMOUNT"),
    (OUT_SCRIPT, "PSBT_OUT_SCRIPT"),
];

/// Refuses a map of a version 2 file that holds a keyed pair of a field
/// defined with no key data.
fn check_unkeyed(map: &Map, fields: &[(u8, &'static str)]) -> Result<(), Error> {
    for (key, _) in map.pairs.iter().filter(|(k, _)| k.len() > 1) {
        if let Some((_, name)) = fields.iter().find(|(t, _)| Some(t) == key.first()) {
            return Err(Error::Field(name));
        }
    }
    Ok(())
}

/// A version 2 file's maps as [`check_unkeyed`] holds them.
fn check_unkeyed_maps<'m>(
    global: &Map,
    inputs: impl IntoIterator<Item = &'m Map>,
    outputs: impl IntoIterator<Item = &'m Map>,
) -> Result<(), Error> {
    check_unkeyed(global, GLOBAL_UNKEYED)?;
    for m in inputs {
        check_unkeyed(m, INPUT_UNKEYED)?;
    }
    for m in outputs {
        check_unkeyed(m, OUTPUT_UNKEYED)?;
    }
    Ok(())
}

/// A field that may be absent and, present, is `n` bytes.
fn sized<'m>(
    map: &'m Map,
    ty: u8,
    n: usize,
    name: &'static str,
) -> Result<Option<&'m [u8]>, Error> {
    match map.get_type(ty) {
        Some(v) if v.len() != n => Err(Error::Field(name)),
        v => Ok(v),
    }
}

fn write_compact(out: &mut Vec<u8>, n: u64) {
    match n {
        0..=0xfc => out.push(n as u8),
        0xfd..=0xffff => {
            out.push(0xfd);
            out.extend_from_slice(&(n as u16).to_le_bytes());
        }
        0x1_0000..=0xffff_ffff => {
            out.push(0xfe);
            out.extend_from_slice(&(n as u32).to_le_bytes());
        }
        _ => {
            out.push(0xff);
            out.extend_from_slice(&n.to_le_bytes());
        }
    }
}

/// A compact size that is the whole of `bytes`.
fn compact_value(bytes: &[u8]) -> Option<u64> {
    let mut r = Reader { bytes, at: 0 };
    let n = r.compact().ok()?;
    (r.at == bytes.len()).then_some(n)
}

/// A little-endian `u32` that is the whole of `bytes`.
fn u32_value(bytes: &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}

/// A PSBT file's maps as written, whatever its version: what
/// [`read_file`] gives.
pub(crate) struct File {
    /// 0 or 2.
    pub version: u32,
    /// Whether the file writes `PSBT_GLOBAL_VERSION`.
    pub explicit_version: bool,
    /// The global map.
    pub global: Map,
    /// Version 2 only: one map per input.
    pub inputs: Vec<Map>,
    /// Version 2 only: one map per output.
    pub outputs: Vec<Map>,
}

/// Reads the maps of a file as the person has it, for the signer check:
/// the global map, and for version 2 the counted input and output maps.
/// What BIP-370 requires of the fields is the caller's own parse; this
/// reads the structure, so a file it refuses is one no parser reads.
pub(crate) fn read_file(bytes: &[u8]) -> Result<File, Error> {
    if bytes.len() < MAGIC.len() || &bytes[..MAGIC.len()] != MAGIC {
        return Err(Error::NotPsbt);
    }
    let mut r = Reader {
        bytes,
        at: MAGIC.len(),
    };
    let global = r.map()?;
    let (version, explicit_version) = match global.get_type(GLOBAL_VERSION) {
        None => (0, false),
        Some(v) => (
            u32_value(v).ok_or(Error::Field("PSBT_GLOBAL_VERSION"))?,
            true,
        ),
    };
    let (mut inputs, mut outputs) = (Vec::new(), Vec::new());
    match version {
        0 => {}
        2 => {
            let count = |ty, name| {
                global
                    .get_type(ty)
                    .and_then(compact_value)
                    .ok_or(Error::Field(name))
            };
            let n_in = count(GLOBAL_INPUT_COUNT, "PSBT_GLOBAL_INPUT_COUNT")?;
            let n_out = count(GLOBAL_OUTPUT_COUNT, "PSBT_GLOBAL_OUTPUT_COUNT")?;
            if n_in.saturating_add(n_out) > (bytes.len() - r.at) as u64 {
                return Err(Error::Truncated);
            }
            for _ in 0..n_in {
                inputs.push(r.map()?);
            }
            for _ in 0..n_out {
                outputs.push(r.map()?);
            }
            check_unkeyed_maps(&global, &inputs, &outputs)?;
        }
        _ => return Err(Error::Version),
    }
    Ok(File {
        version,
        explicit_version,
        global,
        inputs,
        outputs,
    })
}

impl Map {
    /// The pairs whose type is in `only`, as (whole key, value).
    pub(crate) fn pairs_of_types<'a>(
        &'a self,
        only: &'a [u8],
    ) -> impl Iterator<Item = (&'a [u8], &'a [u8])> + 'a {
        self.pairs()
            .filter(move |(k, _)| k.first().is_some_and(|t| only.contains(t)))
    }
}

/// The bytes a pair takes written out: its key's length, the key, the
/// value's length and the value.
pub(crate) fn pair_len(key: &[u8], value: &[u8]) -> usize {
    let mut out = Vec::new();
    write_compact(&mut out, key.len() as u64);
    write_compact(&mut out, value.len() as u64);
    out.len() + key.len() + value.len()
}

/// A version 2 PSBT as its maps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsbtV2 {
    /// The global map.
    pub global: Map,
    /// One map per input, in order.
    pub inputs: Vec<Map>,
    /// One map per output, in order.
    pub outputs: Vec<Map>,
}

/// An output's script, where it has one. BIP-370's `PSBT_OUT_SCRIPT` is
/// the scriptPubKey, so an empty value is the empty script; only on a
/// BIP-375 silent payment output (`PSBT_OUT_SP_V0_INFO`) does an empty
/// value stand for the script not yet given, as BIP-375's reference
/// reads it.
fn script_given(map: &Map) -> Option<&[u8]> {
    let script = map.get_type(OUT_SCRIPT)?;
    let pending = script.is_empty() && map.get_type(OUT_SP_V0_INFO).is_some();
    (!pending).then_some(script)
}

/// What BIP-370 and BIP-341 ask of an input map on reading: its
/// previous output, the sizes of its sequence and required locktimes, a
/// required time locktime from 500 000 000 and a required height
/// locktime from 1 to 499 999 999, no taproot signature whose sighash
/// byte is 0.
fn check_input(map: &Map) -> Result<(), Error> {
    if map.get_type(IN_PREVIOUS_TXID).map(<[u8]>::len) != Some(32) {
        return Err(Error::Field("PSBT_IN_PREVIOUS_TXID"));
    }
    if map.get_type(IN_OUTPUT_INDEX).and_then(u32_value).is_none() {
        return Err(Error::Field("PSBT_IN_OUTPUT_INDEX"));
    }
    sized(map, IN_SEQUENCE, 4, "PSBT_IN_SEQUENCE")?;
    if let Some(t) = sized(
        map,
        IN_REQUIRED_TIME_LOCKTIME,
        4,
        "PSBT_IN_REQUIRED_TIME_LOCKTIME",
    )?
    .and_then(u32_value)
        && t < LOCKTIME_THRESHOLD
    {
        return Err(Error::Field("PSBT_IN_REQUIRED_TIME_LOCKTIME"));
    }
    if let Some(h) = sized(
        map,
        IN_REQUIRED_HEIGHT_LOCKTIME,
        4,
        "PSBT_IN_REQUIRED_HEIGHT_LOCKTIME",
    )?
    .and_then(u32_value)
        && !(1..LOCKTIME_THRESHOLD).contains(&h)
    {
        return Err(Error::Field("PSBT_IN_REQUIRED_HEIGHT_LOCKTIME"));
    }
    if map.pairs().any(|(k, v)| is_zero_sighash_tap_sig(k, v)) {
        return Err(Error::Field(
            // not wording: the fields BIP-370 names
            "PSBT_IN_TAP_KEY_SIG or PSBT_IN_TAP_SCRIPT_SIG",
        ));
    }
    Ok(())
}

impl PsbtV2 {
    /// Costs a decode of the whole PSBT: reads the binary encoding.
    pub fn parse_bytes(c: &Compute, bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() < MAGIC.len() || &bytes[..MAGIC.len()] != MAGIC {
            return Err(Error::NotPsbt);
        }
        c.count(Work::PsbtParse);
        let mut r = Reader {
            bytes,
            at: MAGIC.len(),
        };
        let global = r.map()?;
        if global.get_type(GLOBAL_VERSION).and_then(u32_value) != Some(2) {
            return Err(Error::Version);
        }
        check_unkeyed(&global, GLOBAL_UNKEYED)?;
        if global.get_type(GLOBAL_UNSIGNED_TX).is_some() {
            return Err(Error::UnsignedTx);
        }
        if global
            .get_type(GLOBAL_TX_VERSION)
            .and_then(u32_value)
            .is_none()
        {
            return Err(Error::Field("PSBT_GLOBAL_TX_VERSION"));
        }
        let count = |ty, name| {
            global
                .get_type(ty)
                .and_then(compact_value)
                .ok_or(Error::Field(name))
        };
        sized(
            &global,
            GLOBAL_FALLBACK_LOCKTIME,
            4,
            "PSBT_GLOBAL_FALLBACK_LOCKTIME",
        )?;
        sized(
            &global,
            GLOBAL_TX_MODIFIABLE,
            1,
            "PSBT_GLOBAL_TX_MODIFIABLE",
        )?;
        let n_in = count(GLOBAL_INPUT_COUNT, "PSBT_GLOBAL_INPUT_COUNT")?;
        let n_out = count(GLOBAL_OUTPUT_COUNT, "PSBT_GLOBAL_OUTPUT_COUNT")?;
        // Every map takes at least its terminating byte, so a count
        // above what is left is refused. The lists grow as maps are read:
        // a map is far larger than its one byte, so nothing is reserved
        // from a count the bytes have not yet backed.
        let left = (bytes.len() - r.at) as u64;
        if n_in.saturating_add(n_out) > left {
            return Err(Error::Truncated);
        }
        let mut inputs = Vec::new();
        for _ in 0..n_in {
            let map = r.map()?;
            check_unkeyed(&map, INPUT_UNKEYED)?;
            check_input(&map)?;
            inputs.push(map);
        }
        let mut outputs = Vec::new();
        for _ in 0..n_out {
            let map = r.map()?;
            check_unkeyed(&map, OUTPUT_UNKEYED)?;
            if map.get_type(OUT_AMOUNT).map(<[u8]>::len) != Some(8) {
                return Err(Error::Field("PSBT_OUT_AMOUNT"));
            }
            // BIP-375: a silent payment output (PSBT_OUT_SP_V0_INFO)
            // has no script until the shares give it.
            if map.get_type(OUT_SCRIPT).is_none() && map.get_type(OUT_SP_V0_INFO).is_none() {
                return Err(Error::Field("PSBT_OUT_SCRIPT"));
            }
            outputs.push(map);
        }
        if r.at != bytes.len() {
            return Err(Error::TrailingBytes);
        }
        Ok(PsbtV2 {
            global,
            inputs,
            outputs,
        })
    }

    /// Costs a base64 decode and what [`PsbtV2::parse_bytes`] costs:
    /// reads the base64 text encoding. Surrounding whitespace is
    /// ignored, and white space inside the text too, after its first
    /// seven characters, which must be the magic's with nothing between
    /// them.
    pub fn parse_base64(c: &Compute, text: &str) -> Result<Self, Error> {
        // Only a PSBT's own magic is decoded: any other text, a seed's
        // words run together included, is refused before a decode.
        if !base64::starts_like_psbt(text.as_bytes()) {
            return Err(Error::NotPsbt);
        }
        let bytes = base64::decode(text).map_err(|_| Error::Base64)?;
        Self::parse_bytes(c, &bytes)
    }

    /// The binary encoding.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        self.global.write(&mut out);
        for map in self.inputs.iter().chain(self.outputs.iter()) {
            map.write(&mut out);
        }
        out
    }

    /// The base64 text encoding.
    pub fn to_base64(&self) -> alloc::string::String {
        base64::encode(&self.to_bytes())
    }

    /// The outpoint input `index` spends, as a transaction serializes
    /// it: the txid as stored, then the index little-endian.
    pub fn outpoint_bytes(&self, index: usize) -> [u8; 36] {
        let map = &self.inputs[index];
        let mut out = [0u8; 36];
        out[..32].copy_from_slice(map.get_type(IN_PREVIOUS_TXID).expect("checked on reading"));
        out[32..].copy_from_slice(map.get_type(IN_OUTPUT_INDEX).expect("checked on reading"));
        out
    }

    /// Output `index`'s script, where it has one.
    pub fn output_script(&self, index: usize) -> Option<&[u8]> {
        self.outputs[index].get_type(OUT_SCRIPT)
    }

    /// BIP-370's locktime: the largest of the inputs' required
    /// locktimes of the one kind every input that states one can meet,
    /// heights first, and the fallback locktime (or 0) when none states
    /// one.
    pub fn locktime(&self) -> Result<u32, Error> {
        let mut any = false;
        let (mut heights_ok, mut times_ok) = (true, true);
        let (mut height, mut time) = (0u32, 0u32);
        for map in &self.inputs {
            let h = map.get_type(IN_REQUIRED_HEIGHT_LOCKTIME);
            let t = map.get_type(IN_REQUIRED_TIME_LOCKTIME);
            if h.is_none() && t.is_none() {
                continue;
            }
            any = true;
            match h {
                Some(h) => {
                    let h = u32_value(h).ok_or(Error::Field("PSBT_IN_REQUIRED_HEIGHT_LOCKTIME"))?;
                    height = height.max(h);
                }
                None => heights_ok = false,
            }
            match t {
                Some(t) => {
                    let t = u32_value(t).ok_or(Error::Field("PSBT_IN_REQUIRED_TIME_LOCKTIME"))?;
                    time = time.max(t);
                }
                None => times_ok = false,
            }
        }
        if !any {
            return match self.global.get_type(GLOBAL_FALLBACK_LOCKTIME) {
                Some(v) => u32_value(v).ok_or(Error::Field("PSBT_GLOBAL_FALLBACK_LOCKTIME")),
                None => Ok(0),
            };
        }
        if heights_ok {
            Ok(height)
        } else if times_ok {
            Ok(time)
        } else {
            Err(Error::Locktime)
        }
    }

    /// The unsigned transaction, once every output has its script
    /// ([`script_given`]).
    pub fn unsigned_tx(&self) -> Result<Transaction, Error> {
        let version = self
            .global
            .get_type(GLOBAL_TX_VERSION)
            .and_then(u32_value)
            .ok_or(Error::Field("PSBT_GLOBAL_TX_VERSION"))?;
        let input = self
            .inputs
            .iter()
            .enumerate()
            .map(|(i, map)| {
                let point = self.outpoint_bytes(i);
                let txid = Txid::from_byte_array(point[..32].try_into().expect("32 bytes"));
                let vout = u32::from_le_bytes(point[32..].try_into().expect("four bytes"));
                let sequence = map
                    .get_type(IN_SEQUENCE)
                    .and_then(u32_value)
                    .unwrap_or(u32::MAX);
                TxIn {
                    previous_output: OutPoint { txid, vout },
                    script_sig: ScriptBuf::new(),
                    sequence: Sequence(sequence),
                    witness: Witness::new(),
                }
            })
            .collect();
        let mut output = Vec::with_capacity(self.outputs.len());
        for (i, map) in self.outputs.iter().enumerate() {
            let amount = u64::from_le_bytes(
                map.get_type(OUT_AMOUNT)
                    .expect("checked on reading")
                    .try_into()
                    .expect("eight bytes"),
            );
            let script = script_given(map).ok_or(Error::NoScript { output: i })?;
            output.push(TxOut {
                value: Amount::from_sat(amount),
                script_pubkey: ScriptBuf::from_bytes(script.to_vec()),
            });
        }
        Ok(Transaction {
            version: Version(version as i32),
            lock_time: LockTime::from_consensus(self.locktime()?),
            input,
            output,
        })
    }

    /// Whether any BIP-375 silent payment field is present: global
    /// 0x07 or 0x08, input 0x1d or 0x1e, output 0x09 or 0x0a.
    pub fn has_silent_fields(&self) -> bool {
        let any = |m: &Map, types: &[u8]| types.iter().any(|t| m.all_of(*t).next().is_some());
        any(&self.global, &[GLOBAL_SP_ECDH_SHARE, GLOBAL_SP_DLEQ])
            || self
                .inputs
                .iter()
                .any(|m| any(m, &[IN_SP_ECDH_SHARE, IN_SP_DLEQ]))
            || self
                .outputs
                .iter()
                .any(|m| any(m, &[OUT_SP_V0_INFO, OUT_SP_V0_LABEL]))
    }

    /// Costs a decode of the whole PSBT: the version 0 PSBT of the same
    /// transaction, with every field version 0 has, for the signer.
    pub fn to_v0(&self, c: &Compute) -> Result<crate::Psbt, Error> {
        let tx = self.unsigned_tx()?;
        let mut out = MAGIC.to_vec();
        let mut global = self.global.without(GLOBAL_V2_ONLY);
        global.remove_type(GLOBAL_UNSIGNED_TX);
        global.pairs.insert(
            0,
            (
                alloc::vec![GLOBAL_UNSIGNED_TX],
                bitcoin::consensus::serialize(&tx),
            ),
        );
        global.write(&mut out);
        for map in &self.inputs {
            map.without(INPUT_V2_ONLY).write(&mut out);
        }
        for map in &self.outputs {
            map.without(OUTPUT_V2_ONLY).write(&mut out);
        }
        crate::Psbt::parse_bytes(c, &out).map_err(|_| Error::Bridge)
    }

    /// Costs a write and a read of the version 0 PSBT's maps: takes the
    /// version 2 PSBT of `psbt`, a version 0 one. Every pair of `psbt`
    /// is kept in its order but `PSBT_GLOBAL_UNSIGNED_TX` and a
    /// `PSBT_GLOBAL_VERSION` of 0; the transaction's version, its
    /// locktime as the fallback locktime and the counts lead the global
    /// map, each input's outpoint and sequence lead its map, each
    /// output's amount and script lead its map, and the global map ends
    /// with a `PSBT_GLOBAL_VERSION` of 2, as BIP-370 lays a version 2
    /// PSBT out. [`PsbtV2::to_v0`] of it writes `psbt`'s bytes back
    /// where its unsigned transaction is its first pair, it carries no
    /// `PSBT_GLOBAL_VERSION`, and no pair of a type BIP-375 defines for
    /// version 2 alone (global `0x07`/`0x08`, input `0x1d`/`0x1e`,
    /// output `0x09`/`0x0a`): such a pair, unknown to version 0, is kept
    /// and then reads as that field, which `to_v0` leaves out.
    pub fn from_v0(c: &Compute, psbt: &crate::Psbt) -> PsbtV2 {
        c.count(Work::PsbtParse);
        let tx = psbt.unsigned_tx();
        let bytes = psbt.to_bytes();
        let mut r = Reader {
            bytes: &bytes,
            at: MAGIC.len(),
        };
        let read = |r: &mut Reader| r.map().expect("a PSBT this crate wrote reads back");
        let v0_global = read(&mut r);
        let mut global = Map::default();
        global.set(
            alloc::vec![GLOBAL_TX_VERSION],
            (tx.version.0 as u32).to_le_bytes().to_vec(),
        );
        global.set(
            alloc::vec![GLOBAL_FALLBACK_LOCKTIME],
            tx.lock_time.to_consensus_u32().to_le_bytes().to_vec(),
        );
        let mut count = |ty: u8, n: usize| {
            let mut v = Vec::new();
            write_compact(&mut v, n as u64);
            global.set(alloc::vec![ty], v);
        };
        count(GLOBAL_INPUT_COUNT, tx.input.len());
        count(GLOBAL_OUTPUT_COUNT, tx.output.len());
        for (k, v) in v0_global
            .without(&[GLOBAL_UNSIGNED_TX, GLOBAL_VERSION])
            .pairs
        {
            global.set(k, v);
        }
        global.set(alloc::vec![GLOBAL_VERSION], 2u32.to_le_bytes().to_vec());
        let inputs = tx
            .input
            .iter()
            .map(|txin| {
                let mut map = Map::default();
                let point = &txin.previous_output;
                map.set(
                    alloc::vec![IN_PREVIOUS_TXID],
                    point.txid.to_byte_array().to_vec(),
                );
                map.set(
                    alloc::vec![IN_OUTPUT_INDEX],
                    point.vout.to_le_bytes().to_vec(),
                );
                map.set(
                    alloc::vec![IN_SEQUENCE],
                    txin.sequence.0.to_le_bytes().to_vec(),
                );
                map.pairs.extend(read(&mut r).pairs);
                map
            })
            .collect();
        let outputs = tx
            .output
            .iter()
            .map(|txout| {
                let mut map = Map::default();
                map.set(
                    alloc::vec![OUT_AMOUNT],
                    txout.value.to_sat().to_le_bytes().to_vec(),
                );
                map.set(
                    alloc::vec![OUT_SCRIPT],
                    txout.script_pubkey.as_bytes().to_vec(),
                );
                map.pairs.extend(read(&mut r).pairs);
                map
            })
            .collect();
        PsbtV2 {
            global,
            inputs,
            outputs,
        }
    }

    /// Takes into this PSBT what a signing pass added to its version 0
    /// form ([`PsbtV2::to_v0`]): every input pair of a signing field
    /// (`SIGNING_FIELDS`: partial signatures, final scripts, taproot
    /// and MuSig2 signatures and nonces) this one does not have, and
    /// nothing else. Refuses, changing nothing, when the signed PSBT is
    /// of another transaction or changes a pair this one already has.
    pub fn merge_signed(&mut self, signed: &crate::Psbt) -> Result<usize, Error> {
        self.merge_signed_by(signed, &[])
    }

    /// [`PsbtV2::merge_signed`] for a pass that wrote the MuSig2 public
    /// nonces `written` (`SignResult::nonces_written`): a nonce pair on
    /// an input that has another value here is replaced when its
    /// participant key, aggregate key and value are exactly one of `written` on
    /// that input, as round 1 writes a new nonce over an older one of
    /// this device's. On such an input the MuSig2 partial signatures the
    /// signed PSBT no longer has go, as they were made against the nonce
    /// it replaces, and so does the nonce of another participant that
    /// the signed PSBT no longer has when that participant's partial
    /// signature goes too (a mend removes both: the nonce is spent).
    /// Every other changed pair, another participant's nonce included,
    /// is still refused.
    pub fn merge_signed_by(
        &mut self,
        signed: &crate::Psbt,
        written: &[crate::sign::NonceWritten],
    ) -> Result<usize, Error> {
        if signed.unsigned_tx() != &self.unsigned_tx()? {
            return Err(Error::Mismatch);
        }
        let bytes = signed.to_bytes();
        let mut r = Reader {
            bytes: &bytes,
            at: MAGIC.len(),
        };
        r.map().map_err(|_| Error::Bridge)?;
        let mut added: Vec<(usize, Vec<u8>, Vec<u8>)> = Vec::new();
        let mut removed: Vec<(usize, Vec<u8>)> = Vec::new();
        for (i, ours) in self.inputs.iter().enumerate() {
            let theirs = r.map().map_err(|_| Error::Bridge)?;
            let signing = |k: &[u8]| k.first().is_some_and(|t| SIGNING_FIELDS.contains(t));
            let wrote = |k: &[u8], v: &[u8]| {
                k.len() == 1 + 33 + 33
                    && written.iter().any(|w| {
                        w.input == i
                            && w.participant.serialize()[..] == k[1..34]
                            && w.aggregate.serialize()[..] == k[34..67]
                            && w.nonce[..] == *v
                    })
            };
            let mut replaced = false;
            for (k, v) in theirs.pairs().filter(|(k, _)| signing(k)) {
                match ours.get(k) {
                    Some(existing) if existing == v => {}
                    Some(_) if k.first() == Some(&crate::musig::IN_PUB_NONCE) && wrote(k, v) => {
                        replaced = true;
                        added.push((i, k.to_vec(), v.to_vec()));
                    }
                    Some(_) => return Err(Error::Mismatch),
                    None => added.push((i, k.to_vec(), v.to_vec())),
                }
            }
            if replaced {
                let gone_psig = |k: &[u8]| {
                    let mut psig = k.to_vec();
                    psig[0] = crate::musig::IN_PARTIAL_SIG;
                    ours.get(&psig).is_some() && theirs.get(&psig).is_none()
                };
                for (k, _) in ours.pairs() {
                    let psig = k.first() == Some(&crate::musig::IN_PARTIAL_SIG);
                    let spent_nonce = k.first() == Some(&crate::musig::IN_PUB_NONCE)
                        && k.len() == 1 + 33 + 33
                        && gone_psig(k);
                    if (psig || spent_nonce) && theirs.get(k).is_none() {
                        removed.push((i, k.to_vec()));
                    }
                }
            }
        }
        for (i, k) in removed {
            self.inputs[i].remove(&k);
        }
        let n = added.len();
        let mut bytes = Vec::new();
        let mut finalized = alloc::collections::BTreeSet::new();
        for (i, k, v) in &added {
            if let Some(b) = self.added_sighash_byte(*i, k, v) {
                bytes.push(b);
            } else if matches!(
                k.first(),
                Some(&IN_FINAL_SCRIPTSIG | &IN_FINAL_SCRIPTWITNESS)
            ) {
                finalized.insert(*i);
            }
        }
        for i in finalized {
            bytes.extend(crate::verify::finalized_sighash_bytes(signed.inner(), i));
        }
        for (i, k, v) in added {
            self.inputs[i].set(k, v);
        }
        self.update_modifiable(&bytes);
        Ok(n)
    }

    /// The sighash byte of a signature pair a signing pass adds on input
    /// `i`: the last byte of an ECDSA or Schnorr signature (a 64-byte
    /// Schnorr signature is `DEFAULT`, 0), the input's own
    /// `PSBT_IN_SIGHASH_TYPE` for a MuSig2 partial signature, which
    /// states none. `None` for a pair that is not a signature.
    fn added_sighash_byte(&self, i: usize, key: &[u8], value: &[u8]) -> Option<u8> {
        match *key.first()? {
            IN_PARTIAL_SIG => value.last().copied(),
            IN_TAP_KEY_SIG | IN_TAP_SCRIPT_SIG => match value.len() {
                64 => Some(0),
                65 => value.last().copied(),
                _ => None,
            },
            crate::musig::IN_PARTIAL_SIG => Some(match self.inputs[i].get_type(IN_SIGHASH_TYPE) {
                Some(&[b, _, _, _]) => b,
                _ => 0,
            }),
            _ => None,
        }
    }

    /// BIP-370's rule for a signer on `PSBT_GLOBAL_TX_MODIFIABLE`, for the
    /// sighash bytes of the signatures just added: each not using
    /// `SIGHASH_ANYONECANPAY` clears bit 0 (inputs), each not using
    /// `SIGHASH_NONE` clears bit 1 (outputs), each using `SIGHASH_SINGLE`
    /// sets bit 2. A PSBT without the field, or with one that is not a
    /// single byte, is left as it is.
    fn update_modifiable(&mut self, sighashes: &[u8]) {
        let Some(&[mut flags]) = self.global.get_type(GLOBAL_TX_MODIFIABLE) else {
            return;
        };
        for b in sighashes {
            if b & 0x80 == 0 {
                flags &= !0b001;
            }
            if b & 0x1f != 2 {
                flags &= !0b010;
            }
            if b & 0x1f == 3 {
                flags |= 0b100;
            }
        }
        self.global
            .set(alloc::vec![GLOBAL_TX_MODIFIABLE], alloc::vec![flags]);
    }
}
