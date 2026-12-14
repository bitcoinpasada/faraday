//! Check a multisig setup's Result, worked out once when the setup is read: the confirmation
//! sheet's rows, whether a checksum was given, the Quorum and Ways to spend of a script that
//! states no plain quorum, and the first receive address. Nothing here is a secret.

use faraday_bip::keys::Network;
use faraday_bip::policy::{Template, WalletPolicy};
use faraday_bip::spend::{Lock, SpendPath};
use faraday_kernel::Ctx;
use faraday_present::confirm::ConfirmRows;
use faraday_strings::EN;
use faraday_text::Text;

/// A setup read on the Setup card.
#[derive(Debug)]
pub(crate) struct Read {
    /// The wallet it reads as.
    pub(crate) policy: WalletPolicy,
    /// A descriptor checksum was given with it (and held: one that fails is refused).
    pub(crate) given: bool,
    /// The checksum of the descriptor as it came, where it came as a descriptor.
    pub(crate) checksum: Option<Text>,
    /// The text is a BIP 129 record, whose first address the reader checked against it.
    pub(crate) record: bool,
}

/// What the Result shows of the setup.
pub(crate) struct Worked {
    /// The sheet's rows: each key, what a key loaded here says of it, the checksum.
    pub(crate) rows: ConfirmRows,
    /// A checksum was given and held: "holds", else "worked out here, none given".
    pub(crate) given: bool,
    /// `(fewest seeds of any way to spend, seeds)` where the script states no plain quorum.
    pub(crate) quorum: Option<(usize, usize)>,
    /// The ways to spend, one line each, where the script states no plain quorum: empty where
    /// it has more than are listed.
    pub(crate) ways: Option<Vec<Text>>,
    /// Address 0 of the receive chain.
    pub(crate) first: Option<Text>,
    /// The setup is a BIP 129 record, which states that address.
    pub(crate) record: bool,
}

impl Worked {
    /// Costs what [`ConfirmRows::of`] costs, the spend paths of the script and one address. The
    /// Result of `read`, on `network`.
    pub(crate) fn of(cx: &Ctx<'_>, read: &Read, network: Network) -> Worked {
        let policy = &read.policy;
        let plain = policy.quorum().is_some()
            || policy.tapscript_quorum().is_some()
            || !matches!(
                policy.template(),
                Template::Tree | Template::Miniscript { .. }
            );
        let quorum = (!plain).then(|| {
            let n = faraday_kernel::session::seeds_of(policy).len();
            (faraday_kernel::session::seeds_needed(policy), n)
        });
        let ways = (!plain).then(|| policy.spend_paths().iter().map(way_line).collect());
        Worked {
            rows: match &read.checksum {
                Some(c) => ConfirmRows::of(cx, policy).with_checksum(c.clone()),
                None => ConfirmRows::of(cx, policy),
            },
            given: read.given,
            quorum,
            ways,
            first: policy
                .address_at(cx.compute, network, false, 0)
                .ok()
                .map(|a| Text::formatted(format_args!("{a}"))),
            record: read.record,
        }
    }
}

/// One way to spend as the wallet card's Spend paths read it: "Key 1 and key 2 · any time",
/// "Key 3 · 52,560 blocks after each coin arrives · about 365 days".
fn way_line(p: &SpendPath) -> Text {
    let keys = keys_line(&p.keys);
    if p.locks.is_empty() {
        return Text::fill(EN.mscheck_way_any_time, &[&keys]);
    }
    let mut waits = Text::default();
    for (i, lock) in p.locks.iter().enumerate() {
        if i > 0 {
            waits.push_str(", ");
        }
        waits.push_str(wait_line(*lock).as_str());
    }
    if keys.is_empty() {
        return waits;
    }
    Text::fill(EN.mscheck_way_wait, &[&keys, &waits])
}

/// The keys of a way by their numbers: "Key 1", "Key 1 and key 2", "Key 1, key 2 and key 3".
fn keys_line(keys: &[usize]) -> Text {
    let named: Vec<Text> = keys
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let t = Text::fill(EN.mscheck_key, &[&Text::num(*k as u64 + 1)]);
            if i == 0 { t } else { lower_first(&t) }
        })
        .collect();
    let Some((last, rest)) = named.split_last() else {
        return Text::default();
    };
    if rest.is_empty() {
        return last.clone();
    }
    let mut head = Text::default();
    for (i, t) in rest.iter().enumerate() {
        if i > 0 {
            head.push_str(", ");
        }
        head.push_str(t.as_str());
    }
    Text::fill(EN.mscheck_keys_and, &[&head, last])
}

/// `t` with its first letter in lower case: "key 2" after "Key 1 and".
fn lower_first(t: &Text) -> Text {
    let mut out = Text::default();
    for (i, ch) in t.as_str().chars().enumerate() {
        out.push(if i == 0 { ch.to_ascii_lowercase() } else { ch });
    }
    out
}

/// A lock's wait in words.
fn wait_line(lock: Lock) -> Text {
    match lock {
        Lock::Blocks(n) => Text::fill(
            EN.mscheck_wait_blocks,
            &[
                &faraday_organisms::thousands(u64::from(n)),
                &Text::num((u64::from(n) + 72) / 144),
            ],
        ),
        Lock::Intervals(n) => Text::fill(
            EN.mscheck_wait_seconds,
            &[&faraday_organisms::thousands(u64::from(n) * 512)],
        ),
        Lock::Height(h) => Text::fill(EN.mscheck_wait_height, &[&Text::num(u64::from(h))]),
        Lock::Time(t) => Text::fill(EN.mscheck_wait_time, &[&Text::num(u64::from(t))]),
        Lock::Preimage => Text::of(EN.mscheck_wait_preimage),
    }
}
