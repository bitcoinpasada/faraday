//! The transaction being signed with its flow state: the open step, what is done, the holds on
//! Review, the inspection kept current, and when Review is owed again (`main`'s `SpendState`).
//! Holds no secret: the MuSig2 round is `Open`'s.

use faraday_kernel::{Edits, plain_at_lock};
use faraday_psbt::{Detail, Inspection, Level, Psbt, WarningKind};

use crate::fresh::Fresh;
use crate::kind::{Kind, Step, needed};
use crate::problem::{Cause, Problem};
use crate::review::{Stop, review_stop};
use crate::spend::{Signing, Spending};
use faraday_bip::keys::Fingerprint;
use faraday_port::Text;

/// What Review showed of an inspection: every warning but a MuSig2 nonce replaced, and the keys
/// that take part.
pub(crate) struct ReviewShown {
    warnings: Vec<(Level, WarningKind, Detail)>,
    keys: Vec<Fingerprint>,
}

/// A transaction being signed, with its flow's state.
pub struct Work {
    pub(crate) spend: Spending,
    /// The held file the spend was opened from; none for a PSBT that came another way.
    pub(crate) file: Option<faraday_kernel::FileId>,
    pub(crate) open: Option<Step>,
    pub(crate) done: [bool; 10],
    /// The holdable dangers held on Review (F136), passed to signing.
    pub(crate) held: Vec<WarningKind>,
    pub(crate) error: Option<Problem>,
    pub(crate) inspection: Inspection,
    /// The table of inputs and outputs Review draws, worked out with the inspection.
    pub(crate) table: crate::table::Table,
    /// Whether Review shows its table of inputs and outputs (Show the table, Hide the table).
    pub(crate) table_shown: bool,
    /// The finished transaction's hex while Finish shows it (Show the raw hex), worked out at
    /// the press.
    pub(crate) hex: Option<Text>,
    /// Whether a single key's Sign card shows its other forms.
    pub(crate) forms_open: bool,
    /// What the transaction's id is before and after signing, as Review and Txid state it.
    pub(crate) txid: crate::txid::TxidSays,
    /// The loaded wallet's keys of a wallet of several, as Review's key block draws them.
    pub(crate) key_rows: Vec<crate::register::KeyRow>,
    /// What the inspection is of: the PSBT and the session's edits.
    pub(crate) inspected: Option<(Psbt, Edits)>,
    pub(crate) signers: Vec<Fingerprint>,
    pub(crate) to_sign: Vec<Fingerprint>,
    pub(crate) in_file: Vec<Fingerprint>,
    pub(crate) failed: Vec<Fingerprint>,
    pub(crate) wallet: Option<usize>,
    /// The loaded wallet's name, and how many of the keys taking part are held here, as Your
    /// choices says them: kept in step by `refresh`, so that drawing only reads.
    pub(crate) wallet_name: Option<Text>,
    /// The loaded wallet's first addresses as Check lists them (receive 0/0 and 0/1, change
    /// 1/0), and the wallet they are of (none with no wallet): worked out when the wallet
    /// changes, read while drawing. Fewer than three where the wallet's could not all be derived.
    pub(crate) addresses: Vec<Text>,
    pub(crate) addresses_of: Option<faraday_kernel::WalletId>,
    pub(crate) held_here: usize,
    /// The keys taking part that this session holds, in the inspection's order: the Sign card
    /// names those still to sign (`main`'s `mine`).
    pub(crate) held_keys: Vec<Fingerprint>,
    /// The names of the keys taking part that this session holds, worked out with `held_keys`
    /// and read while drawing the rows of Signers and Collect.
    pub(crate) key_names: Vec<(Fingerprint, Text)>,
    /// The keys Signers and Collect list, a row each: the loaded wallet's keys in its order,
    /// else the keys taking part. Worked out with `held_keys`.
    pub(crate) listed_keys: Vec<Fingerprint>,
    /// The keys this session holds for their backup (the session's waiting keys), worked out with
    /// `held_keys`: while any key the spend uses is one, no key is marked "Signs here".
    pub(crate) backup_owed: Vec<Fingerprint>,
    /// The ways of a wallet with several, read against the transaction, as the Path step lists
    /// them: worked out in `refresh` when the session's keys or wallets change, read while
    /// drawing.
    pub(crate) ways: Vec<crate::paths::PathView>,
    /// The session's keys and wallets `ways` were worked out against.
    pub(crate) ways_for: Option<Edits>,
    /// The way chosen on the Path step: the signatures counted as needed are its keys'.
    pub(crate) way: Option<usize>,
    /// MuSig2's first round, a row per participant, as the Nonces step lists them: worked out
    /// in `refresh`, read while drawing.
    pub(crate) nonce_rows: Vec<crate::round::NonceRow>,
    pub(crate) steps: Vec<Step>,
    pub(crate) needed: usize,
    pub(crate) complete: bool,
    /// Why the transaction could not be finished, as Finish says it (`main`'s `finish_reason`).
    pub(crate) unfinished: Option<Cause>,
    pub(crate) opened: bool,
    pub(crate) refused: Option<Cause>,
    /// The signed PSBT, and the finished transaction, went to the Outbox.
    pub(crate) out_signed: bool,
    pub(crate) out_tx: bool,
    /// The names the spend's files went out under.
    pub(crate) out_names: crate::outbox::OutNames,
    /// The files the take-away's Write was pressed for: written once they leave the Outbox.
    pub(crate) writes: Vec<Text>,
    /// Collect's Scan a copy awaits the camera's answer; another spend's answer is dropped.
    pub(crate) scanning: bool,
    /// The held files Collect's pick asked for and not yet answered.
    pub(crate) taking: Vec<faraday_kernel::FileId>,
    /// The register sheet, while it is open.
    pub(crate) register: Option<crate::register::RegisterAsk>,
    pub(crate) reviewed: Option<Psbt>,
    /// The spend's nonce check, made in `update` and only read while drawing.
    pub(crate) nonce: Option<crate::nonces::Kept>,
    shown: Option<ReviewShown>,
}

