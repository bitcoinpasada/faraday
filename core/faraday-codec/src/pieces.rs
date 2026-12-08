//! The pieces of one wallet's description, put back together (`docs/WALLETS.md` §2, "Pieces of
//! a description"; the forms are §3.2's). A person may hold a wallet in pieces: the sheets of a
//! split backup (a multisig config holding some of its keys), a cosigner's key line
//! (`73C5DA0A: xpub…` under a `Derivation:` line, or `[73c5da0a/48h/0h/0h/2h]xpub…/<0;1>/*`), a
//! BSMS signer record, a Coldcard key export, or the whole description. [`read`] reads one piece;
//! [`Pieces`] holds what the pieces in hand say and rebuilds the wallet once they say all of it.
//!
//! Every form of §3.2 arrives as one of three kinds of piece:
//!
//! - a **config**: a multisig config, whole or a share, with its name, its `M of N`, its format
//!   and the keys it holds, each under the derivation in force;
//! - **keys**: key lines, a BSMS signer record's key (taken only when its signature holds), or the one key of a Coldcard export that the
//!   wallet's format names. A `ur:crypto-account` or `ur:crypto-hdkey` arrives as the key
//!   expression it decodes to (`faraday-qr`), so it is a key line;
//! - a **whole** description: a descriptor, a BIP-388 policy, a BSMS descriptor record, Sparrow's
//!   or another wallet's file, `ur:crypto-output`. It is read by the one reader of whole
//!   descriptions (`faraday-intake`) and handed here read ([`Piece::whole`]); it is kept exactly
//!   as it arrived and never rebuilt from its keys, so `multi()` stays `multi()`.
//!
//! Nothing is guessed (fail closed). Overlapping pieces deduplicate, a key compared by the key
//! itself, so a `Zpub` and the `xpub` of one key are one key. A piece is refused, and what is in
//! hand stays as it was, when it gives a fingerprint already in hand another key or another
//! derivation, carries another name, states another quorum or format, brings more keys than the
//! quorum names or a key of another network, holds a key whose SLIP-132 version names another
//! script than the format, names one fingerprint twice (a share), adds a key to a whole
//! description, or is a key with no origin (a bare xpub says neither whose key it is nor at what
//! path). A Coldcard export, which holds one key per script type, is taken only once the format is
//! known, and only where exactly one of its multisig accounts (BIP-45, BIP-48) is of that format. Nothing here is secret: a
//! description holds fingerprints, derivations and extended public keys, kept as [`Text`], which
//! wipes on drop.

use alloc::vec::Vec;
use core::fmt::Write as _;

use faraday_bip::bitcoin::bip32::{ChildNumber, Xpub};
use faraday_bip::bsms::{self, SignerRecord};
use faraday_bip::coldcard;
use faraday_bip::multisig_config::MAX_KEYS;
use faraday_bip::policy::{PolicyKey, Template, WalletPolicy, Wrapper};
use faraday_bip::slip132::{self, Script};
use faraday_text::{Text, text};

/// The longest `Derivation:` value read: a BIP-32 path at its deepest, `m` and 255 steps of
/// `/2147483647h`. Each key keeps a copy of the derivation in force, so a longer one is refused
/// rather than copied fifteen times.
const MAX_DERIVATION_LEN: usize = 1 + 255 * 12;

/// BIP-341's unspendable internal key, a Taproot multisig's.
const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

/// Why a piece is not read or not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The text is no piece of a description, or a line of it is in no form read here.
    NotAPiece,
    /// A key with no origin: it says neither whose key it is nor at what path.
    NoOrigin,
    /// One piece names this fingerprint twice: it does not say which is the wallet's.
    KeyTwice(Text),
    /// The piece disagrees with what is in hand (the name, the quorum, the format, or a
    /// fingerprint's key or derivation), brings more keys than the quorum names, or adds a key to
    /// a whole description: it is of another wallet.
    OtherWallet,
    /// The key of this fingerprint has a SLIP-132 version of another script than the wallet's
    /// format, or than the purpose of its own path.
    WrongScript(Text),
    /// The piece's keys are of another network than those in hand.
    Networks,
    /// A Coldcard export, whose keys are one per script type, before the format says which, or
    /// with more than one key of that format.
    Ambiguous,
    /// More keys than any wallet read here holds.
    TooManyKeys,
    /// There is no piece.
    NoPieces,
}

