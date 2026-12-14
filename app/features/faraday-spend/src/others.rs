//! Other transactions spending what the open PSBT spends, on the review's Transaction step
//! (`docs/COMPARE.md` §4): each PSBT and finished transaction of Files read once when it comes
//! in, for what it spends, and each other transaction's fee bump result, made in words when the
//! spend is inspected again or the files that count change, never while drawing. The choice of
//! files and the judging are the nonce check part's (`counting`, `judge_others`); the words are
//! `faraday_present::fee_bump`'s, as Check a signer says them.

use faraday_bip::bitcoin::{OutPoint, Txid};
use faraday_kernel::session::{FileKind, ReadFile};
use faraday_kernel::{AtLock, Ctx, Edits, FileId, FlowFx, FlowMsg, Holds};
use faraday_nonce_check::{Held as File, Kind, Review, counting, judge_others};
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_present::fee_bump::{self, Words};
use faraday_psbt::Psbt;
use faraday_strings::EN;

use crate::held::Held;
use crate::msg::{Out, Own};
use crate::state::Spend;
use crate::work::Work;

/// A PSBT or a finished transaction of Files, as read when it came in. Public data.
struct Seen {
    id: FileId,
    /// A PSBT, else a finished transaction.
    psbt: bool,
    /// The file's bytes as Files holds them, which a result is made from again when the spend
    /// is inspected again.
    bytes: Vec<u8>,
    txid: Txid,
    /// The outpoints it spends, sorted.
    outpoints: Vec<OutPoint>,
}

/// One other transaction's result, in words.
pub(crate) struct Other {
    /// The original's file.
    pub(crate) id: FileId,
    pub(crate) words: Words,
}

/// What the review keeps for `docs/COMPARE.md` §4. Invariant: `made` is the result of every
/// other transaction of Files against the spend `from` names, as inspected then, and `files` is
/// what each PSBT and finished transaction of Files read for it spends.
#[derive(Default)]
pub(crate) struct Others {
    files: Vec<Seen>,
    /// The files asked for and not yet read.
    asked: Vec<FileId>,
    made: Vec<Other>,
    /// What `made` was made from.
    from: Option<MadeFrom>,
}

/// What the results were made from: the PSBT and session the spend was inspected for, and each
/// file that counted with its transaction's id.
struct MadeFrom {
    inspected: Option<(Psbt, Edits)>,
    counted: Vec<(FileId, Txid)>,
}

/// Public data: a lock counts nothing for it and empties it, as it ends the spend.
impl AtLock for Others {
    fn holds(&self) -> Holds {
        Holds::NONE
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        *self = Others::default();
    }

    fn stick_arrived(&mut self) {}
}

impl Others {
    /// The results, in Files' order.
    pub(crate) fn made(&self) -> &[Other] {
        &self.made
    }

    /// Whether `id` is the original of a result kept.
    fn compared(&self, id: FileId) -> bool {
        self.made.iter().any(|o| o.id == id)
    }
}

/// The PSBTs and finished transactions of Files, From the stick then For the stick, with no
/// secret among them: each one's handle, name and whether it is a PSBT.
fn listed(cx: &Ctx<'_>) -> Vec<(FileId, Text, bool)> {
    let s = cx.view.session;
    s.inbox()
        .iter()
        .chain(s.outbox())
        .filter(|f| !f.secret && matches!(f.kind, FileKind::Psbt | FileKind::Transaction))
        .map(|f| (f.id, f.name.clone(), f.kind == FileKind::Psbt))
        .collect()
}

impl Spend {
    /// Costs, where the spend was inspected again or the files that count changed, what
    /// `judge_others` costs (a PSBT read and an inspection of each other transaction's file) and a
    /// key derivation per key held; a lookup over Files otherwise. Keeps the review's fee bump
    /// results in step with the spend and Files, and asks for each file of Files not yet read.
    pub(crate) fn others_sync(&mut self, cx: &Ctx<'_>) -> FlowFx<Spend> {
        let Some(o) = self.open.as_ref() else {
            self.others = Others::default();
            return FlowFx::<Spend>::none();
        };
        let listed = listed(cx);
        let others = &mut self.others;
        others
            .files
            .retain(|f| listed.iter().any(|(id, ..)| *id == f.id));
        others
            .asked
            .retain(|a| listed.iter().any(|(id, ..)| id == a));
        let mut fx = FlowFx::<Spend>::none();
        for (id, ..) in &listed {
            if others.files.iter().any(|f| f.id == *id) || others.asked.contains(id) {
                continue;
            }
            others.asked.push(*id);
            fx = fx.change(ReadFile(*id), *id, |id, done| {
                FlowMsg::Own(Own::OtherRead(id, done))
            });
        }
        others.judge(cx, &o.work, &listed);
        fx
    }

