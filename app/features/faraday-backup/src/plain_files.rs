//! **Save without encryption?** in Back up (`docs/BACKUP-FLOW.md` §17.12 item 6, F129; `main`'s
//! `backup_change_plain` and `backup_lock_plain`): a seed's words, SeedQR or passphrase kept as a file on
//! a stick at a place asks for the person's hold, once for that file. It is asked at the drop that puts
//! the file on the plan, whose Cancel puts the plan back; and at Lock and write, one file at a time and
//! before anything is made, for each file no drop was held for, whose Cancel stops the lock.
//!
//! The hold itself is kept (`HoldDone`), by what it was held for: the file is made, and its way into
//! the Outbox from it (`Consent`), only at Lock and write. It goes with the file's place on the plan, with
//! its key, with the wallet's backup and at a lock.

use faraday_bip::bip39::Language;
use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{Admit, Consent, PutOutbox};
use faraday_kernel::{Ctx, FlowFx, WalletId};
use faraday_keys::{Part, Reveal, fp_text};
use faraday_plan::{Answers, At, Mapped, What};
use faraday_port::bytes::Bytes;
use faraday_present::wallet_files::{ReadBack, seed_stick_name, seedqr_png};
use faraday_text::Text;

use crate::board::BoardPress;
use crate::{BackUp, Refusal};

/// What a file of a seed on a stick holds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    Words,
    SeedQr,
    Passphrase,
}

/// The one file a hold is for: no other file takes it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct HeldFor {
    wallet: WalletId,
    seed: Fingerprint,
    form: Form,
}

/// The hold asked for, while it is.
pub(crate) struct PlainAsk {
    file: HeldFor,
    /// The file's name.
    pub(crate) name: Text,
    /// The place whose stick it goes on.
    pub(crate) place: usize,
    then: Then,
}

/// What waits for the hold.
enum Then {
    /// Lock and write.
    Lock,
    /// A drop on the board: what Cancel puts back.
    Drop(Box<Before>),
}

/// The plan as it was before a press on the board.
struct Before {
    answers: Answers,
    /// The edits noted by then, of which the press's own are the last.
    edits: usize,
    /// What the board had added last.
    added: Option<(At, What)>,
}

/// A press on the sheet.
#[derive(faraday_kernel::Public, Copy, PartialEq, Eq)]
pub enum PlainPress {
    /// The hold, held to its end.
    Hold,
    /// **Cancel**, or the sheet closed.
    Cancel,
}

/// The seed and the form of a file kept on a stick; none for what is no secret of a seed.
fn seed_file(what: What) -> Option<(usize, Form)> {
    let form = if what.is_seed_qr_file() {
        Form::SeedQr
    } else if what.words_file_seed().is_some() {
        Form::Words
    } else {
        Form::Passphrase
    };
    Some((what.seed_stick_file_seed()?, form))
}

impl BackUp {
    /// What a hold for `what` is held for; none for what is no seed's file, or whose key is not
    /// loaded.
    fn held_for(&self, what: What) -> Option<HeldFor> {
        let (i, form) = seed_file(what)?;
        self.shape().seeds.get(i).filter(|s| s.here)?;
        Some(HeldFor {
            wallet: self.wallet()?,
            seed: self.fingerprint_of(i)?,
            form,
        })
    }

    /// The seeds' files `mapped` keeps on sticks at places, each once, with the first place.
    fn plain_files(&self, mapped: &Mapped) -> Vec<(usize, What, HeldFor)> {
        let mut all: Vec<(usize, What, HeldFor)> = Vec::new();
        for spot in &mapped.map {
            let At::Stick(p, _) = spot.at else { continue };
            for (what, _) in &spot.holds {
                if let Some(file) = self.held_for(*what)
                    && !all.iter().any(|(_, _, f)| *f == file)
                {
                    all.push((p, *what, file));
                }
            }
        }
        all
    }

    /// A hold for a file that is on no stick of the plan any more, or whose key left, goes.
    pub(crate) fn holds_prune(&mut self) {
        let files = self.kept_mapped().map(|m| self.plain_files(m));
        let files = files.unwrap_or_default();
        self.plain_holds_keep(|held| files.iter().any(|(_, _, f)| f == held));
    }

    /// Asks for the hold of the first seed's file on the plan that has none, of those `asked` takes.
    /// Whether it does.
    fn plain_ask(&mut self, then: Then, asked: impl Fn(&HeldFor) -> bool) -> bool {
        let files = self.kept_mapped().map(|m| self.plain_files(m));
        let mut files = files.into_iter().flatten();
        let next = files.find(|(_, _, f)| self.plain_hold(f).is_none() && asked(f));
        let Some((place, what, file)) = next else {
            return false;
        };
        let name = seed_stick_name(what, &fp_text(file.seed)).unwrap_or_default();
        self.set_plain_asked(Some(PlainAsk {
            file,
            name,
            place,
            then,
        }));
        true
    }