/// A multisig wallet's script, as a multisig config's `Format:` names it; `P2TR` is a Taproot
/// multisig's (`tr()` over BIP-341's unspendable key and one `sortedmulti_a`), which Faraday's own
/// sheets write and Coldcard's config has no name for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// `sh(sortedmulti(…))`.
    P2sh,
    /// `sh(wsh(sortedmulti(…)))`, written `P2SH-P2WSH` or `P2WSH-P2SH`.
    P2shP2wsh,
    /// `wsh(sortedmulti(…))`.
    P2wsh,
    /// `tr(NUMS,sortedmulti_a(…))`.
    P2tr,
}

impl Format {
    /// A `Format:` value, any case. `None` for any other.
    #[must_use]
    pub fn read(v: &str) -> Option<Self> {
        Some(match Text::ascii_lowercase(v.trim()).as_str() {
            "p2sh" => Self::P2sh,
            "p2sh-p2wsh" | "p2wsh-p2sh" => Self::P2shP2wsh,
            "p2wsh" => Self::P2wsh,
            "p2tr" => Self::P2tr,
            _ => return None,
        })
    }

    /// The value written in a rebuilt config.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::P2sh => "P2SH",
            Self::P2shP2wsh => "P2SH-P2WSH",
            Self::P2wsh => "P2WSH",
            Self::P2tr => "P2TR",
        }
    }

    /// The script a key's SLIP-132 version or its path's purpose names in this format.
    fn script(self) -> Script {
        match self {
            Self::P2sh => Script::LegacyMultisig,
            Self::P2shP2wsh => Script::NestedMultisig,
            Self::P2wsh => Script::NativeMultisig,
            Self::P2tr => Script::Taproot,
        }
    }
}

/// One key of the wallet: its master's fingerprint, the derivation to it and the extended public
/// key, as the piece wrote them, and the key itself, by which two pieces' keys are compared.
#[derive(Debug, Clone)]
pub struct Key {
    fingerprint: Text,
    derivation: Text,
    xpub: Text,
    key: Xpub,
    named: Option<Script>,
}

impl Key {
    /// A key from its three fields as a piece writes them: the fingerprint (eight hex digits, any
    /// case), the derivation (a path or empty) and the key in BIP-32's or SLIP-132's encoding.
    fn new(fingerprint: &str, derivation: &str, xpub: &str) -> Result<Self, Refusal> {
        if !is_fingerprint(fingerprint)
            || derivation.len() > MAX_DERIVATION_LEN
            || !is_path(derivation)
        {
            return Err(Refusal::NotAPiece);
        }
        let read = slip132::decode(xpub).map_err(|_| Refusal::NotAPiece)?;
        Ok(Self {
            fingerprint: Text::ascii_lowercase(fingerprint),
            derivation: Text::of(derivation),
            xpub: Text::of(xpub.trim()),
            key: read.xpub,
            named: read.named,
        })
    }

    /// A whole description's key, which must carry its origin.
    fn of_policy(k: &PolicyKey) -> Result<Self, Refusal> {
        let (Some(fp), Some(path)) = (k.fingerprint(), k.path()) else {
            return Err(Refusal::NoOrigin);
        };
        let mut derivation = Text::of("m");
        for step in path {
            let _ = match *step {
                ChildNumber::Hardened { index } => write!(derivation, "/{index}h"),
                ChildNumber::Normal { index } => write!(derivation, "/{index}"),
            };
        }
        Ok(Self {
            fingerprint: text!("{fp}"),
            derivation,
            xpub: text!("{}", k.xpub()),
            key: *k.xpub(),
            named: None,
        })
    }

    /// The master's fingerprint, lower case.
    #[must_use]
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    /// The derivation as the first piece to bring the key wrote it; empty where it wrote none.
    #[must_use]
    pub fn derivation(&self) -> &str {
        &self.derivation
    }

    /// The extended public key as the first piece to bring it wrote it.
    #[must_use]
    pub fn xpub(&self) -> &str {
        &self.xpub
    }

    /// Whether `other` is this key: the same fingerprint, key and derivation.
    fn same(&self, other: &Key) -> bool {
        self.fingerprint == other.fingerprint
            && self.key == other.key
            && same_derivation(&self.derivation, &other.derivation)
    }
}

/// A whole description in hand: its text as it arrived, and the form two texts of one wallet
/// compare equal in.
#[derive(Debug, Clone)]
struct Whole {
    text: Text,
    same: Text,
}

