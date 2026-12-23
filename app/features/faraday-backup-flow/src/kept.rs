//! What a flow keeps across a lock: the plan, the slots and what is known of each stick, never a
//! secret (names, sizes, salts, hashes, labels and public values). The kept state is lines split
//! by tabs; this file reads what comes off a stick, so every malformed input is refused or spoils
//! its flow, and none panics.
//!
//! The wallet part's lines are `wallet.rs`'s. Not here: the restore file's lines of a GPG key
//! restored from its paperkey; a `restore` line spoils its flow.

use faraday_crypto::work::Compute;
use faraday_kernel::{CarryName, CarryValue, Public};
use faraday_plan::MAX_VAULTS;
use faraday_port::bytes::Bytes;
use faraday_port::storage::StickMake;
use faraday_text::{Text, text};

use crate::flow::BackupFlow;
use crate::kind::{Kind, Step};
use crate::live::Live;
use crate::plan::{Plan, PublicOn, Target, VaultPlan};
use crate::sealings::SealedFile;
use crate::sticks::{Bound, Confirm, Pick, Sealed, Slot, Subject, VaultRead, Written};
use crate::wallet;

/// The kept state's version: a flow written by another version is not read.
const VERSION: &str = "3";
/// The most places and sticks a kept flow may name; more is a corrupt state.
pub(crate) const MAX_PLACES: usize = 10_000;
pub(crate) const MAX_SLOTS: usize = 20_000;

/// The carry's entry for the flow: written at a lock after the step reset, read once by `start`.
/// Not `any_mode`: `main` kept nothing at a lock that changes the mode (`save_boxes_for_lock`), so the
/// flow, like the holds, is gone after Practice to real and back.
pub const KEPT: CarryName = CarryName::new(KEPT_NAME, true, false);

/// The name of `KEPT`'s entry in the carry.
pub(crate) const KEPT_NAME: &str = "backup_flow.kept";

/// The flows as the carry holds them: the kept lines as text.
#[derive(Public)]
pub struct Kept {
    body: Text,
    /// The entry was there but not readable (another version, not text): it holds no lines.
    unread: bool,
}

impl Kept {
    /// What `flows` keep.
    pub(crate) fn of(flows: &[&BackupFlow]) -> Kept {
        Kept {
            body: encode(flows),
            unread: false,
        }
    }

    /// Costs what `BackupFlow::sealed` costs. The flow to resume: the one on screen, else the first that reads, with the others beside
    /// it. The count is how many were dropped; an entry that was not readable is one dropped.
    /// The vaults the lock sealed (`sealed`) are recorded in it and in those beside it.
    pub(crate) fn flow(&self, sealed: &[SealedFile], c: &Compute) -> (Option<BackupFlow>, usize) {
        if self.unread {
            return (None, 1);
        }
        let (mut flows, dropped) = decode(self.body.as_bytes(), sealed, c);
        let at = flows.iter().position(|f| f.on_screen).unwrap_or(0);
        if at >= flows.len() {
            return (None, dropped);
        }
        let mut shown = flows.remove(at);
        for f in &mut flows {
            f.on_screen = false;
        }
        shown.beside = flows;
        (Some(shown), dropped)
    }
}

impl CarryValue for Kept {
    fn encode(&self) -> Bytes {
        Bytes::new(self.body.as_bytes().to_vec())
    }

    /// A state of another version, or not text, is not read: it is still an entry the start takes
    /// (and so wipes), holding no lines, so the start can say one backup was dropped; `None` would
    /// look like no entry at all.
    fn decode(bytes: &[u8]) -> Option<Kept> {
        // An empty entry is no entry (`main`'s `usize::from(!bytes.is_empty())`): no notice.
        if bytes.is_empty() {
            return None;
        }
        let unread = Kept {
            body: Text::new(),
            unread: true,
        };
        let Ok(body) = core::str::from_utf8(bytes) else {
            return Some(unread);
        };
        Some(if has_version(body) {
            Kept {
                body: Text::of(body),
                unread: false,
            }
        } else {
            unread
        })
    }
}

/// A 32-byte value from 64 hex digits.
pub(crate) fn hex_array(s: &str) -> Option<[u8; 32]> {
    faraday_crypto::hex::decode_exact(s)
}

pub(crate) fn hex(h: &[u8; 32]) -> Text {
    faraday_crypto::hex::encode_string(h)
}

/// A field of the kept state: no tab or line break.
pub(crate) fn clean(s: &str) -> Text {
    s.chars()
        .map(|c| {
            if matches!(c, '\t' | '\n' | '\r') {
                ' '
            } else {
                c
            }
        })
        .collect()
}