    /// A press on the board. One that puts a seed's file on a stick asks for its hold, as `main`'s
    /// change of the plan does; a ready plan's files are asked for at Lock and write.
    pub(crate) fn board_pressed(&mut self, press: BoardPress, cx: &Ctx<'_>) -> Option<Refusal> {
        let before = Before {
            answers: self.answers().clone(),
            edits: self.edits().len(),
            added: self.added(),
        };
        let refusal = self.board_press(press, cx);
        if !matches!(press, BoardPress::Plan(_)) && before.answers != *self.answers() {
            self.drop_asks(Box::new(before), cx);
        }
        refusal
    }

    /// Costs a map of the plan `before`. The hold of the next file the plan keeps on a stick and
    /// `before` did not.
    fn drop_asks(&mut self, before: Box<Before>, cx: &Ctx<'_>) {
        let had = Mapped::of(cx.compute, self.kept_shape(), &before.answers);
        let had = self.plain_files(&had);
        let new = |f: &HeldFor| !had.iter().any(|(_, _, h)| h == f);
        self.plain_ask(Then::Drop(before), new);
    }

    /// Lock and write pressed: the hold of each seed's file that has none is asked for first; then the
    /// vaults are.
    pub(crate) fn lock_press(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<BackUp>, Refusal> {
        if let Some(why) = self.lock_refusal(&cx.view) {
            return Err(why);
        }
        if let Some(what) = self.no_seedqr(cx) {
            return Err(Refusal::FileNotMade(self.file_label(what)));
        }
        if self.plain_ask(Then::Lock, |_| true) {
            return Ok(FlowFx::<BackUp>::none());
        }
        self.lock_and_write(cx)
    }

    /// A press on the sheet: the hold is kept for its file and what waited goes on, or nothing of it
    /// is done. A press no hold sent changes nothing.
    pub(crate) fn plain_press(&mut self, press: PlainPress, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        let Some(ask) = self.take_plain_asked() else {
            return none;
        };
        match press {
            PlainPress::Hold => {
                let Some(hold) = cx.hold() else {
                    self.set_plain_asked(Some(ask));
                    return none;
                };
                self.plain_held(ask.file, hold);
                match ask.then {
                    Then::Lock => match self.lock_press(cx) {
                        Ok(fx) => fx,
                        Err(why) => none.note(why),
                    },
                    Then::Drop(before) => {
                        self.drop_asks(before, cx);
                        none
                    }
                }
            }
            PlainPress::Cancel => {
                if let Then::Drop(before) = ask.then {
                    self.edits_back(before.edits, before.added);
                    // What the drop would let its place see goes with it.
                    self.board_mut().sees = None;
                    self.board_change(cx, &|a, _| *a = before.answers.clone());
                    self.board_refresh(cx);
                }
                none
            }
        }
    }

    /// The first SeedQR the plan keeps on a stick of words that make none: SeedQR numbers the English
    /// list.
    fn no_seedqr(&self, cx: &Ctx<'_>) -> Option<What> {
        let keys = cx.view.session.keys();
        let english = |f: &HeldFor| {
            keys.find(f.seed)
                .is_some_and(|k| k.language == Language::English)
        };
        let files = self.kept_mapped().map(|m| self.plain_files(m));
        let mut files = files.into_iter().flatten();
        let none = files.find(|(_, _, f)| f.form == Form::SeedQr && !english(f));
        none.map(|(_, what, _)| what)
    }

    /// Costs, for a SeedQR, a parse of the words, a QR encoding and a PNG; a hash of the file. The file
    /// of a seed that `what` is, with its name and what the hold held for it lets it out with (`main`'s
    /// `seed_stick_bytes`); none without that hold, or where the key has no such part.
    pub(crate) fn plain_file(
        &self,
        what: What,
        cx: &Ctx<'_>,
    ) -> Option<(PutOutbox, Option<ReadBack>)> {
        let file = self.held_for(what)?;
        let hold = self.plain_hold(&file)?;
        let keys = cx.view.session.keys();
        let at = keys.position(file.seed)?;
        let fp = fp_text(file.seed);
        let line = |text: &str| {
            // Sized first so that no copy is left behind by a reallocation.
            let mut line = Vec::with_capacity(text.len() + 1);
            line.extend_from_slice(text.as_bytes());
            line.push(b'\n');
            (line.len() > 1).then(|| Bytes::new(line))
        };
        let bytes = match file.form {
            Form::Words => line(&keys.reveal(at, Reveal::BackupStick(Part::Words)))?,
            Form::Passphrase => line(&keys.reveal(at, Reveal::BackupStick(Part::Passphrase)))?,
            Form::SeedQr => {
                let why = Reveal::BackupStick(Part::SeedQr);
                let (code, words) = keys.seedqr_matrix(cx.compute, at, false, why)?;
                seedqr_png(cx.compute, &code, words, &fp)
            }
        };
        let consent = Consent::held(cx.compute, hold, bytes.expose().as_slice());
        let put = PutOutbox {
            name: seed_stick_name(what, &fp)?,
            bytes,
            admit: Admit::Held(consent),
        };
        let reads = (file.form == Form::SeedQr).then_some(ReadBack::Seed(fp));
        Some((put, reads))
    }
}