/// One piece, as [`read`] or [`Piece::whole`] reads it: what it states.
#[derive(Debug, Clone, Default)]
pub struct Piece {
    name: Option<Text>,
    quorum: Option<(usize, usize)>,
    format: Option<Format>,
    keys: Vec<Key>,
    /// A Coldcard export's text: its key is chosen by the format when the piece joins.
    export: Option<Text>,
    whole: Option<Whole>,
}

impl Piece {
    /// A whole description read by the reader of whole descriptions, `text` as it arrived and
    /// `name` the name it carries. A `sortedmulti` or Taproot `sortedmulti_a` multisig states its
    /// quorum and format, which shares of the same wallet state; any other wallet states that it
    /// has none, so no share joins it.
    ///
    /// # Errors
    ///
    /// [`Refusal::NoOrigin`] for a key with no origin.
    pub fn whole(policy: &WalletPolicy, text: &str, name: Option<&str>) -> Result<Self, Refusal> {
        let keys = policy
            .keys()
            .iter()
            .map(Key::of_policy)
            .collect::<Result<Vec<_>, _>>()?;
        let n = keys.len();
        let (quorum, format) = match policy.template() {
            Template::Multi {
                threshold,
                sorted: true,
                wrapper,
            } => (
                Some((threshold, n)),
                Some(match wrapper {
                    Wrapper::Sh => Format::P2sh,
                    Wrapper::ShWsh => Format::P2shP2wsh,
                    Wrapper::Wsh => Format::P2wsh,
                }),
            ),
            Template::Tree
                if policy.tapscript_sorted()
                    && policy
                        .internal_key()
                        .is_some_and(|k| text!("{k}").as_str() == NUMS) =>
            {
                match policy.tapscript_quorum() {
                    Some(q) => (Some(q), Some(Format::P2tr)),
                    None => (None, None),
                }
            }
            _ => (None, None),
        };
        Ok(Self {
            name: name.map(str::trim).filter(|n| !n.is_empty()).map(Text::of),
            quorum,
            format,
            keys,
            export: None,
            whole: Some(Whole {
                text: Text::of(text),
                same: policy.same_text(),
            }),
        })
    }

    /// The keys the piece brings (none yet for a Coldcard export).
    #[must_use]
    pub fn keys(&self) -> &[Key] {
        &self.keys
    }

    /// The `M of N` the piece states.
    #[must_use]
    pub fn quorum(&self) -> Option<(usize, usize)> {
        self.quorum
    }
}