plain_at_lock!(Work);

/// How round 1's press shares this device's nonce.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Share {
    /// No other participant's nonce is in: this device goes first.
    First,
    /// Another's is in.
    Next,
    /// This device's nonce on the transaction was made before a lock: a new one replaces it.
    Again,
}

impl Work {
    /// A spend opened on `spend`, worked out as `fresh` says; its open step is set by `settle`.
    pub(crate) fn opened_with(spend: Spending, fresh: Fresh) -> Work {
        let mut w = Work {
            refused: None,
            spend,
            file: None,
            open: None,
            done: [false; 10],
            held: Vec::new(),
            error: None,
            table: crate::table::Table::default(),
            table_shown: false,
            hex: None,
            forms_open: false,
            txid: fresh.txid,
            key_rows: Vec::new(),
            inspection: fresh.inspection.clone(),
            inspected: None,
            signers: Vec::new(),
            to_sign: Vec::new(),
            in_file: Vec::new(),
            failed: Vec::new(),
            wallet: None,
            wallet_name: None,
            addresses: Vec::new(),
            addresses_of: None,
            held_here: 0,
            held_keys: Vec::new(),
            key_names: Vec::new(),
            listed_keys: Vec::new(),
            backup_owed: Vec::new(),
            ways: Vec::new(),
            ways_for: None,
            way: None,
            nonce_rows: Vec::new(),
            steps: Vec::new(),
            needed: 1,
            complete: false,
            unfinished: None,
            opened: false,
            out_signed: false,
            out_tx: false,
            out_names: crate::outbox::OutNames::default(),
            writes: Vec::new(),
            scanning: false,
            taking: Vec::new(),
            register: None,
            reviewed: None,
            nonce: None,
            shown: None,
        };
        w.take(fresh);
        w.done[Step::Wallet.index()] = true;
        w
    }

    /// Moves only: keeps what `worked_out` made.
    pub(crate) fn take(&mut self, f: Fresh) {
        self.table = crate::table::Table::of(&f.inspection);
        self.table.name_outputs(f.pays);
        self.key_rows = f.key_rows;
        self.txid = f.txid;
        self.inspection = f.inspection;
        self.refused = f.refused;
        self.inspected = Some((f.psbt, f.edits));
        self.keep_signing(&f.signing);
        // Check was passed for another wallet, or none: owed again.
        if self.spend.wallet_id != f.wallet_id {
            self.done[Step::Check.index()] = false;
            // A way chosen is another wallet's: chosen again.
            self.done[Step::Path.index()] = false;
            self.way = None;
            self.ways_for = None;
            self.spend.wallet_id = f.wallet_id;
        }
        self.wallet = f.wallet;
        self.complete = f.unfinished.is_none() && !self.spend.nonce_hold;
        self.unfinished = f.unfinished;
    }

