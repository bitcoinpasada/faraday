//! The keys that wait for their backup, kept apart from the flows (`main`'s `backup-gate`): a flow
//! that does not read must not lift the hold of the key it made. One line each: the kind, the
//! key's id (a GPG fingerprint, a Secure Boot owner field, a wallet checksum), its name, a
//! wallet's held fingerprints and its id. Public values only. The keys the session holds by
//! identity are the session's own entry (`session.held-keys`); this entry keeps what the flows
//! knew of them, so a key page or a wallet card can still say its backup is not written.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::{CarryName, CarryValue, Public};
use faraday_port::bytes::Bytes;
use faraday_text::{Text, text};

use crate::flow::BackupFlow;
use crate::kept::clean;
use crate::kind::Kind;

/// The entry: written first, at every lock that does not change the mode (as `main` kept nothing
/// at one that does), read once by `start`.
pub const HOLDS: CarryName = CarryName::new("backup_flow.holds", true, false);

/// The most holds one entry carries: far beyond the keys a session makes.
const MAX_HOLDS: usize = 1024;

/// One key that waits for its backup.
#[derive(Public, PartialEq, Eq)]
pub struct Hold {
    /// What the flow makes.
    pub(crate) kind: Kind,
    /// What the key is known by.
    pub(crate) id: Text,
    /// Its name.
    pub(crate) name: Text,
    /// A wallet's keys, by fingerprint as text, that spend nothing until the last stick is
    /// written.
    pub(crate) held: Vec<Text>,
    /// A wallet's id, as hex; empty for the others.
    pub(crate) wallet: Text,
}

/// The holds as the carry holds them.
#[derive(Public)]
pub struct Holds(pub(crate) Vec<Hold>);

impl Hold {
    /// The hold of a flow whose key waits for its backup.
    pub(crate) fn of(f: &BackupFlow) -> Option<Hold> {
        if !f.waiting() {
            return None;
        }
        let s = f.subject.as_ref()?;
        Some(Hold {
            kind: f.kind,
            id: s.id.clone(),
            name: s.name.clone(),
            held: f.wallet.as_ref().map_or_else(Vec::new, |w| w.held.clone()),
            wallet: f
                .wallet
                .as_ref()
                .and_then(|w| w.id.clone())
                .unwrap_or_default(),
        })
    }

    /// Whether this hold is the key of `f`.
    pub(crate) fn is_of(&self, f: &BackupFlow) -> bool {
        f.kind == self.kind && f.subject.as_ref().is_some_and(|s| s.id == self.id)
    }
}

impl CarryValue for Holds {
    fn encode(&self) -> Bytes {
        let mut out = Text::new();
        for h in self.0.iter().take(MAX_HOLDS) {
            let held: Vec<Text> = h.held.iter().map(|x| clean(x)).collect();
            out.push_str(&text!(
                "{}\t{}\t{}\t{}\t{}\n",
                h.kind.code(),
                &*clean(&h.id),
                &*clean(&h.name),
                &*Text::joined(&held, ","),
                &*clean(&h.wallet)
            ));
        }
        Bytes::new(out.as_bytes().to_vec())
    }

    /// Line by line, as `main` read its gate: a line that does not read costs only itself and
    /// every other hold is kept, because dropping the entry would release every hold in it.
    fn decode(bytes: &[u8]) -> Option<Holds> {
        let body = Text::from_utf8_lossy(bytes);
        let mut holds: Vec<Hold> = Vec::new();
        for line in body.as_str().lines() {
            if holds.len() >= MAX_HOLDS {
                break;
            }
            let f: Vec<&str> = line.split('\t').collect();
            let [kind, id, name, held, wallet] = f[..] else {
                continue;
            };
            let Some(kind) = Kind::from_code(kind) else {
                continue;
            };
            if id.is_empty() {
                continue;
            }
            holds.push(Hold {
                kind,
                id: Text::of(id),
                name: Text::of(name),
                held: held
                    .split(',')
                    .filter(|x| !x.is_empty())
                    .map(Text::of)
                    .collect(),
                wallet: Text::of(wallet),
            });
        }
        Some(Holds(holds))
    }
}

impl BackupFlow {
    /// What a lock carries of the keys that wait: each waiting flow's key, and the earlier holds
    /// no flow read for.
    pub(crate) fn holds_to_carry(&self) -> Holds {
        let mut out: Vec<Hold> = Vec::new();
        let flows = core::iter::once(self).chain(self.beside.iter());
        for h in flows
            .filter_map(Hold::of)
            .chain(self.holds.iter().map(Hold::copy))
        {
            if !out.iter().any(|o| o.kind == h.kind && o.id == h.id) {
                out.push(h);
            }
        }
        Holds(out)
    }

    /// Whether this flow is a wallet's that waits for its writes and keeps the key of
    /// `fingerprint` held until then.
    pub(crate) fn holds_key(&self, fingerprint: Fingerprint) -> bool {
        self.waiting()
            && self
                .wallet
                .as_ref()
                .is_some_and(|w| w.held.contains(&text!("{}", fingerprint)))
    }

    /// Whether a flow here, shown or beside, keeps the key of `fingerprint` held: the one
    /// `Own::ResumeHeld` shows. A hold whose flow did not read has none to show.
    #[must_use]
    pub fn shows_held(&self, fingerprint: Fingerprint) -> bool {
        core::iter::once(self)
            .chain(self.beside.iter())
            .any(|f| f.holds_key(fingerprint))
    }

    /// Whether the backup of a wallet made here keeps the key of `fingerprint` until its last stick
    /// is written: a flow that waits for its writes, shown or beside, or a hold whose flow did not
    /// read.
    #[must_use]
    pub fn keeps(&self, fingerprint: Fingerprint) -> bool {
        let fp = text!("{}", fingerprint);
        core::iter::once(self)
            .chain(self.beside.iter())
            .filter(|f| f.waiting())
            .filter_map(|f| f.wallet.as_ref())
            .any(|w| w.held.contains(&fp))
            || self.holds.iter().any(|h| h.held.contains(&fp))
    }

    /// The holds read at a start: those no flow that read is the key of. (A flow that read says
    /// it itself, at the next lock.) A GPG or Secure Boot key whose flow did not read comes back
    /// as a flow of its own at Where, made and unwritten, so it still waits and its page still
    /// leads to a backup (`main`'s `gate_restore`); a wallet's hold stays a line here, as the
    /// session holds its keys.
    pub(crate) fn take_holds(&mut self, holds: Holds) {
        for h in holds.0 {
            let read = core::iter::once(&*self)
                .chain(self.beside.iter())
                .any(|f| h.is_of(f));
            if read {
                continue;
            }
            if h.kind.is_wallet() {
                self.holds.push(h);
                continue;
            }
            let mut f = BackupFlow::new(h.kind);
            f.made = true;
            f.subject = Some(crate::sticks::Subject {
                id: h.id,
                name: h.name,
            });
            self.beside.push(f);
        }
    }
}

impl Hold {
    fn copy(h: &Hold) -> Hold {
        Hold {
            kind: h.kind,
            id: h.id.clone(),
            name: h.name.clone(),
            held: h.held.clone(),
            wallet: h.wallet.clone(),
        }
    }
}