/// Whether `v` is eight hex digits.
fn is_fingerprint(v: &str) -> bool {
    v.len() == 8 && v.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Whether `v` is a derivation path as Faraday's own sheets write one: empty (a share without a
/// `Derivation:` line has none), `m` or `m/`, or an optional lowercase `m/` followed by 1 to 255
/// steps separated by single `/`. A step is ASCII digits only, with no leading zero unless it is
/// `0`, a value below 2^31 and at most one trailing `'` or `h`. Anything else is refused, so the
/// value is written into the rebuilt wallet as read.
fn is_path(v: &str) -> bool {
    if matches!(v, "" | "m" | "m/") {
        return true;
    }
    let body = v.strip_prefix("m/").unwrap_or(v);
    let steps = body.split('/');
    steps.clone().count() <= 255
        && steps.into_iter().all(|step| {
            let digits = step.strip_suffix(['\'', 'h']).unwrap_or(step);
            !digits.is_empty()
                && digits.bytes().all(|b| b.is_ascii_digit())
                && (digits == "0" || !digits.starts_with('0'))
                && digits.len() <= 10
                && digits.parse::<u64>().is_ok_and(|n| n < 1 << 31)
        })
}

/// A derivation in the one form two of one path compare equal in: `'` written `h`, no `m/`
/// before the steps, and `m/` written `m`. An empty derivation (none written) stays empty: it is
/// not the master's.
fn norm_derivation(d: &str) -> Text {
    let d = d.trim();
    if matches!(d, "m" | "m/") {
        return Text::of("m");
    }
    d.strip_prefix("m/")
        .unwrap_or(d)
        .chars()
        .map(|c| if c == '\'' { 'h' } else { c })
        .collect()
}

/// Whether two derivations are one path.
fn same_derivation(a: &str, b: &str) -> bool {
    norm_derivation(a) == norm_derivation(b)
}

/// A key expression, `[fingerprint/path]xpub` with or without the wallet's `/<0;1>/*` or `/**`
/// after it, the key's version checked against the purpose in the path.
fn key_expression(line: &str) -> Result<Key, Refusal> {
    let t = line.trim();
    let t = t
        .strip_suffix("/<0;1>/*")
        .or_else(|| t.strip_suffix("/**"))
        .unwrap_or(t);
    let Some(rest) = t.strip_prefix('[') else {
        return Err(if slip132::decode(t).is_ok() {
            Refusal::NoOrigin
        } else {
            Refusal::NotAPiece
        });
    };
    let (origin, xpub) = rest.split_once(']').ok_or(Refusal::NotAPiece)?;
    let (fp, path) = origin.split_once('/').unwrap_or((origin, ""));
    match slip132::key_line(t) {
        Some(Ok(_)) => {}
        Some(Err(_)) => return Err(Refusal::WrongScript(Text::ascii_lowercase(fp))),
        None => return Err(Refusal::NotAPiece),
    }
    let derivation = if path.is_empty() {
        Text::of("m")
    } else {
        text!("m/{path}")
    };
    Key::new(fp, &derivation, xpub)
}

/// Reads one piece of a description from text: a multisig config, whole or a share; key lines
/// (`FINGERPRINT: xpub` under the `Derivation:` in force, or key expressions with their origin);
/// a BSMS signer record (round 1), taken only when its signature holds for its key (BIP 129: the
/// coordinator checks it), as the key-file reader takes one; or a Coldcard key export. A whole description is
/// [`Piece::whole`]'s. Comment lines (`#`) and blank lines are skipped, and so is a config line
/// of a field not read here (`Name`, `Policy`, `Format` and `Derivation` are).
///
/// A policy of more than [`MAX_KEYS`] keys or a quorum of none or of more than it has, more key
/// lines than the policy names, a sixteenth key line, an unknown format or a derivation that is
/// not a BIP-32 path is refused, so a long text costs no more than a wallet does.
///
/// # Errors
///
/// [`Refusal`]: what the text is not, or which of its keys is refused.
pub fn read(text: &str) -> Result<Piece, Refusal> {
    let t = text.trim();
    if t.starts_with('{') {
        // A Coldcard export: the key it gives is the format's, chosen when the piece joins.
        if coldcard::cosigner_keys(t).is_empty() {
            return Err(Refusal::NotAPiece);
        }
        return Ok(Piece {
            export: Some(Text::of(t)),
            ..Piece::default()
        });
    }
    if bsms::is_signer_record(t) {
        let record = SignerRecord::parse(t)
            .ok()
            .filter(|r| r.verify().is_ok())
            .ok_or(Refusal::NotAPiece)?;
        return Ok(Piece {
            keys: alloc::vec![Key::of_policy(&record.key)?],
            ..Piece::default()
        });
    }
    let mut piece = Piece::default();
    let mut format = None;
    let mut derivation = Text::default();
    let mut stated = false;
    for line in t.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if piece.keys.len() == MAX_KEYS
            && (line.starts_with('[')
                || line
                    .split_once(':')
                    .is_some_and(|(k, _)| is_fingerprint(k.trim())))
        {
            return Err(Refusal::TooManyKeys);
        }
        if line.starts_with('[') {
            piece.keys.push(key_expression(line)?);
            continue;
        }
        let Some((k, v)) = line.split_once(':') else {
            // A bare key is refused for its missing origin; anything else is no piece.
            return Err(key_expression(line).err().unwrap_or(Refusal::NotAPiece));
        };
        let (k, v) = (k.trim(), v.trim());
        match Text::ascii_lowercase(k).as_str() {
            "name" => {
                piece.name = Some(Text::of(v)).filter(|n| !n.is_empty());
                stated = true;
            }
            "policy" => {
                let (m, n) = v.split_once(" of ").ok_or(Refusal::NotAPiece)?;
                let m: usize = m.trim().parse().map_err(|_| Refusal::NotAPiece)?;
                let n: usize = n.trim().parse().map_err(|_| Refusal::NotAPiece)?;
                if m == 0 || m > n || n > MAX_KEYS {
                    return Err(Refusal::NotAPiece);
                }
                piece.quorum = Some((m, n));
                stated = true;
            }
            "format" => {
                format = Some(Format::read(v).ok_or(Refusal::NotAPiece)?);
                stated = true;
            }
            "derivation" => {
                if v.len() > MAX_DERIVATION_LEN || !is_path(v) {
                    return Err(Refusal::NotAPiece);
                }
                derivation = Text::of(v);
            }
            fp if is_fingerprint(fp) => piece.keys.push(Key::new(fp, &derivation, v)?),
            // Another field of a config: a word or words, never a descriptor's `v:` or `pk(`.
            other
                if other
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'-' | b'_')) => {}
            _ => return Err(Refusal::NotAPiece),
        }
    }
    // A config with a policy and no format is P2SH, as Coldcard's (F263).
    piece.format = format.or(piece.quorum.map(|_| Format::P2sh));
    if let Some((_, n)) = piece.quorum
        && piece.keys.len() > n
    {
        return Err(Refusal::OtherWallet);
    }
    if piece.keys.is_empty() && !stated {
        return Err(Refusal::NotAPiece);
    }
    Ok(piece)
}

