//! Bring in the sticks: which waiting stick a stick put in goes to, which sticks wait, which may
//! be checked later, and which a flow wrote itself. The rules of `main`'s `figures.rs` and the
//! stick rules of `area.rs`; the figures' drawing is the screens'.

use faraday_text::Text;

use crate::flow::BackupFlow;
use crate::kind::{Kind, Step};
use crate::live::{Purpose, Reading};
use crate::plan::VaultPlan;
use crate::sticks::{Pick, Problem};

/// The boot stick's data partition is listed: **Use the boot stick** may be offered.
pub(crate) fn boot_data_in(view: &faraday_kernel::View<'_>) -> bool {
    view.facts
        .sticks
        .listed
        .iter()
        .any(|s| s.boot && !faraday_boot::layout::is_boot_label(s.label.as_bytes()))
}

impl BackupFlow {
    /// The stick a stick put in goes to: the waiting one the person pressed last, else the first
    /// one waiting.
    pub(crate) fn wanted_to_bind(&self) -> Option<usize> {
        self.live
            .want
            .filter(|&s| self.needs_bind(s))
            .or_else(|| (0..self.slots.len()).find(|&s| self.needs_bind(s)))
    }

    /// A press on the figure of slot `s`: the next stick is for it. A stick put off is waiting
    /// again. On a checked figure it opens the stick's sheet: returns whether the sheet shows.
    pub(crate) fn want(&mut self, s: usize) -> bool {
        if self.step != Step::Sticks {
            return false;
        }
        let failed = self
            .live
            .reading
            .as_ref()
            .is_some_and(|r| r.slot == s && r.problem.is_some());
        if !failed && self.slots.get(s).is_some_and(|k| k.bound.is_some()) {
            self.live.stick_sheet = Some(s);
            return true;
        }
        if self.is_later(s)
            && let Some(k) = self.slots.get_mut(s)
        {
            k.later = false;
            k.boot = false;
        }
        if self.needs_bind(s) {
            self.live.want = Some(s);
        }
        false
    }

    /// Check it later pressed on slot `s`: the dialog first. Whether it shows.
    pub(crate) fn ask_later(&mut self, s: usize) -> bool {
        let ok = self.can_put_off(s);
        if ok {
            self.live.later_ask = Some(s);
        }
        ok
    }

    /// **Check it later** in the dialog: the stick asked about is put off, the dialog closed.
    pub(crate) fn put_off_asked(&mut self) {
        if let Some(s) = self.live.later_ask.take() {
            self.put_off(s);
        }
    }

    /// Slot `k` keeps only new vaults, so its stick may be checked when it is written.
    fn put_off_ok(&self, k: usize) -> bool {
        let vs = self.vaults_of(k);
        self.slots.get(k).is_some_and(|s| s.target.vault_stick())
            && !vs.is_empty()
            && vs
                .iter()
                .all(|&v| self.plan.vaults.get(v).is_some_and(|p| !p.existing))
    }

    /// The room slot `k`'s vaults take on its stick, as the write step needs it: each vault's
    /// length, a new vault's file length where none is known yet (`main`'s `later_room`).
    pub(crate) fn later_room(&self, k: usize) -> u64 {
        self.vaults_of(k)
            .iter()
            .map(|&v| match self.plan.vaults.get(v).map_or(0, |p| p.len) {
                0 => new_vault_len(),
                n => n as u64,
            })
            .sum()
    }

    /// Slot `k`'s stick is put off: not read now, checked when written.
    pub(crate) fn is_later(&self, k: usize) -> bool {
        self.slots
            .get(k)
            .is_some_and(|s| s.later && s.bound.is_none())
            && self.put_off_ok(k)
    }

    /// Slot `k` waits, with nothing being read, and may be put off. A vault already on a stick is
    /// read now: nothing is put off in the setup before the keys.
    pub(crate) fn can_put_off(&self, k: usize) -> bool {
        self.step == Step::Sticks
            && !self.setup
            && self.live.reading.is_none()
            && self.slots.get(k).is_some_and(|s| s.bound.is_none())
            && !self.is_later(k)
            && self.put_off_ok(k)
    }