    pub(crate) fn keep_signing(&mut self, now: &Signing) {
        if self.signers != now.signers {
            // Another signature may finish it otherwise: the hex shown was of the one before.
            self.hex = None;
        }
        self.signers = now.signers.clone();
        self.to_sign = now.to_sign.clone();
        self.in_file = now.in_file.clone();
        self.failed = now.failed.clone();
    }

    /// Whether the inspection is of the PSBT as it is, with the session as it is.
    pub(crate) fn inspected_for(&self, edits: Edits) -> bool {
        self.inspected
            .as_ref()
            .is_some_and(|(p, e)| *e == edits && *p == self.spend.psbt)
    }

    /// Review is gone through for the PSBT as it is, and Check too where the wallet is known: a
    /// spend's files go to the Outbox only then.
    #[must_use]
    pub fn reviewed_now(&self) -> bool {
        self.reviewed.as_ref() == Some(&self.spend.psbt)
            && (self.wallet.is_none() || self.done[Step::Check.index()])
    }

    pub(crate) fn mark_reviewed(&mut self) {
        self.reviewed = Some(self.spend.psbt.clone());
        self.shown = Some(self.review_shown());
    }

    /// Review was gone through for `before`, the PSBT before this device signed it: it vouches for
    /// the signed one. What Review showed stays the baseline.
    pub(crate) fn carry_review(&mut self, before: &Psbt) {
        if self.reviewed.as_ref() == Some(before) {
            self.reviewed = Some(self.spend.psbt.clone());
        }
    }

    /// Review is owed again where the PSBT changed since it was gone through.
    pub(crate) fn review_lapse(&mut self) {
        if self
            .reviewed
            .as_ref()
            .is_some_and(|p| *p != self.spend.psbt)
        {
            self.reviewed = None;
        }
    }

    fn review_shown(&self) -> ReviewShown {
        ReviewShown {
            warnings: self
                .inspection
                .warnings
                .iter()
                // A round's own nonce moving is not something Review showed or held.
                .filter(|w| w.kind != WarningKind::MusigNonceReplaced)
                .map(|w| (w.level, w.kind.clone(), w.detail.clone()))
                .collect(),
            keys: self.inspection.participating_keys.clone(),
        }
    }

    /// Review is owed again where the inspection was made again and shows a warning (counted, with
    /// its detail) or a key Review never showed: the step is undone and nothing is held. The same
    /// warnings (as multisets) and keys leave Review as it was.
    pub(crate) fn review_lapse_inspection(&mut self) {
        let Some(before) = self.shown.as_ref() else {
            return;
        };
        let now = self.review_shown();
        fn same<T: PartialEq>(a: &[T], b: &[T]) -> bool {
            let mut rest: Vec<&T> = b.iter().collect();
            a.len() == b.len()
                && a.iter().all(|k| {
                    rest.iter()
                        .position(|r| *r == k)
                        .map(|i| rest.swap_remove(i))
                        .is_some()
                })
        }
        let keys = now.keys.iter().all(|k| before.keys.contains(k))
            && before.keys.iter().all(|k| now.keys.contains(k));
        if same(&now.warnings, &before.warnings) && keys {
            return;
        }
        self.shown = None;
        self.reviewed = None;
        self.done[Step::Transaction.index()] = false;
        self.held.clear();
        // Finish shows the hex only of a transaction reviewed as it stands.
        self.hex = None;
    }

    /// The first step of Review and Check not done yet, with its place in the steps (from 1):
    /// `None` once the spend is reviewed.
    #[must_use]
    pub fn review_owed(&self) -> Option<(Step, usize)> {
        if self.reviewed_now() {
            return None;
        }
        let owed = |n: Step| {
            (n == Step::Transaction && self.reviewed.as_ref() != Some(&self.spend.psbt))
                || (n == Step::Check && self.wallet.is_some() && !self.done[n.index()])
        };
        let i = self
            .steps
            .iter()
            .position(|&n| owed(n))
            .or_else(|| self.steps.iter().position(|&n| n == Step::Transaction))
            .unwrap_or(0);
        Some((
            self.steps.get(i).copied().unwrap_or(Step::Transaction),
            i + 1,
        ))
    }

    /// Collect is done and the spend complete: Finish opens, or Review first where it is owed.
    pub(crate) fn open_finish(&mut self) {
        self.done[Step::Collect.index()] = true;
        match self.review_owed() {
            None => self.open = Some(Step::Finish),
            Some((owed, place)) => {
                self.open = Some(owed);
                self.error = Some(Problem::FinishFirst(place));
            }
        }
    }

