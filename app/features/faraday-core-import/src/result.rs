//! The Result card's words, worked out from the wallet read (`main`'s `tool.rs` `shown`).

use faraday_core_wallet::{Fault, Passphrase, Wallet};
use faraday_kernel::Public;
use faraday_port::Text;
use faraday_strings::Strings;
use faraday_text::text;

use crate::Verdict;

/// The most failed records, and kept descriptors, the Result lists.
pub(crate) const MAX_LINES: usize = 12;

/// What failed in a record, as the reader names it: its own `Fault`, which no message may
/// carry, kept here for the refusal that names the first failure.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Faulted {
    /// The record has the wrong layout.
    Layout,
    /// The record sets flags this reader does not know.
    UnknownFlags,
    /// The descriptor does not read.
    Descriptor,
    /// A checksum does not match.
    Checksum,
    /// The wallet id does not match.
    Id,
    /// A value is out of range.
    Range,
    /// A key is of another network.
    KeyNetwork,
    /// A key is not held in the session.
    NotHeld,
    /// A key appears twice.
    Repeated,
    /// A key in the wallet file cannot be parsed.
    KeyMalformed,
    /// A key's hash does not match.
    KeyHash,
    /// A key's public part does not match.
    KeyPublic,
    /// The record has no master key.
    NoMasterKey,
    /// The record has several master keys.
    ManyMasterKeys,
    /// A key that should be plain is encrypted.
    PlainKeyEncrypted,
    /// The master key's method is not known.
    MasterMethod,
    /// The master key's rounds are out of range.
    MasterRounds,
    /// The cache entry is missing.
    CacheMissing,
    /// The cache entry's key does not match.
    CacheKey,
    /// The cache entry is not checked.
    CacheUnchecked,
}

impl From<Fault> for Faulted {
    fn from(f: Fault) -> Self {
        match f {
            Fault::Layout => Faulted::Layout,
            Fault::UnknownFlags => Faulted::UnknownFlags,
            Fault::Descriptor => Faulted::Descriptor,
            Fault::Checksum => Faulted::Checksum,
            Fault::Id => Faulted::Id,
            Fault::Range => Faulted::Range,
            Fault::KeyNetwork => Faulted::KeyNetwork,
            Fault::NotHeld => Faulted::NotHeld,
            Fault::Repeated => Faulted::Repeated,
            Fault::KeyMalformed => Faulted::KeyMalformed,
            Fault::KeyHash => Faulted::KeyHash,
            Fault::KeyPublic => Faulted::KeyPublic,
            Fault::NoMasterKey => Faulted::NoMasterKey,
            Fault::ManyMasterKeys => Faulted::ManyMasterKeys,
            Fault::PlainKeyEncrypted => Faulted::PlainKeyEncrypted,
            Fault::MasterMethod => Faulted::MasterMethod,
            Fault::MasterRounds => Faulted::MasterRounds,
            Fault::CacheMissing => Faulted::CacheMissing,
            Fault::CacheKey => Faulted::CacheKey,
            Fault::CacheUnchecked => Faulted::CacheUnchecked,
        }
    }
}

/// One refusal of the reader, as one plain line.
fn fault_text(s: &'static Strings, f: Faulted) -> &'static str {
    match f {
        Faulted::Layout => s.core_wallet_fault_layout,
        Faulted::UnknownFlags => s.core_wallet_fault_flags,
        Faulted::Descriptor => s.core_wallet_fault_descriptor,
        Faulted::Checksum => s.core_wallet_fault_checksum,
        Faulted::Id => s.core_wallet_fault_id,
        Faulted::Range => s.core_wallet_fault_range,
        Faulted::KeyNetwork => s.core_wallet_fault_key_network,
        Faulted::NotHeld => s.core_wallet_fault_not_held,
        Faulted::Repeated => s.core_wallet_fault_repeated,
        Faulted::KeyMalformed => s.core_wallet_fault_key_malformed,
        Faulted::KeyHash => s.core_wallet_fault_key_hash,
        Faulted::KeyPublic => s.core_wallet_fault_key_public,
        Faulted::NoMasterKey => s.core_wallet_fault_no_master,
        Faulted::ManyMasterKeys => s.core_wallet_fault_many_master,
        Faulted::PlainKeyEncrypted => s.core_wallet_fault_plain_key,
        Faulted::MasterMethod => s.core_wallet_fault_master_method,
        Faulted::MasterRounds => s.core_wallet_fault_master_rounds,
        Faulted::CacheMissing => s.core_wallet_fault_cache_missing,
        Faulted::CacheKey => s.core_wallet_fault_cache_key,
        Faulted::CacheUnchecked => s.core_wallet_fault_cache_unchecked,
    }
}

/// Bitcoin Core's client version number as `27.0.0`.
fn version_text(v: u32) -> Text {
    text!("{}.{}.{}", v / 10_000, v / 100 % 100, v % 100)
}

/// `name (count)` for each, joined.
fn counted(list: &[(Text, usize)]) -> Text {
    let mut out = Text::new();
    for (i, (n, k)) in list.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&text!("{} ({k})", n.as_str()));
    }
    out
}