    /// Slot `k` may take the boot stick (`docs/STICK-SETUP.md` §3.3): it waits at Bring in the
    /// sticks with nothing being read, the boot stick is in and serves no other slot, and the
    /// slot keeps only new vaults, so it is read and checked when it is written (a vault already
    /// on a stick is read now, from a stick of its own).
    pub(crate) fn can_use_boot(&self, k: usize, boot_in: bool) -> bool {
        boot_in
            && !(0..self.slots.len()).any(|j| self.boot_holds(j))
            && self.step == Step::Sticks
            && !self.setup
            && self.live.reading.is_none()
            && self.slots.get(k).is_some_and(|s| s.bound.is_none())
            && self.put_off_ok(k)
    }

    /// **Use the boot stick** on slot `k`: its figure reads Boot stick, the other sticks are
    /// numbered again from 2, and the boot stick's data partition is written and checked for it
    /// at the write step. Nothing where it may not.
    pub(crate) fn use_boot(&mut self, k: usize, boot_in: bool) -> bool {
        if !self.can_use_boot(k, boot_in) {
            return false;
        }
        if let Some(s) = self.slots.get_mut(k) {
            s.boot = true;
            s.later = true;
        }
        if self.live.want == Some(k) {
            self.live.want = None;
        }
        true
    }

    /// Slot `k` put off, once the person chose it in the dialog.
    pub(crate) fn put_off(&mut self, k: usize) {
        if self.can_put_off(k) {
            if let Some(s) = self.slots.get_mut(k) {
                s.later = true;
            }
            if self.live.want == Some(k) {
                self.live.want = None;
            }
        }
    }

    /// Every stick is Checked or Checked when written, none being read: Continue is live.
    pub(crate) fn sticks_ready(&self) -> bool {
        let read = self.live.reading.is_none() && self.live.taking_in.is_empty();
        read && (0..self.slots.len()).all(|s| !self.needs_bind(s))
    }

    /// What reading a stick for `slot` is for: a stick bound already is checked at the write, any
    /// other is bound.
    pub(crate) fn bind_purpose(&self, slot: usize) -> Purpose {
        if self.step == Step::Write && self.slots.get(slot).is_some_and(|s| s.bound.is_some()) {
            Purpose::Check
        } else {
            Purpose::Bind
        }
    }

    /// Slot `slot` needs a stick: unless bound or put off, and in the add round only where a plan
    /// vault exists and is not found. Only a vault stick is asked for.
    pub(crate) fn needs_bind(&self, slot: usize) -> bool {
        let Some(s) = self.slots.get(slot) else {
            return false;
        };
        if s.bound.is_some() || self.is_later(slot) || !s.target.vault_stick() {
            return false;
        }
        if !self.adding {
            return true;
        }
        // The round reads only a stick that holds a vault the key is to be copied into.
        self.vaults_of(slot).iter().any(|&v| {
            self.plan
                .vaults
                .get(v)
                .is_some_and(|p| p.existing && !p.found())
        })
    }

    /// Whether the stick read is one this flow wrote: it holds a file the flow wrote for another
    /// stick (a vault by SHA-256, any other file but `.kdbx` by name) and reads as that stick (its
    /// label and serial): the first copy of the same vault, or another place's files.
    pub(crate) fn holds_written(&self, r: &Reading) -> Option<Problem> {
        for (k, s) in self.slots.iter().enumerate() {
            if k == r.slot {
                continue;
            }
            let Some(w) = &s.written else {
                continue;
            };
            let holds = r
                .files
                .iter()
                .any(|(vr, _)| w.files.iter().any(|(_, sha)| *sha == vr.sha))
                || w.files.iter().any(|(n, _)| {
                    !n.to_ascii_lowercase().ends_with(".kdbx")
                        && r.listing.iter().any(|(x, _)| x == n)
                });
            if holds && w.label == r.label && w.serial == r.serial {
                let mine = self.vaults_of(r.slot);
                let theirs = self.vaults_of(k);
                let same_vault = mine.iter().any(|v| theirs.contains(v));
                return Some(if same_vault {
                    Problem::HasFirst
                } else {
                    Problem::HasFilesOf(s.target)
                });
            }
        }
        None
    }