    /// Review's Continue: whether it stops, the reason then said as the error.
    pub(crate) fn stopped(&mut self) -> bool {
        let Some(why) = review_stop(&self.inspection, &self.held) else {
            return false;
        };
        self.error = Some(Problem::Stopped(why));
        true
    }

    /// The fee hold: the holdable dangers are held, only where a fee is what stops Review, on the
    /// inspection as it is now. Whether it held.
    pub(crate) fn hold(&mut self, edits: Edits) -> bool {
        if !self.inspected_for(edits) || review_stop(&self.inspection, &[]) != Some(Stop::HoldFirst)
        {
            return false;
        }
        self.held = self.inspection.holdable();
        true
    }

    /// Continue on `n`: it is done, Review's continue marks the PSBT reviewed, and the next step
    /// not done opens. False where Review's continue is stopped.
    pub(crate) fn continue_step(&mut self, n: Step) -> bool {
        if n == Step::Transaction && self.stopped() {
            return false;
        }
        self.done[n.index()] = true;
        if n == Step::Transaction {
            self.mark_reviewed();
        }
        self.open = self.steps.iter().copied().find(|s| !self.done[s.index()]);
        self.error = None;
        true
    }

    /// Whether round 1 still waits for another participant's nonce: the Nonces step takes the
    /// others' copies then.
    pub(crate) fn nonces_wanted(&self) -> bool {
        use crate::round::NonceIs;
        self.nonce_rows
            .iter()
            .any(|r| !r.here && r.is != NonceIs::In)
    }

    /// Whether this device's nonce is wanted on round 1, and how the press that shares it reads:
    /// a nonce made before a lock is replaced; else one is shared while this device's is not in
    /// and the others' are not all in (with all of theirs in, this device signs last in round 2
    /// and shares none).
    pub(crate) fn share(&self) -> Option<Share> {
        use crate::round::NonceIs;
        let mine = || self.nonce_rows.iter().filter(|r| r.here);
        let others = || self.nonce_rows.iter().filter(|r| !r.here);
        if mine().any(|r| r.is == NonceIs::Stale) {
            return Some(Share::Again);
        }
        let wanted = mine().any(|r| r.is == NonceIs::Waiting);
        if !wanted || others().all(|r| r.is == NonceIs::In) {
            return None;
        }
        Some(if others().any(|r| r.is == NonceIs::In) {
            Share::Next
        } else {
            Share::First
        })
    }

    /// The Path step's choice of way `k`: kept, and Path done, only for a way the transaction
    /// has aged enough for. Whether it was.
    pub(crate) fn choose_way(&mut self, k: usize) -> bool {
        if !self.ways.get(k).is_some_and(crate::paths::PathView::aged) {
            return false;
        }
        self.way = Some(k);
        self.error = None;
        true
    }

    /// Where a step before the one a press needs (never past Sign) is not done, opens it with the
    /// error that says so. `round_held`: this device holds a MuSig2 round. Whether it did.
    pub(crate) fn stop_at_undone_step(&mut self, round_held: bool) -> bool {
        let last = if !round_held && crate::kind::opens_round(&self.inspection) {
            Step::Nonces
        } else {
            Step::Sign
        };
        let before: Vec<Step> = self
            .steps
            .iter()
            .copied()
            .take_while(|&n| n != last && n != Step::Sign)
            .collect();
        if let Some(pos) = before.iter().position(|&n| !self.done[n.index()]) {
            self.open = Some(before[pos]);
            self.error = Some(Problem::FinishFirst(pos + 1));
            return true;
        }
        false
    }

    /// Keeps the spend in step with the session: its steps, needed signatures, and the open step.
    pub(crate) fn settle(&mut self, policy_kind: Option<(Kind, usize)>, checked: bool) {
        self.review_lapse();
        let (kind, needed) = policy_kind.unwrap_or((
            if self.inspection.participating_keys.len() > 1 {
                Kind::Multi(faraday_bip::policy::Wrapper::Wsh)
            } else {
                Kind::Single(faraday_bip::keys::ScriptType::NativeSegwit)
            },
            1,
        ));
        // A way chosen on Path needs its own keys' signatures, not the fewest of any way: a
        // recovery way of one key does not make a two-key primary need one.
        self.needed = self
            .way
            .and_then(|k| self.ways.get(k))
            .and_then(crate::paths::PathView::seeds)
            .unwrap_or(needed);
        self.steps = kind.steps();
        if self.wallet.is_some() && checked {
            self.done[Step::Check.index()] = true;
        }
        let stale = self.open.is_some_and(|o| !self.steps.contains(&o));
        if stale || !self.opened {
            self.open = self.steps.iter().copied().find(|s| !self.done[s.index()]);
            self.opened = true;
        }
    }