/// What the pieces in hand say of one wallet: its name, quorum and format where a piece stated
/// them, the keys in hand, and the whole description when one arrived. Valid at every stage: the
/// wallet card exists from the first piece (`docs/WALLETS.md` §2).
#[derive(Debug, Clone, Default)]
pub struct Pieces {
    name: Option<Text>,
    quorum: Option<(usize, usize)>,
    format: Option<Format>,
    keys: Vec<Key>,
    whole: Option<Whole>,
}

/// Takes what two pieces say of one fact: equal where both say it, the one that says it where
/// one does. A whole description says even what it does not state (that its wallet has no
/// quorum a share could state), so beside it a piece stating one is of another wallet.
fn agree<T: PartialEq + Clone>(
    held: &mut Option<T>,
    held_whole: bool,
    new: Option<T>,
    new_whole: bool,
) -> Result<(), Refusal> {
    match (held.as_ref(), new) {
        (Some(a), Some(b)) if *a != b => Err(Refusal::OtherWallet),
        (None, Some(_)) if held_whole => Err(Refusal::OtherWallet),
        (None, Some(b)) => {
            *held = Some(b);
            Ok(())
        }
        (Some(_), None) if new_whole => Err(Refusal::OtherWallet),
        _ => Ok(()),
    }
}

impl Pieces {
    /// Nothing in hand.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes one more piece. A piece refused leaves what is in hand as it was.
    ///
    /// # Errors
    ///
    /// [`Refusal`] says why the piece is not of this wallet (module doc).
    pub fn add(&mut self, piece: Piece) -> Result<(), Refusal> {
        let mut next = self.clone();
        next.join(piece)?;
        *self = next;
        Ok(())
    }

    fn join(&mut self, mut p: Piece) -> Result<(), Refusal> {
        if let Some(export) = p.export.take() {
            let format = p.format.or(self.format).ok_or(Refusal::Ambiguous)?;
            let mut fits = coldcard::cosigner_keys(&export).into_iter().filter(|k| {
                let path = k.split_once(']').map_or("", |(o, _)| o);
                let path = path.split_once('/').map_or("", |(_, p)| p);
                // A multisig cosigner's account only (BIP-45, BIP-48): a single-key account of
                // the same script (BIP-86 beside a Taproot multisig) is no cosigner's key.
                let purpose = path.split('/').next().unwrap_or("");
                matches!(purpose.trim_end_matches(['h', '\'']), "45" | "48")
                    && Script::of_path(path) == Some(format.script())
            });
            let key = fits.next().ok_or(Refusal::NotAPiece)?;
            if fits.next().is_some() {
                return Err(Refusal::Ambiguous);
            }
            p.keys.push(key_expression(&key)?);
        }
        let new_whole = p.whole.is_some();
        if !new_whole {
            for (i, k) in p.keys.iter().enumerate() {
                if p.keys[..i].iter().any(|x| x.fingerprint == k.fingerprint) {
                    return Err(Refusal::KeyTwice(k.fingerprint.clone()));
                }
            }
        }
        let held_whole = self.whole.is_some();
        if let (Some(a), Some(b)) = (&self.whole, &p.whole)
            && a.same != b.same
        {
            return Err(Refusal::OtherWallet);
        }
        match (&self.name, &p.name) {
            (Some(a), Some(b)) if a.trim() != b.trim() => return Err(Refusal::OtherWallet),
            (None, Some(_)) => self.name = p.name.clone(),
            _ => {}
        }
        agree(&mut self.quorum, held_whole, p.quorum, new_whole)?;
        agree(&mut self.format, held_whole, p.format, new_whole)?;
        if new_whole && !held_whole {
            // Every key in hand must be one of the description's.
            if !self.keys.iter().all(|k| p.keys.iter().any(|w| w.same(k))) {
                return Err(Refusal::OtherWallet);
            }
            self.keys = core::mem::take(&mut p.keys);
            self.whole = p.whole.take();
        } else {
            for k in p.keys {
                let mut same_fp = self.keys.iter().filter(|x| x.fingerprint == k.fingerprint);
                if same_fp.clone().any(|x| x.same(&k)) {
                    continue;
                }
                if same_fp.next().is_some() || held_whole {
                    return Err(Refusal::OtherWallet);
                }
                self.keys.push(k);
            }
        }
        if let Some((_, n)) = self.quorum
            && self.keys.len() > n
        {
            return Err(Refusal::OtherWallet);
        }
        if !held_whole && !new_whole && self.keys.len() > MAX_KEYS {
            return Err(Refusal::TooManyKeys);
        }
        if let Some(first) = self.keys.first()
            && self.keys.iter().any(|k| k.key.network != first.key.network)
        {
            return Err(Refusal::Networks);
        }
        if let Some(format) = self.format
            && let Some(k) = self
                .keys
                .iter()
                .find(|k| !slip132::agrees(k.named, format.script()))
        {
            return Err(Refusal::WrongScript(k.fingerprint.clone()));
        }
        Ok(())
    }