fn has_version(body: &str) -> bool {
    body.lines()
        .next()
        .map(|l| l.split('\t').collect::<Vec<_>>())
        == Some(vec!["version", VERSION])
}

/// The numbers of `list` split by commas; `None` when one does not read. An empty list is none.
fn numbers(list: &str) -> Option<Vec<usize>> {
    list.split(',')
        .filter(|x| !x.is_empty())
        .map(|x| x.parse().ok())
        .collect()
}

fn joined(list: &[usize]) -> Text {
    let parts: Vec<Text> = list.iter().map(|p| text!("{p}")).collect();
    Text::joined(&parts, ",")
}

/// The flows as the kept state holds them: a version line, then a line each.
pub(crate) fn encode(flows: &[&BackupFlow]) -> Text {
    let mut out = text!("version\t{VERSION}\n");
    for f in flows {
        let (id, name) = f.subject.as_ref().map_or((Text::new(), Text::new()), |s| {
            (clean(&s.id), clean(&s.name))
        });
        out.push_str(&text!(
            "flow\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            f.kind.code(),
            f.step.n(),
            u8::from(f.made),
            u8::from(f.adding),
            &*id,
            &*name,
            u8::from(f.on_screen),
        ));
        out.push_str(&text!(
            "plan\t{}\t{}\t{}\t{}\t{}\n",
            f.plan.public_at,
            &*joined(&f.plan.together),
            u8::from(f.plan.files),
            u8::from(f.plan.public),
            match f.plan.public_on {
                PublicOn::Place => "p",
                PublicOn::Files => "f",
                PublicOn::Own => "o",
            },
        ));
        for (p, l, v) in &f.plan.joined {
            out.push_str(&text!("joined\t{p}\t{l}\t{v}\n"));
        }
        if !f.plan.place_files.is_empty() {
            out.push_str(&text!("pfiles\t{}\n", &*joined(&f.plan.place_files)));
        }
        if let Some(t) = f.plan.public_stick {
            out.push_str(&text!("pstick\t{}\n", &*t.code()));
        }
        if let Some(r) = &f.restore {
            out.push_str(&text!("restore\t{}\n", &*r.kept()));
        }
        if let Some(w) = &f.wallet {
            wallet::encode(&mut out, w, f.setup);
        }
        for name in &f.public {
            out.push_str(&text!("pub\t{}\n", &*clean(name)));
        }
        for (p, vs) in f.plan.places.iter().enumerate() {
            out.push_str(&text!("place\t{p}\t{}\n", &*joined(vs)));
        }
        for (v, vp) in f.plan.vaults.iter().enumerate() {
            let (fp, fname) = vp
                .from
                .as_ref()
                .map_or((Text::new(), Text::new()), |(p, n)| {
                    (text!("{p}"), clean(n))
                });
            out.push_str(&text!(
                "vault\t{v}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                u8::from(vp.existing),
                &*clean(vp.file.as_ref().map_or("", |t| t.as_str())),
                &*vp.salt.as_ref().map_or(Text::new(), hex),
                vp.len,
                &*fp,
                &*fname,
                u8::from(f.made_in.contains(&v)),
                &*clean(vp.trying.as_ref().map_or("", |t| t.as_str())),
            ));
        }
        for (k, s) in f.slots.iter().enumerate() {
            encode_slot(&mut out, k, s);
        }
        for s in &f.sealing {
            out.push_str(&text!(
                "seal\t{}\t{}\t{}\t{}\n",
                s.vault,
                &*clean(&s.name),
                s.len,
                &*hex(&s.sha)
            ));
        }
    }
    out
}

