//! The Result card's words, worked out from the wallet read (`main`'s `tool.rs` `shown`).

use faraday_core_wallet::{Fault, Passphrase, Wallet};
use faraday_port::Text;
use faraday_strings::EN;
use faraday_text::text;

use crate::Verdict;

/// The most failed records, and kept descriptors, the Result lists.
pub(crate) const MAX_LINES: usize = 12;

/// One refusal of the reader, as one plain line.
fn fault_text(f: Fault) -> &'static str {
    match f {
        Fault::Layout => EN.core_wallet_fault_layout,
        Fault::UnknownFlags => EN.core_wallet_fault_flags,
        Fault::Descriptor => EN.core_wallet_fault_descriptor,
        Fault::Checksum => EN.core_wallet_fault_checksum,
        Fault::Id => EN.core_wallet_fault_id,
        Fault::Range => EN.core_wallet_fault_range,
        Fault::KeyNetwork => EN.core_wallet_fault_key_network,
        Fault::NotHeld => EN.core_wallet_fault_not_held,
        Fault::Repeated => EN.core_wallet_fault_repeated,
        Fault::KeyMalformed => EN.core_wallet_fault_key_malformed,
        Fault::KeyHash => EN.core_wallet_fault_key_hash,
        Fault::KeyPublic => EN.core_wallet_fault_key_public,
        Fault::NoMasterKey => EN.core_wallet_fault_no_master,
        Fault::ManyMasterKeys => EN.core_wallet_fault_many_master,
        Fault::PlainKeyEncrypted => EN.core_wallet_fault_plain_key,
        Fault::MasterMethod => EN.core_wallet_fault_master_method,
        Fault::MasterRounds => EN.core_wallet_fault_master_rounds,
        Fault::CacheMissing => EN.core_wallet_fault_cache_missing,
        Fault::CacheKey => EN.core_wallet_fault_cache_key,
        Fault::CacheUnchecked => EN.core_wallet_fault_cache_unchecked,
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
pub(crate) fn verdict_line(v: Verdict) -> &'static str {
    match v {
        Verdict::Whole => EN.core_wallet_whole,
        Verdict::NotWhole => EN.core_wallet_not_whole,
        Verdict::WrongPassphrase => EN.core_wallet_wrong_passphrase,
    }
}

/// Label and value, one pair each.
pub(crate) fn facts(w: &Wallet) -> Vec<(Text, Text)> {
    let mut facts = vec![(
        Text::of(EN.core_wallet_network),
        Text::of(faraday_strings::network_name(w.network)),
    )];
    if let Some(v) = w.version {
        facts.push((Text::of(EN.core_wallet_version), version_text(v)));
    }
    facts.push((
        Text::of(EN.core_wallet_encryption),
        match w.master_keys.first() {
            Some(m) => Text::fill(EN.core_wallet_encrypted, &[&Text::num(u64::from(m.rounds))]),
            None => Text::of(EN.core_wallet_not_encrypted),
        },
    ));
    facts.push((
        Text::of(EN.core_wallet_keys),
        match w.passphrase {
            Passphrase::NotNeeded | Passphrase::Opened => Text::fill(
                EN.core_wallet_keys_checked,
                &[&Text::num(w.keys_passed as u64)],
            ),
            Passphrase::NotGiven => Text::fill(
                EN.core_wallet_keys_not_checked,
                &[&Text::num(w.keys_unchecked as u64)],
            ),
            Passphrase::Wrong => Text::fill(
                EN.core_wallet_keys_not_opened,
                &[&Text::num(w.keys_unchecked as u64)],
            ),
        },
    ));
    facts.push((
        Text::of(EN.core_wallet_labels),
        Text::of(&Text::num(w.labels.len() as u64)),
    ));
    facts.push((
        Text::of(EN.core_wallet_transactions),
        Text::of(&Text::num(w.tx_count as u64)),
    ));
    if !w.unread.is_empty() {
        facts.push((Text::of(EN.core_wallet_not_read), counted(&w.unread)));
    }
    if !w.unknown.is_empty() || w.unknown_more > 0 {
        let mut line = counted(&w.unknown);
        if w.unknown_more > 0 {
            if !line.is_empty() {
                line.push_str(", ");
            }
            line.push_str(&Text::fill(
                EN.core_wallet_unknown_more,
                &[&Text::num(w.unknown_more as u64)],
            ));
        }
        facts.push((Text::of(EN.core_wallet_unknown), line));
    }
    facts
}

/// The failed records, up to [`MAX_LINES`], then a line saying how many more.
pub(crate) fn failed_lines(w: &Wallet) -> Vec<Text> {
    let mut lines: Vec<Text> = w
        .failures
        .iter()
        .take(MAX_LINES)
        .map(|f| Text::fill(EN.core_wallet_failed, &[&f.record, fault_text(f.fault)]))
        .collect();
    let failed_more = (w.failures.len() + w.failures_more).saturating_sub(MAX_LINES);
    if failed_more > 0 {
        lines.push(Text::fill(
            EN.core_wallet_failed_more,
            &[&Text::num(failed_more as u64)],
        ));
    }
    lines
}

/// The label of the kept `combo()` descriptors, then each one's text and a line for those past
/// [`MAX_LINES`]; nothing when there are none.
pub(crate) fn kept_lines(w: &Wallet) -> Vec<Text> {
    if w.kept.is_empty() {
        return Vec::new();
    }
    let mut out = vec![Text::fill(
        EN.core_wallet_kept,
        &[&Text::num(w.kept.len() as u64)],
    )];
    out.extend(w.kept.iter().take(MAX_LINES).map(|k| k.text.duplicate()));
    if w.kept.len() > MAX_LINES {
        out.push(Text::fill(
            EN.core_wallet_kept_more,
            &[&Text::num((w.kept.len() - MAX_LINES) as u64)],
        ));
    }
    out
}

/// Each descriptor as text, with its active marks and range.
pub(crate) fn descriptors(w: &Wallet) -> Vec<(Text, Vec<Text>)> {
    w.descriptors
        .iter()
        .map(|d| {
            let mut notes = Vec::new();
            for a in w.active.iter().filter(|a| a.id == d.id) {
                notes.push(Text::of(if a.internal {
                    EN.core_wallet_active_change
                } else {
                    EN.core_wallet_active_receive
                }));
            }
            if let Some((first, last)) = d.range {
                notes.push(Text::fill(
                    EN.core_wallet_range,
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

/// What Take says for a file that is not whole: the first failed record's line, else the
/// verdict's.
pub(crate) fn first_line(w: &Wallet, verdict: Option<Verdict>) -> Text {
    failed_lines(w).into_iter().next().unwrap_or_else(|| {
        Text::of(match verdict {
            Some(Verdict::WrongPassphrase) => EN.core_wallet_wrong_passphrase,
            Some(Verdict::Whole | Verdict::NotWhole) | None => EN.core_wallet_not_whole,
        })
    })
}