    /// Costs what [`faraday_nonce_check::spends`] costs, then what [`Spend::others_sync`] costs.
    /// A file of Files read: what it spends is kept, and the results follow.
    pub(crate) fn other_read(&mut self, cx: &Ctx<'_>, id: FileId, bytes: Option<&Bytes>) {
        let Some(at) = self.others.asked.iter().position(|a| *a == id) else {
            return;
        };
        self.others.asked.remove(at);
        let psbt = listed(cx)
            .into_iter()
            .find(|(f, ..)| *f == id)
            .map(|(_, _, psbt)| psbt);
        if let (Some(bytes), Some(psbt)) = (bytes, psbt) {
            let bytes = bytes.expose();
            let kind = if psbt {
                Kind::Psbt(bytes)
            } else {
                Kind::Transaction(bytes)
            };
            if let Some(read) = faraday_nonce_check::spends(cx.compute, kind) {
                self.others.files.push(Seen {
                    id,
                    psbt,
                    bytes: bytes.to_vec(),
                    txid: read.txid,
                    outpoints: read.outpoints,
                });
            }
        }
        if let Some(o) = self.open.as_ref() {
            self.others.judge(cx, &o.work, &listed(cx));
        }
    }

    /// The review's **Compare** under the result of `id`: Check a signer opens on the pair, the
    /// PSBT under review as the spend would write it out. Nothing where no result of that file is
    /// kept (Files changed since it was drawn).
    pub(crate) fn compare(&self, id: FileId) -> FlowFx<Spend> {
        let Some(o) = self.open.as_ref() else {
            return FlowFx::<Spend>::none();
        };
        if !self.others.compared(id) {
            return FlowFx::<Spend>::none();
        }
        let spend = &o.work.spend;
        let bytes = spend.out_bytes().unwrap_or_else(|_| spend.psbt.to_bytes());
        FlowFx::<Spend>::none().out(Out::Compare(id, Bytes::new(bytes), spend.source.clone()))
    }
}

impl Others {
    /// Costs what [`Spend::others_sync`] says. `listed` is Files' PSBTs and finished
    /// transactions in order, with their names now.
    fn judge(&mut self, cx: &Ctx<'_>, w: &Work, listed: &[(FileId, Text, bool)]) {
        let mut ids: Vec<FileId> = Vec::new();
        let mut files: Vec<File<'_>> = Vec::new();
        for (id, name, _) in listed {
            let Some(f) = self.files.iter().find(|f| f.id == *id) else {
                continue;
            };
            ids.push(*id);
            files.push(File {
                name: name.as_str(),
                kind: if f.psbt {
                    Kind::Psbt(&f.bytes)
                } else {
                    Kind::Transaction(&f.bytes)
                },
                outpoints: &f.outpoints,
                unsigned_txid: Some(f.txid),
            });
        }
        let open = &w.spend.psbt;
        let mut spent: Vec<OutPoint> = open
            .unsigned_tx()
            .input
            .iter()
            .map(|i| i.previous_output)
            .collect();
        spent.sort();
        let counted: Vec<(FileId, Txid)> =
            counting(&files, open.unsigned_tx().compute_txid(), &spent)
                .into_iter()
                .filter_map(|(i, t)| Some((*ids.get(i)?, t)))
                .collect();
        // A lookup: the PSBT is compared where it is kept, and copied only to make again.
        if self
            .from
            .as_ref()
            .is_some_and(|f| f.inspected == w.inspected && f.counted == counted)
        {
            return;
        }
        self.made = if counted.is_empty() {
            Vec::new()
        } else {
            let held = Held::of(cx);
            let loaded = held.fingerprints();
            let review = Review {
                open,
                open_v2: w.spend.v2.is_some(),
                inspection: &w.inspection,
                files: &files,
                loaded: &loaded,
            };
            // A finished transaction is compared only where Files holds no PSBT of it
            // (`counting`), so no PSBT of Files states its amounts: they come from the
            // replacement (`docs/COMPARE.md` §3.2, I4).
            judge_others(cx.compute, &review, |p| held.inspect(cx, p), |_| Vec::new())
                .into_iter()
                .filter_map(|other| {
                    Some(Other {
                        id: *ids.get(other.index)?,
                        words: fee_bump::from_review(&EN, &other.bump, other.name.as_str()),
                    })
                })
                .collect()
        };
        self.from = Some(MadeFrom {
            inspected: w.inspected.clone(),
            counted,
        });
    }
}