fn encode_slot(out: &mut Text, k: usize, s: &Slot) {
    out.push_str(&text!("slot\t{k}\t{}\n", &*s.target.code()));
    for file in &s.files {
        out.push_str(&text!("sfile\t{k}\t{}\n", &*clean(file)));
    }
    // **Use the boot stick** chosen for a slot not read yet: it is written at the write step.
    if s.boot && s.bound.is_none() {
        out.push_str(&text!("bootfor\t{k}\n"));
    }
    if let Some(b) = &s.bound {
        out.push_str(&text!(
            "bound\t{k}\t{}\t{}\t{}\t{}\t{}\n",
            &*clean(&b.label),
            &*b.serial.map_or(Text::new(), |s| text!("{s}")),
            &*b.free.map_or(Text::new(), |s| text!("{s}")),
            &*b.at.map_or(Text::new(), |s| text!("{s}")),
            match b.confirm {
                Confirm::Tap => "t",
                Confirm::Hold => "h",
            },
        ));
        if b.boot {
            out.push_str(&text!("bootstick\t{k}\n"));
        }
        for (n, size) in &b.listing {
            out.push_str(&text!("list\t{k}\t{}\t{size}\n", &*clean(n)));
        }
        for r in &b.vaults {
            out.push_str(&text!(
                "vread\t{k}\t{}\t{}\t{}\n",
                &*clean(&r.name),
                r.len,
                &*hex(&r.sha),
            ));
        }
        for (v, p) in &b.picks {
            let over = match p {
                Pick::New => Text::new(),
                Pick::Over(n) => clean(n),
            };
            out.push_str(&text!(
                "pick\t{k}\t{v}\t{}\t{}\n",
                &*over,
                u8::from(b.declined.contains(v))
            ));
        }
    }
    if let Some(w) = &s.written {
        out.push_str(&text!(
            "wrote\t{k}\t{}\t{}\t{}\n",
            &*clean(&w.label),
            &*w.time.map_or(Text::new(), |t| text!("{t}")),
            &*w.serial.map_or(Text::new(), |t| text!("{t}")),
        ));
        for (n, sha) in &w.files {
            out.push_str(&text!("wfile\t{k}\t{}\t{}\n", &*clean(n), &*hex(sha)));
        }
    }
}

/// Costs what `BackupFlow::sealed` costs. Read back what [`encode`] kept, and how many flows were dropped: a state of another version,
/// one that does not read, or one whose parts do not agree (an index out of range, a stick that
/// the plan does not name, a step past the key with nothing sealed) is dropped whole.
pub(crate) fn decode(bytes: &[u8], sealed: &[SealedFile], c: &Compute) -> (Vec<BackupFlow>, usize) {
    let text = Text::from_utf8_lossy(bytes);
    if !has_version(text.as_str()) {
        return (Vec::new(), usize::from(!bytes.is_empty()));
    }
    // A flow being read; `None` once a line of it did not read.
    let mut flows: Vec<Option<BackupFlow>> = Vec::new();
    for line in text.as_str().lines().skip(1) {
        let f: Vec<&str> = line.split('\t').collect();
        if let ["flow", kind, step, made, adding, id, name, on] = f[..] {
            flows.push(
                Kind::from_code(kind)
                    .zip(step.parse().ok().and_then(Step::of))
                    .map(|(kind, step)| {
                        let mut fl = BackupFlow::blank(kind, step);
                        fl.made = made == "1";
                        fl.adding = adding == "1";
                        fl.on_screen = on == "1";
                        fl.subject = (!id.is_empty()).then(|| Subject {
                            id: Text::of(id),
                            name: Text::of(name),
                        });
                        fl
                    }),
            );
            continue;
        }
        let Some(slot_f) = flows.last_mut() else {
            continue;
        };
        // A line that does not read spoils its flow.
        let ok = match slot_f.as_mut() {
            Some(fl) => read_line(fl, &f),
            None => true,
        };
        if !ok {
            *slot_f = None;
        }
    }
    let total = flows.len();
    let kept: Vec<BackupFlow> = flows
        .into_iter()
        .flatten()
        .filter_map(|mut f| {
            // Before what is missing is repaired: a made key at Write needs each vault's sealing.
            f.sealed(sealed, c);
            if f.kind.is_wallet() {
                f.end_empty_round();
            }
            if !f.valid() {
                return None;
            }
            f.live.open = Some(f.step);
            Some(f)
        })
        .collect();
    let dropped = total - kept.len();
    (kept, dropped)
}

/// The slot `k` names, when there is one.
fn slot_at<'a>(fl: &'a mut BackupFlow, k: &str) -> Option<&'a mut Slot> {
    let k: usize = k.parse().ok()?;
    fl.slots.get_mut(k)
}

fn bound_at<'a>(fl: &'a mut BackupFlow, k: &str) -> Option<&'a mut Bound> {
    slot_at(fl, k)?.bound.as_mut()
}

