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
use faraday_kernel::{Ctx, FlowFx, View, WalletId};
use faraday_keys::{Part, Reveal, fp_text};
use faraday_plan::codex32::{CHARSET, string_of};
use faraday_plan::{Answers, At, Mapped, Medium, What, Writing};
use faraday_port::bytes::Bytes;
use faraday_present::wallet_files::{ReadBack, codex32qr_png, seed_stick_name, seedqr_png};
use faraday_text::Text;

use crate::board::BoardPress;
use crate::codex32::rules::stick_name;
use crate::{BackUp, Refusal};

/// What a file of a seed on a stick holds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    Words,
    SeedQr,
    Passphrase,
    /// The codex32 string at this place of the character set, of the set with this threshold and
    /// identifier, as text or as its Codex32QR.
    Codex32 {
        at: usize,
        set: (u8, [u8; 4]),
        qr: bool,
    },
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

/// The seed and the string of a codex32 string kept as a file, and whether as its Codex32QR.
fn string_file(what: What) -> Option<(usize, usize, bool)> {
    let What::Written(w) = what else { return None };
    let (seed, at) = string_of(what).filter(|_| w.medium == Medium::File)?;
    Some((seed, at, w.writing == Writing::Codex32Qr))
}

/// The seed a secret file kept on a stick is of; none for any other file.
pub(crate) fn secret_file_seed(what: What) -> Option<usize> {
    let string = string_file(what).map(|(seed, _, _)| seed);
    what.seed_stick_file_seed().or(string)
}

/// The seed and the form of a file kept on a stick; none for what is neither a seed's words, SeedQR nor
/// passphrase.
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

/// The name `file`, which is `what` of the plan, is written as on its stick.
fn file_name(what: What, file: &HeldFor) -> Option<Text> {
    let fp = fp_text(file.seed);
    match file.form {
        Form::Codex32 { at, .. } => stick_name(what, &fp, at),
        _ => seed_stick_name(what, &fp),
    }
}

impl BackUp {
    /// Why the codex32 strings the plan keeps on sticks stop its Lock and write: the first that this
    /// session does not hold is typed in its item before (`main`'s `backup_stick_string_missing`).
    pub(crate) fn string_not_here(&self, view: &View<'_>) -> Option<Refusal> {
        let answers = self.answers();
        let mut strings = self.kept_mapped()?.stick_strings(answers).into_iter();
        strings.find_map(|(seed, j)| {
            let (form, index) = (answers.c32(seed)?, *CHARSET.get(j)?);
            let own = self.c32_own(seed, view);
            if own.is_some_and(|(key, _)| view.session.keys().holds_codex32(key, index)) {
                return None;
            }
            let share = Text::from_char(char::from(index.to_ascii_uppercase()));
            Some(Refusal::StringNotHere(share, form.id_text()))
        })
    }

    /// What a hold for `what` is held for; none for what is no seed's file, or whose key is not
    /// loaded.
    fn held_for(&self, what: What) -> Option<HeldFor> {
        let string = string_file(what).and_then(|(i, at, qr)| {
            let form = self.answers().c32(i).filter(|f| f.k >= 2)?;
            let set = (form.k, form.identifier);
            Some((i, Form::Codex32 { at, set, qr }))
        });
        let (i, form) = string.or_else(|| seed_file(what))?;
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
        let name = file_name(what, &file).unwrap_or_default();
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
        let (bytes, reads) = match file.form {
            Form::Words => (
                line(&keys.reveal(at, Reveal::BackupStick(Part::Words)))?,
                None,
            ),
            Form::Passphrase => (
                line(&keys.reveal(at, Reveal::BackupStick(Part::Passphrase)))?,
                None,
            ),
            Form::SeedQr => {
                let (code, words) =
                    keys.seedqr_matrix(cx.compute, at, false, Reveal::BackupStick(Part::SeedQr))?;
                let png = seedqr_png(cx.compute, &code, words, &fp);
                (png, Some(ReadBack::Seed(fp)))
            }
            Form::Codex32 { at: j, qr, .. } => {
                // The key's own string, and only while its set is the plan's.
                let (seed, ..) = string_file(what)?;
                let (at, _) = self.c32_own(seed, &cx.view)?;
                let index = *CHARSET.get(j)?;
                let string = keys.codex32_string(at, index, Reveal::BackupStick(Part::Codex32))?;
                if qr {
                    let png = codex32qr_png(cx.compute, &string, index)?;
                    (png, Some(ReadBack::Codex32(fp, index)))
                } else {
                    (line(&string)?, None)
                }
            }
        };
        let consent = Consent::held(cx.compute, hold, bytes.expose().as_slice());
        let put = PutOutbox {
            name: file_name(what, &file)?,
            bytes,
            admit: Admit::Held(consent),
        };
        Some((put, reads))
    }
}