/// The verdict's line.
pub(crate) fn verdict_line(s: &'static Strings, v: Verdict) -> &'static str {
    match v {
        Verdict::Whole => s.core_wallet_whole,
        Verdict::NotWhole => s.core_wallet_not_whole,
        Verdict::WrongPassphrase => s.core_wallet_wrong_passphrase,
    }
}

/// Label and value, one pair each.
pub(crate) fn facts(s: &'static Strings, w: &Wallet) -> Vec<(Text, Text)> {
    let mut facts = vec![(
        Text::of(s.core_wallet_network),
        Text::of(faraday_strings::network_name(w.network)),
    )];
    if let Some(v) = w.version {
        facts.push((Text::of(s.core_wallet_version), version_text(v)));
    }
    facts.push((
        Text::of(s.core_wallet_encryption),
        match w.master_keys.first() {
            Some(m) => Text::fill(s.core_wallet_encrypted, &[&Text::num(u64::from(m.rounds))]),
            None => Text::of(s.core_wallet_not_encrypted),
        },
    ));
    facts.push((
        Text::of(s.core_wallet_keys),
        match w.passphrase {
            Passphrase::NotNeeded | Passphrase::Opened => Text::fill(
                s.core_wallet_keys_checked,
                &[&Text::num(w.keys_passed as u64)],
            ),
            Passphrase::NotGiven => Text::fill(
                s.core_wallet_keys_not_checked,
                &[&Text::num(w.keys_unchecked as u64)],
            ),
            Passphrase::Wrong => Text::fill(
                s.core_wallet_keys_not_opened,
                &[&Text::num(w.keys_unchecked as u64)],
            ),
        },
    ));
    facts.push((
        Text::of(s.core_wallet_labels),
        Text::of(&Text::num(w.labels.len() as u64)),
    ));
    facts.push((
        Text::of(s.core_wallet_transactions),
        Text::of(&Text::num(w.tx_count as u64)),
    ));
    if !w.unread.is_empty() {
        facts.push((Text::of(s.core_wallet_not_read), counted(&w.unread)));
    }
    if !w.unknown.is_empty() || w.unknown_more > 0 {
        let mut line = counted(&w.unknown);
        if w.unknown_more > 0 {
            if !line.is_empty() {
                line.push_str(", ");
            }
            line.push_str(&Text::fill(
                s.core_wallet_unknown_more,
                &[&Text::num(w.unknown_more as u64)],
            ));
        }
        facts.push((Text::of(s.core_wallet_unknown), line));
    }
    facts
}

/// One failed record's line.
pub(crate) fn failed_line(s: &'static Strings, record: &Text, fault: Faulted) -> Text {
    Text::fill(s.core_wallet_failed, &[record, fault_text(s, fault)])
}

/// The failed records, up to [`MAX_LINES`], then a line saying how many more.
pub(crate) fn failed_lines(s: &'static Strings, w: &Wallet) -> Vec<Text> {
    let mut lines: Vec<Text> = w
        .failures
        .iter()
        .take(MAX_LINES)
        .map(|f| failed_line(s, &f.record, f.fault.into()))
        .collect();
    let failed_more = (w.failures.len() + w.failures_more).saturating_sub(MAX_LINES);
    if failed_more > 0 {
        lines.push(Text::fill(
            s.core_wallet_failed_more,
            &[&Text::num(failed_more as u64)],
        ));
    }
    lines
}

/// The label of the kept `combo()` descriptors, then each one's text and a line for those past
/// [`MAX_LINES`]; nothing when there are none.
pub(crate) fn kept_lines(s: &'static Strings, w: &Wallet) -> Vec<Text> {
    if w.kept.is_empty() {
        return Vec::new();
    }
    let mut out = vec![Text::fill(
        s.core_wallet_kept,
        &[&Text::num(w.kept.len() as u64)],
    )];
    out.extend(w.kept.iter().take(MAX_LINES).map(|k| k.text.duplicate()));
    if w.kept.len() > MAX_LINES {
        out.push(Text::fill(
            s.core_wallet_kept_more,
            &[&Text::num((w.kept.len() - MAX_LINES) as u64)],
        ));
    }
    out
}

/// Each descriptor as text, with its active marks and range.
pub(crate) fn descriptors(s: &'static Strings, w: &Wallet) -> Vec<(Text, Vec<Text>)> {
    w.descriptors
        .iter()
        .map(|d| {
            let mut notes = Vec::new();
            for a in w.active.iter().filter(|a| a.id == d.id) {
                notes.push(Text::of(if a.internal {
                    s.core_wallet_active_change
                } else {
                    s.core_wallet_active_receive
                }));
            }
            if let Some((first, last)) = d.range {
                notes.push(Text::fill(
                    s.core_wallet_range,
                    &[
                        &Text::int(i64::from(first)),
                        &Text::int(i64::from(last)),
                        &Text::int(i64::from(d.next_index)),
                    ],
                ));
            }
            (d.listed.duplicate(), notes)
        })
        .collect()
}