    /// The name a piece carries, as written: untrusted.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The `M of N` a piece stated; `None` while no piece has.
    #[must_use]
    pub fn quorum(&self) -> Option<(usize, usize)> {
        self.quorum
    }

    /// The format a piece stated; `None` while no piece has.
    #[must_use]
    pub fn format(&self) -> Option<Format> {
        self.format
    }

    /// The keys in hand, in the order they arrived.
    #[must_use]
    pub fn keys(&self) -> &[Key] {
        &self.keys
    }

    /// The keys still missing, once the quorum is known.
    #[must_use]
    pub fn missing(&self) -> Option<usize> {
        self.quorum.map(|(_, n)| n.saturating_sub(self.keys.len()))
    }

    /// The wallet, once the pieces say all of it: a whole description as it arrived; or, once
    /// every key of a stated quorum and format is in hand, the multisig config rebuilt from the
    /// pieces (a Taproot multisig's descriptor, which Coldcard's config has no format for). Each
    /// key is written as the first piece to bring it wrote it. `None` before.
    #[must_use]
    pub fn whole(&self) -> Option<Text> {
        if let Some(w) = &self.whole {
            return Some(w.text.clone());
        }
        let (m, n) = self.quorum?;
        let format = self.format?;
        if self.keys.len() != n {
            return None;
        }
        let size: usize = self
            .keys
            .iter()
            .map(|k| k.fingerprint.len() + k.derivation.len() + k.xpub.len() + 24)
            .sum();
        if format == Format::P2tr {
            let mut out = Text::with_room(size + NUMS.len() + 48);
            let _ = write!(out, "tr({NUMS},sortedmulti_a({m},");
            for (i, k) in self.keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                let path = norm_derivation(&k.derivation);
                if path.is_empty() || path == "m" {
                    let _ = write!(out, "[{}]{}/<0;1>/*", &*k.fingerprint, &*k.xpub);
                } else {
                    let _ = write!(out, "[{}/{}]{}/<0;1>/*", &*k.fingerprint, &*path, &*k.xpub);
                }
            }
            out.push_str("))");
            return Some(out);
        }
        let mut out = Text::with_room(size + self.name.as_ref().map_or(0, |n| n.len() + 8) + 128);
        out.push_str("# Multisig config rebuilt by Faraday from its pieces\n");
        if let Some(name) = &self.name {
            let _ = writeln!(out, "Name: {}", &**name);
        }
        let _ = write!(out, "Policy: {m} of {n}\nFormat: {}\n", format.as_str());
        for k in &self.keys {
            let _ = write!(
                out,
                "\nDerivation: {}\n{}: {}\n",
                &*k.derivation, &*k.fingerprint, &*k.xpub
            );
        }
        Some(out)
    }
}