    /// The nonce check's hold is `held`: where it changed, a held spend is not finished and its
    /// files are taken back (their names are returned), and a lifted one is finished again. The
    /// names, and whether it was lifted.
    pub(crate) fn apply_nonce_hold(&mut self, held: bool) -> (Vec<Text>, bool) {
        let mut taken_back = Vec::new();
        if held == self.spend.nonce_hold {
            return (taken_back, false);
        }
        self.spend.nonce_hold = held;
        if held {
            self.spend.finished = None;
            self.hex = None;
            self.complete = false;
            // What this spend already put in the Outbox goes back.
            self.out_signed = false;
            self.out_tx = false;
            taken_back.extend(self.out_names.signed.take());
            taken_back.extend(self.out_names.tx.take());
            taken_back.extend(self.out_names.part.take());
            (taken_back, false)
        } else {
            self.complete = self.spend.finish().is_ok();
            (taken_back, self.complete)
        }
    }

    /// What a signing leaves open once it is worked out again.
    pub(crate) fn open_after_sign(&mut self) {
        if self.complete {
            self.done[Step::Collect.index()] = true;
            self.open = Some(self.review_owed().map_or(Step::Finish, |(n, _)| n));
        } else if self.steps.contains(&Step::Collect) {
            self.open = Some(Step::Collect);
        } else {
            self.open = Some(Step::Finish);
        }
    }

    /// Whether the open spend still holds `input`.
    #[must_use]
    pub fn spend_holds(&self, input: &Psbt) -> bool {
        self.spend.psbt == *input
    }

    /// Whether held file `f` may be another device's copy of the spend: a PSBT other than the
    /// file the spend was opened from, known by its name only where the spend came no such way (a
    /// move carried it). Its transaction is not known before it is read: Collect's
    /// own refusal says where it is another one.
    pub(crate) fn copy_of(&self, f: &faraday_kernel::session::FileView) -> bool {
        f.kind == faraday_kernel::session::FileKind::Psbt
            && self
                .file
                .map_or(f.name != self.spend.source, |own| own != f.id)
    }

    /// The keys this device has signed with that are not still to sign: the ones the Sign card
    /// and the Sign step's summary name as signed.
    pub(crate) fn signed_keys(&self) -> Vec<Fingerprint> {
        self.spend
            .signed_here
            .iter()
            .filter(|f| !self.to_sign.contains(f))
            .copied()
            .collect()
    }

    /// Whether the key `fp` signs here: the spend is not complete and no warning stops Sign, the
    /// key is held here and is one the spend uses with inputs it can sign, none of the keys the
    /// spend uses owes its backup (`waiting`), and the key has not signed here.
    #[must_use]
    pub fn signs_here(&self, fp: Fingerprint, waiting: &[Fingerprint]) -> bool {
        let keys = &self.inspection.participating_keys;
        !self.complete
            && !crate::review::sign_is_stopped(&self.inspection)
            && self.held_keys.contains(&fp)
            && self.to_sign.contains(&fp)
            && !self.spend.signed_here.contains(&fp)
            && keys.contains(&fp)
            && !keys.iter().any(|k| waiting.contains(k))
    }

    /// Whether a verified signature of the key `fp` is in the file: one counted on every open
    /// input, or one this device made that leaves the key nothing more to sign.
    pub(crate) fn signed_in_file(&self, fp: Fingerprint) -> bool {
        self.signers.contains(&fp)
            || (self.spend.signed_here.contains(&fp) && !self.to_sign.contains(&fp))
    }

    /// The outputs verified as change of the wallet spent, in output order: each one's place on
    /// the change chain and its address. Other outputs of the person's own (a receive address, a
    /// transfer) and an unverified claim of change are not change.
    pub(crate) fn verified_change(&self) -> impl Iterator<Item = (u32, &str)> {
        self.table.outputs.iter().filter_map(|row| match row.whose {
            crate::table::Whose::Own {
                change: true,
                index,
            } => Some((index, row.address.as_str())),
            _ => None,
        })
    }

    #[must_use]
    /// The number of signatures the wallet's policy needs.
    pub fn needed_for(policy: &faraday_bip::policy::WalletPolicy) -> usize {
        needed(policy)
    }
}