/// One line of a flow. False when it does not read or names what is not there.
pub(crate) fn read_line(fl: &mut BackupFlow, f: &[&str]) -> bool {
    match *f {
        ["plan", public_at, together, files, public, on] => {
            let Ok(p) = public_at.parse() else {
                return false;
            };
            fl.plan.public_at = p;
            fl.plan.together = together
                .split(',')
                .filter(|x| !x.is_empty())
                .filter_map(|x| x.parse().ok())
                .collect();
            fl.plan.files = files == "1";
            fl.plan.public = public == "1";
            fl.plan.public_on = match on {
                "f" => PublicOn::Files,
                "o" => PublicOn::Own,
                _ => PublicOn::Place,
            };
            true
        }
        ["pstick", t] => {
            fl.plan.public_stick = Target::from_code(t);
            fl.plan.public_stick.is_some()
        }
        // The public key a restore is for, read again as it was chosen.
        ["restore", file] => {
            fl.restore = faraday_paperkey::RestoreFrom::of_kept(file);
            fl.restore.is_some()
        }
        ["pfiles", list] => {
            let Some(places) = list
                .split(',')
                .map(|x| x.parse().ok())
                .collect::<Option<Vec<usize>>>()
            else {
                return false;
            };
            fl.plan.place_files = places;
            true
        }
        ["joined", p, l, v] => match (p.parse(), l.parse(), v.parse()) {
            (Ok(p), Ok(l), Ok(v)) if p < MAX_PLACES => {
                fl.plan.joined.push((p, l, v));
                true
            }
            _ => false,
        },
        ["pub", name] => {
            fl.public.push(Text::of(name));
            true
        }
        ["place", p, vs] => {
            let Ok(p) = p.parse::<usize>() else {
                return false;
            };
            if p >= MAX_PLACES || p != fl.plan.places.len() {
                return false;
            }
            fl.plan
                .places
                .push(vs.split(',').filter_map(|v| v.parse().ok()).collect());
            true
        }
        [
            "vault",
            v,
            existing,
            file,
            salt,
            len,
            from_p,
            from_n,
            held,
            trying,
        ] => {
            let Ok(v) = v.parse::<usize>() else {
                return false;
            };
            if v >= MAX_VAULTS || v != fl.plan.vaults.len() {
                return false;
            }
            fl.plan.vaults.push(VaultPlan {
                existing: existing == "1",
                file: (!file.is_empty()).then(|| Text::of(file)),
                salt: hex_array(salt),
                len: len.parse().unwrap_or(0),
                from: from_p.parse().ok().map(|p| (p, Text::of(from_n))),
                trying: (!trying.is_empty()).then(|| Text::of(trying)),
            });
            if held == "1" {
                fl.made_in.push(v);
            }
            true
        }
        ["slot", k, target] => {
            let (Ok(k), Some(t)) = (k.parse::<usize>(), Target::from_code(target)) else {
                return false;
            };
            if k >= MAX_SLOTS || k != fl.slots.len() {
                return false;
            }
            fl.slots.push(Slot::new(t));
            true
        }
        ["sfile", k, name] => match slot_at(fl, k) {
            Some(s) => {
                s.files.push(Text::of(name));
                true
            }
            None => false,
        },
        ["bound", k, label, serial, free, at, confirm] => match slot_at(fl, k) {
            Some(s) => {
                s.bound = Some(Bound {
                    label: Text::of(label),
                    make: StickMake::default(),
                    serial: serial.parse().ok(),
                    listing: Vec::new(),
                    vaults: Vec::new(),
                    free: free.parse().ok(),
                    at: at.parse().ok(),
                    confirm: if confirm == "h" {
                        Confirm::Hold
                    } else {
                        Confirm::Tap
                    },
                    picks: Vec::new(),
                    declined: Vec::new(),
                    boot: false,
                });
                true
            }
            None => false,
        },
        ["bootfor", k] => match slot_at(fl, k) {
            Some(s) if s.bound.is_none() => {
                s.boot = true;
                s.later = true;
                true
            }
            _ => false,
        },
        ["bootstick", k] => match bound_at(fl, k) {
            Some(b) => {
                b.boot = true;
                true
            }
            None => false,
        },
        ["list", k, name, size] => match bound_at(fl, k) {
            Some(b) => {
                b.listing.push((Text::of(name), size.parse().unwrap_or(0)));
                true
            }
            None => false,
        },
        ["vread", k, name, len, sha] => match (bound_at(fl, k), hex_array(sha)) {
            (Some(b), Some(sha)) => {
                b.vaults.push(VaultRead {
                    name: Text::of(name),
                    len: len.parse().unwrap_or(0),
                    sha,
                });
                true
            }
            _ => false,
        },
        ["pick", k, v, over, declined] => {
            let (Some(b), Ok(v)) = (bound_at(fl, k), v.parse::<usize>()) else {
                return false;
            };
            b.picks.push((
                v,
                if over.is_empty() {
                    Pick::New
                } else {
                    Pick::Over(Text::of(over))
                },
            ));
            if declined == "1" {
                b.declined.push(v);
            }
            true
        }
        ["wrote", k, label, time, serial] => match slot_at(fl, k) {
            Some(s) => {
                s.written = Some(Written {
                    stick: Text::new(),
                    label: Text::of(label),
                    serial: serial.parse().ok(),
                    time: time.parse().ok(),
                    files: Vec::new(),
                });
                true
            }
            None => false,
        },
        ["wfile", k, name, sha] => {
            let w = slot_at(fl, k).and_then(|s| s.written.as_mut());
            match (w, hex_array(sha)) {
                (Some(w), Some(sha)) => {
                    w.files.push((Text::of(name), sha));
                    true
                }
                _ => false,
            }
        }
        ["seal", v, name, len, sha] => match (v.parse::<usize>(), hex_array(sha)) {
            (Ok(vault), Some(sha)) => {
                fl.sealing.push(Sealed {
                    vault,
                    name: Text::of(name),
                    len: len.parse().unwrap_or(0),
                    sha,
                });
                true
            }
            _ => false,
        },
        // A wallet's lines; any other line spoils its flow.
        _ => wallet::read_line(&mut fl.wallet, &mut fl.setup, f).unwrap_or(false),
    }
}

