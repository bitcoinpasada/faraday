//! The cosigner offered, as a move carries it (05 §7.4, 03 A36): the draft's shape and slots,
//! the slot that asked and the key it was offered, and the step. Lines of tab-separated fields;
//! an entry that does not read whole is none, so a part of the person's work never comes back as
//! if it were all of it.

use faraday_kernel::{CarryName, CarryValue, Public};
use faraday_port::bytes::Bytes;
use faraday_text::{Text, text};

use crate::draft::{Draft, Source};
use crate::kind::{LEAST_KEYS, MOST_ACCOUNT, MOST_KEYS, NewKind};
use crate::steps::Step;

/// What a move carries of Make a new wallet: put only in the build that answered `Moves`.
pub const COSIGNER: CarryName = CarryName::new("create.cosigner", false, true);

/// The first line of the entry: what it is and its version.
const VERSION: &str = "cosigner\t1";

/// A multisig's draft when its cosigner's key moved the session: public values only.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct Offered {
    kind: NewKind,
    m: usize,
    n: usize,
    account: u32,
    bip87: bool,
    /// Each slot: none, left for later or a cosigner's key. A key held here is none: the session
    /// that moved held no key.
    slots: Vec<Source>,
    /// The step the flow was on.
    pub(crate) at: Step,
    /// The slot that asked.
    pub(crate) slot: u8,
    /// The key it was offered.
    pub(crate) key: Text,
}

impl Offered {
    /// What the draft and the offered key are, kept for the carry.
    pub(crate) fn of(draft: &Draft, at: Step, slot: u8, key: Text) -> Offered {
        let slots = draft
            .slots
            .iter()
            .map(|s| match s {
                Source::Cosigner(k) => Source::Cosigner(k.clone()),
                Source::Later => Source::Later,
                Source::Empty | Source::Here(_) => Source::Empty,
            })
            .collect();
        Offered {
            kind: draft.kind,
            m: draft.m,
            n: draft.n,
            account: draft.account,
            bip87: draft.bip87,
            slots,
            at,
            slot,
            key,
        }
    }

    /// The draft this entry is: the kind chosen, its quorum, account, path and slots.
    pub(crate) fn draft(&self) -> Draft {
        let mut draft = Draft::new();
        draft.kind = self.kind;
        draft.unchosen = false;
        draft.m = self.m;
        draft.n = self.n;
        draft.account = self.account;
        // The vault question was answered before a key was offered; nothing is open after the move.
        draft.vault = faraday_present::vault_first::VaultFirst::without();
        draft.bip87 = self.bip87;
        draft.slots = self
            .slots
            .iter()
            .map(|s| match s {
                Source::Cosigner(k) => Source::Cosigner(k.clone()),
                Source::Later => Source::Later,
                Source::Empty | Source::Here(_) => Source::Empty,
            })
            .collect();
        draft
    }
}

/// A step's letter in the entry.
fn step_code(step: Step) -> &'static str {
    match step {
        Step::Vault => "vault",
        Step::Kind => "kind",
        Step::Quorum => "quorum",
        Step::BackupForm => "backup",
        Step::Keys => "keys",
        Step::Check => "check",
    }
}

fn step_of(code: &str) -> Option<Step> {
    Some(match code {
        "quorum" => Step::Quorum,
        "keys" => Step::Keys,
        // A cosigner's key is taken only while a multisig's keys are picked.
        _ => return None,
    })
}

/// A key as a field: none with a tab or a line break, which no account key has.
fn field(key: &str) -> Option<&str> {
    (!key.is_empty() && !key.contains(['\t', '\n', '\r'])).then_some(key)
}

fn flag(s: &str) -> Option<bool> {
    match s {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    }
}

impl CarryValue for Offered {
    fn encode(&self) -> Bytes {
        let mut out = Text::of(VERSION);
        out.push_str(&text!("\nkind\t{}", self.kind.code()));
        out.push_str(&text!("\nquorum\t{}\t{}", self.m, self.n));
        out.push_str(&text!(
            "\naccount\t{}\t{}",
            self.account,
            u8::from(self.bip87)
        ));
        out.push_str(&text!("\nstep\t{}", step_code(self.at)));
        // A key that would not read back is not written: the entry then does not read, and the
        // person offers the key again.
        out.push_str(&text!(
            "\nasked\t{}\t{}",
            self.slot,
            field(&self.key).unwrap_or("")
        ));
        for slot in &self.slots {
            match slot {
                Source::Cosigner(k) => {
                    out.push_str(&text!("\nslot\tkey\t{}", field(k).unwrap_or("")));
                }
                Source::Later => out.push_str("\nslot\tlater"),
                Source::Empty | Source::Here(_) => out.push_str("\nslot\tnone"),
            }
        }
        out.push_str("\n");
        Bytes::new(out.as_bytes().to_vec())
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let text = core::str::from_utf8(bytes).ok()?;
        let mut lines = text.lines();
        if lines.next()? != VERSION {
            return None;
        }
        let (mut kind, mut quorum, mut account, mut at, mut asked) = (None, None, None, None, None);
        let mut slots = Vec::new();
        for line in lines {
            let f: Vec<&str> = line.split('\t').collect();
            match f[..] {
                ["kind", code] => kind = NewKind::from_code(code.parse().ok()?),
                ["quorum", m, n] => quorum = Some((m.parse().ok()?, n.parse().ok()?)),
                ["account", a, b] => account = Some((a.parse().ok()?, flag(b)?)),
                ["step", s] => at = step_of(s),
                ["asked", slot, key] => asked = Some((slot.parse().ok()?, Text::of(field(key)?))),
                ["slot", "none"] => slots.push(Source::Empty),
                ["slot", "later"] => slots.push(Source::Later),
                ["slot", "key", key] => slots.push(Source::Cosigner(Text::of(field(key)?))),
                _ => return None,
            }
        }
        let (kind, (m, n), (account, bip87), at, (slot, key)) =
            (kind?, quorum?, account?, at?, asked?);
        let n_fits = (LEAST_KEYS..=MOST_KEYS).contains(&n) && slots.len() == n;
        let m_fits = (1..=n).contains(&m) && (!kind.all_sign() || m == n);
        let fits = kind.multi()
            && n_fits
            && m_fits
            && account <= MOST_ACCOUNT
            && (!bip87 || kind.has_bip87())
            && usize::from(slot) < n;
        fits.then_some(Offered {
            kind,
            m,
            n,
            account,
            bip87,
            slots,
            at,
            slot,
            key,
        })
    }
}