    /// Vault `v` is an existing one instead of a new one, or the other way: as `main`, only
    /// while no file is chosen or known for it (`found`), and a vault the plan lacks is left.
    pub(crate) fn toggle_existing(&mut self, v: usize) {
        if let Some(vp) = self.plan.vaults.get_mut(v)
            && !vp.found()
        {
            vp.existing = !vp.existing;
        }
    }

    /// The stick of place `p` carries the key's public files. Not for a wallet, a place past the
    /// end or one with no stick, and not once a stick that carries them is written.
    pub(crate) fn public_at(&mut self, p: usize) {
        if self.kind.is_wallet() {
            return;
        }
        if p >= self.plan.places.len() || self.slots_at(p).is_empty() {
            return;
        }
        if self
            .slots
            .iter()
            .any(|s| s.written.is_some() && s.files.iter().any(|n| self.public.contains(n)))
        {
            return;
        }
        self.plan.public_at = p;
        let names = self.public.clone();
        for s in &mut self.slots {
            s.files.retain(|n| !names.contains(n));
        }
        if self.kind != Kind::SecureBoot
            && let Some(k) = self.public_slot()
            && let Some(s) = self.slots.get_mut(k)
        {
            s.files.extend(names);
        }
    }

    /// "I do not have its passphrase": a new vault beside the one on the stick; the plan's vault
    /// becomes new and is written beside that file at the write.
    pub(crate) fn beside_it(&mut self, v: usize) {
        let Some(vp) = self.plan.vaults.get_mut(v) else {
            return;
        };
        *vp = VaultPlan::default();
        self.live.no_pass = None;
        if self.live.unlocking == Some(v) {
            self.live.unlocking = None;
        }
        for s in &mut self.slots {
            if let Some(b) = s.bound.as_mut() {
                for (pv, pick) in &mut b.picks {
                    if *pv == v {
                        *pick = Pick::New;
                    }
                }
            }
        }
    }

    /// Leave this stick for another. A slot that is not written loses its binding, at the write
    /// too: the next stick takes the path of a stick named after Bring in the sticks.
    pub(crate) fn use_another(&mut self) {
        if let Some(r) = self.live.reading.take() {
            if let Some(s) = self.slots.get_mut(r.slot)
                && s.written.is_none()
            {
                s.bound = None;
            }
            self.live.ignored.push(r.id.clone());
        }
        self.live.problem = None;
    }

    /// The reading is refused, for `p`.
    pub(crate) fn refuse(&mut self, p: Problem) {
        if let Some(r) = self.live.reading.as_mut() {
            r.problem = Some(p);
        }
    }
}

/// The length of a new vault's file.
pub(crate) fn new_vault_len() -> u64 {
    faraday_vault::file::file_len(faraday_vault::file::STEP) as u64
}

/// Whether `n`, a file on a stick, is one of `files` the flow writes there, or a numbered copy of
/// one: its stem, `-` and more, then the same extension.
pub(crate) fn own_name(files: &[Text], n: &str) -> bool {
    let numbered = |stem: &str, of: &str| of.strip_prefix(stem).is_some_and(|t| t.starts_with('-'));
    files.iter().any(|x| {
        *x == n
            || match (x.rsplit_once('.'), n.rsplit_once('.')) {
                (Some((xs, xe)), Some((ns, ne))) => xe == ne && numbered(xs, ns),
                (None, None) => numbered(x, n),
                _ => false,
            }
    })
}