impl BackupFlow {
    /// A flow with nothing in it but its kind and step, for the kept lines to fill.
    fn blank(kind: Kind, step: Step) -> BackupFlow {
        BackupFlow {
            kind,
            step,
            plan: Plan::default(),
            slots: Vec::new(),
            made: false,
            made_in: Vec::new(),
            subject: None,
            sealing: Vec::new(),
            public: Vec::new(),
            adding: false,
            on_screen: false,
            setup: false,
            wallet: None,
            restore: None,
            beside: Vec::new(),
            holds: Vec::new(),
            live: Live::default(),
        }
    }

    /// Whether what was read back agrees with itself, and brings the slots to the plan. A flow
    /// past the key must have made it and sealed a copy of each vault.
    fn valid(&mut self) -> bool {
        // A wallet flow with no wallet part, or a made one that does not name its wallet, is not
        // one `main` read: it is dropped, and its keys' hold is the holds entry's (`holds.rs`).
        if self.kind.is_wallet()
            && self
                .wallet
                .as_ref()
                .is_none_or(|w| self.made && w.checksum.is_none())
        {
            return false;
        }
        // The answers must read against the shape kept with them.
        if self.wallet.as_ref().is_some_and(|w| w.answers().is_none()) {
            return false;
        }
        let nv = self.plan.vaults.len();
        let np = self.plan.places.len();
        if self.plan.places.iter().flatten().any(|&v| v >= nv)
            || self.plan.joined.iter().any(|&(p, s, v)| {
                self.plan
                    .places
                    .get(p)
                    .is_none_or(|place| s >= place.len() || v >= nv)
            })
            || self.made_in.iter().any(|&v| v >= nv)
            || self.sealing.iter().any(|s| s.vault >= nv)
            || self.plan.together.iter().any(|&p| p >= np)
        {
            return false;
        }
        for vp in &mut self.plan.vaults {
            if vp.from.as_ref().is_some_and(|(p, _)| *p >= np) {
                vp.from = None;
            }
        }
        // Every stick named is one the plan gives; the plan's own that are missing are added.
        let want = self.plan.place_targets();
        if self
            .slots
            .iter()
            .map(|s| s.target)
            .filter(|t| t.place().is_some())
            .any(|t| !want.contains(&t))
        {
            return false;
        }
        self.sync_slots();
        // A slot's bound picks must name vaults of the plan.
        if self.slots.iter().any(|s| {
            s.bound
                .as_ref()
                .is_some_and(|b| b.picks.iter().any(|(v, _)| *v >= nv))
        }) {
            return false;
        }
        if self.made && self.subject.is_none() {
            return false;
        }
        if self.adding && !self.made {
            return false;
        }
        if self.step >= Step::Lock && !self.made {
            return false;
        }
        // A made key is never dropped for what is wrong with its steps: the gate would open. It
        // is repaired, and goes back to where it can be finished.
        if self.step >= Step::Write {
            let sealed = self
                .plan
                .used_vaults()
                .into_iter()
                .all(|v| self.vault_sealed(v));
            if !self.made {
                return false;
            }
            if !sealed {
                self.step = Step::Vaults;
                self.adding = true;
            }
        }
        if self.step == Step::Done && !self.slots.is_empty() && !self.all_written() {
            if !self.made {
                return false;
            }
            self.step = Step::Write;
        }
        true
    }
}
