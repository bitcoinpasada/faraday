//! The Krux code item's work: Make the code (the container's Continue, and Enter on the field),
//! the draw, the seal inside the key store, the pair put in the Outbox, Check my code, Scan my copy
//! and Not on Paper. A job's late answer (after Back, a stick, the item closed or a lock) is
//! dropped by its ticket.

use faraday_kernel::session::{
    CheckKef, Draw, KefId, KefRefusal, NoRandomness, OpenFailure, PlacedPair, SealFailure,
    SealFrom, SealKef,
};
use faraday_kernel::{Ctx, FlowFx, FlowMsg, KeyId, ScanFor, Ticket, View};
use faraday_plan::Item;
use faraday_port::bytes::Bytes;
use faraday_present::kef_code::{Check, Made, Toast};
use faraday_present::kef_options::IdChoice;

use super::{Code, Said};
use crate::{BackUp, KefMsg, Out, Own, Refusal};

/// What the container's Continue does on an open Krux code item.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum KefOnward {
    /// **Make the code**: no code is made of the seed yet.
    Make,
    /// **Check**: Check my code asks the passphrase.
    Check,
    /// The item goes on.
    Item,
}

fn lift(m: KefMsg) -> FlowMsg<crate::Step, Own> {
    FlowMsg::Own(Own::Kef(m))
}

impl BackUp {
    /// The seed of the open Krux code item.
    pub(crate) fn open_kef(&self) -> Option<usize> {
        self.kef().seed()
    }

    /// The loaded key of seed `i`, whose words the code is made of, inside the key store.
    fn kef_key(&self, i: usize, view: &View<'_>) -> Option<KeyId> {
        let fp = self.fingerprint_of(i)?;
        view.session
            .key_ids()
            .into_iter()
            .find(|&id| view.session.key(id).is_some_and(|k| k.fingerprint == fp))
    }

    /// Whether seed `i`'s code is on Paper at some place.
    pub(crate) fn kef_on_paper(&self, i: usize) -> bool {
        self.mapped()
            .is_some_and(|m| faraday_plan::kef_paper_on(m, i))
    }

    /// Whether seed `i`'s code is checked by scanning its drawn copy first: it is made, on Paper,
    /// not yet scanned and a camera is listed. Then **Scan my copy** stands where Check my code
    /// would, and a copy that reads as the code asks its passphrase (`main`'s `KefAct::Check`
    /// refused on Paper with a camera).
    pub(crate) fn kef_scans_first(&self, i: usize, view: &View<'_>) -> bool {
        self.kef().code(i).is_some()
            && self.kef_on_paper(i)
            && !self.kef().scanned(i)
            && !view.facts.cameras.is_empty()
    }

    /// What the Continue does on the open item, when it is a Krux code's.
    pub(crate) fn kef_onward(&self) -> Option<KefOnward> {
        let i = self.open_kef()?;
        let kef = self.kef();
        Some(if kef.check().asking() {
            KefOnward::Check
        } else if kef.code(i).is_none() {
            KefOnward::Make
        } else {
            KefOnward::Item
        })
    }

    /// Why the Continue on the open Krux code item is refused, the reason the container draws at
    /// its foot: Make the code wants the passphrase typed twice alike, one Faraday writes a code
    /// under; Check wants the passphrase typed. With a stick in neither has a reason yet: its press
    /// opens the Pull sheet, and is made again once the stick is out.
    pub(crate) fn kef_refusal(&self, view: &View<'_>) -> Option<Refusal> {
        let kef = self.kef();
        if self.kef_waits(view) {
            return None;
        }
        match self.kef_onward()? {
            KefOnward::Item => None,
            KefOnward::Make if kef.options.options().problem().is_some() => {
                Some(Refusal::KefOptions(kef.options.options().problem()?))
            }
            KefOnward::Make if kef.pass.differ() => Some(Refusal::KefPassphrasesDiffer),
            KefOnward::Make
                if !kef.pass.ready()
                    || !faraday_keys::kef::writable_passphrase(kef.pass.secret().as_str()) =>
            {
                Some(Refusal::KefPassphrase)
            }
            KefOnward::Check if kef.check_pass.is_empty() => Some(Refusal::KefCheckEmpty),
            KefOnward::Make | KefOnward::Check => None,
        }
    }

    /// Whether the open Krux code item's Continue makes or checks the code: what takes the
    /// passphrase, so it needs the stick out.
    pub(crate) fn kef_needs_no_stick(&self) -> bool {
        matches!(self.kef_onward(), Some(KefOnward::Make | KefOnward::Check))
    }

    /// Whether that Continue waits for a stick to be pulled.
    fn kef_waits(&self, view: &View<'_>) -> bool {
        self.kef_needs_no_stick() && view.facts.stick_in()
    }

    /// The Continue on the open Krux code item: Make the code, or Compare. With a stick in it does
    /// nothing here: the device holds the press under the Pull sheet.
    pub(crate) fn kef_forward(&mut self, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        if self.kef_waits(&cx.view) {
            return FlowFx::<BackUp>::none();
        }
        match self.kef_onward() {
            Some(KefOnward::Make) => self.kef_make(),
            Some(KefOnward::Check) => self.kef_compare(cx),
            Some(KefOnward::Item) | None => FlowFx::<BackUp>::none(),
        }
    }

    /// Make the code (the passphrase already let through by `kef_refusal`): the draw for the IV and
    /// the count's change (`compute.rs:729-757` on `main`).
    fn kef_make(&mut self) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        let kef = self.kef_mut();
        if kef.sealing() {
            return none;
        }
        let options = kef.options.options();
        let Some(spec) = faraday_codec::kef::spec_of(options.version) else {
            kef.said = Some(Said::Refused);
            return none;
        };
        kef.said = None;
        let ticket = kef.draw.begin();
        none.change(
            Draw {
                what: "kef code",
                n: spec.iv_len() + options.id.random() + 4,
            },
            ticket,
            |ticket, got| lift(KefMsg::Drawn { ticket, got }),
        )
    }

    /// The bytes came: the IV, a random id's own and the number a public id's count change is taken
    /// from. The code is sealed from the seed's words inside the key store, with the options
    /// chosen; its id is their fingerprint unless another was.
    fn kef_drawn(
        &mut self,
        ticket: Ticket,
        got: Result<Bytes, NoRandomness>,
        cx: &Ctx<'_>,
    ) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        let Some(i) = self.open_kef() else {
            return none;
        };
        let key = self.kef_key(i, &cx.view);
        let kef = self.kef_mut();
        if !kef.draw.take(ticket) {
            return none;
        }
        let Some(key) = key else {
            kef.said = Some(Said::NoKey);
            return none;
        };
        let options = kef.options.options();
        let version = options.version;
        let iv_len = faraday_codec::kef::spec_of(version).map_or(0, |s| s.iv_len());
        let Ok(bytes) = got else {
            kef.said = Some(Said::NoRandom);
            return none;
        };
        let drawn = bytes.expose();
        let Some((iv, rest)) = drawn.split_at_checked(iv_len) else {
            kef.said = Some(Said::NoRandom);
            return none;
        };
        let Some((fresh, number)) = rest.split_at_checked(options.id.random()) else {
            kef.said = Some(Said::NoRandom);
            return none;
        };
        let Ok(number) = <[u8; 4]>::try_from(number).map(u32::from_be_bytes) else {
            kef.said = Some(Said::NoRandom);
            return none;
        };
        let changed = faraday_keys::kef::count_with_change(options.count, number);
        let (id, count) = match options.id {
            IdChoice::Random(_) => (KefId::Bytes(fresh.to_vec()), options.count),
            IdChoice::Label(l) => (KefId::Bytes(l.as_bytes().to_vec()), changed),
            // This form offers the words' own fingerprint alone, worked out in the key store.
            IdChoice::Fingerprint(_) | IdChoice::WordsFingerprint => {
                (KefId::WordsFingerprint, changed)
            }
        };
        let ticket = kef.seal.begin();
        none.change(
            SealKef {
                passphrase: kef.pass.job_copy(),
                from: SealFrom::Key(key),
                version,
                id,
                count,
                iv: iv.to_vec(),
            },
            ticket,
            |ticket, got| lift(KefMsg::Sealed { ticket, got }),
        )
    }

    /// The seal's answer: the code is kept for the seed, its passphrase wiped, and its picture and
    /// `.kef` file are put in the Outbox through the session's rule.
    fn kef_sealed(
        &mut self,
        ticket: Ticket,
        got: Result<Vec<u8>, SealFailure>,
        cx: &Ctx<'_>,
    ) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        let Some(i) = self.open_kef() else {
            return none;
        };
        let kef = self.kef_mut();
        if !kef.seal.take(ticket) {
            return none;
        }
        let bytes = match got {
            Ok(bytes) => bytes,
            Err(SealFailure::Sealing(_)) => {
                kef.said = Some(Said::Refused);
                return none;
            }
            Err(SealFailure::Refused(KefRefusal::Stick)) => {
                kef.said = Some(Said::Stick);
                return none;
            }
            Err(SealFailure::Refused(KefRefusal::NoKey | KefRefusal::NotOffered)) => {
                kef.said = Some(Said::NoKey);
                return none;
            }
            Err(SealFailure::Refused(_)) => {
                kef.said = Some(Said::Held);
                return none;
            }
            Err(SealFailure::Stopped) => return none,
        };
        let sealed = faraday_keys::kef::unwrap(&bytes);
        let (version, count) = sealed.as_ref().map_or(
            (
                faraday_keys::kef::DEFAULT_VERSION,
                faraday_keys::kef::DEFAULT_COUNT,
            ),
            |e| (e.version, e.count),
        );
        let options = kef.options.options();
        let low = options.low && options.low_offered();
        let qr = faraday_present::kef_code::picture(cx.compute, &bytes, version, low);
        let put = faraday_present::kef_code::pair(
            false,
            sealed.as_ref().ok(),
            &bytes,
            qr.as_ref(),
            (version, count),
            cx.compute,
        );
        kef.codes.retain(|c| c.seed != i);
        kef.codes.push(Code {
            seed: i,
            made: Made::new(qr, version, count, bytes),
            scanned: false,
        });
        kef.pass = faraday_pass_field::State::pair(
            faraday_pass_field::Kind::KefMake,
            faraday_pass_field::Where::KefMake,
        );
        kef.check = Check::Idle;
        kef.copying = false;
        let ticket = kef.save.begin();
        none.change(put, ticket, |ticket, got| {
            lift(KefMsg::Saved { ticket, got })
        })
    }

    /// The Outbox's answer: a toast names the picture's placed name, or says the code is not in
    /// the Outbox.
    fn kef_saved(
        &mut self,
        ticket: Ticket,
        got: Result<PlacedPair, faraday_keys::Refusal>,
    ) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        if !self.kef_mut().save.take(ticket) {
            return none;
        }
        none.note(Toast::of(got))
    }

    /// Check my code: the code made is opened under the passphrase typed again and compared with
    /// the seed's words inside the key store (`CheckKef`), which give a yes or a no.
    fn kef_compare(&mut self, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        let Some(i) = self.open_kef() else {
            return none;
        };
        let key = self.kef_key(i, &cx.view);
        let kef = self.kef_mut();
        if !kef.check.asking() || kef.compare.live() {
            return none;
        }
        let Some(envelope) = kef
            .code(i)
            .and_then(|m| faraday_keys::kef::unwrap(m.wire()).ok())
        else {
            return none;
        };
        let Some(key) = key else {
            kef.said = Some(Said::NoKey);
            return none;
        };
        let forms = faraday_keys::kef::reading_passphrases(kef.check_pass.secret().as_str())
            .into_iter()
            .map(|z| Bytes::new(z.to_vec()))
            .collect();
        kef.check = Check::Comparing;
        let ticket = kef.compare.begin();
        none.change(
            CheckKef {
                envelope,
                forms,
                key,
            },
            ticket,
            |ticket, got| lift(KefMsg::Compared { ticket, got }),
        )
    }

    /// The open of Check my code answered: Checked ends the item, unless a drawn copy on Paper is
    /// still to be scanned with the `camera` listed.
    fn kef_compared(&mut self, ticket: Ticket, got: Result<bool, OpenFailure>, camera: bool) {
        let Some(i) = self.open_kef() else {
            return;
        };
        let kef = self.kef_mut();
        if !kef.compare.take(ticket) || kef.check != Check::Comparing {
            return;
        }
        kef.check = match got {
            Ok(true) => Check::Checked,
            Ok(false) => Check::Other,
            Err(_) => Check::Failed,
        };
        if kef.check == Check::Checked {
            kef.check_pass = faraday_pass_field::State::new(
                faraday_pass_field::Kind::KefMake,
                faraday_pass_field::Where::KefCheck,
            );
        }
        self.kef_mark(i, camera);
    }

    /// Seed `i`'s item is done once its code is checked and, on Paper, its drawn copy scanned
    /// where a `camera` is listed: with none the copy reads Not scanned and is not waited for.
    fn kef_mark(&mut self, i: usize, camera: bool) {
        let checked = self.kef().check() == Check::Checked && self.kef().code(i).is_some();
        let done = checked && (!self.kef_on_paper(i) || self.kef().scanned(i) || !camera);
        let marks = self.marks_mut();
        if done && !marks.kef.contains(&i) {
            marks.kef.push(i);
        }
        self.remark();
    }

    /// The drawn copy, scanned: read as the code's base43 text, it is these very bytes or it is
    /// not this code. Nothing scanned here is loaded or filed.
    pub(crate) fn kef_scanned(&mut self, code: &[u8], camera: bool) {
        let Some(i) = self.open_kef() else {
            return;
        };
        let same = self.kef().code(i).is_some_and(|m| {
            faraday_codec::kef::recognize(code.trim_ascii())
                .is_some_and(|f| f.bytes.to_vec() == m.wire())
        });
        self.kef_copied(i, same, camera);
    }

    /// A copy was read, `same` where it is seed `i`'s code: it counts as scanned, or it is not
    /// this code.
    fn kef_copied(&mut self, i: usize, same: bool, camera: bool) {
        let kef = self.kef_mut();
        if !same {
            kef.said = Some(Said::NotThisCode);
            return;
        }
        kef.said = None;
        if let Some(c) = kef.codes.iter_mut().find(|c| c.seed == i) {
            c.scanned = true;
        }
        if kef.check != Check::Checked {
            // The passphrase is asked afresh, on a field wiped and with its eye closed, as Check
            // my code's own answer leaves it.
            kef.check_pass = faraday_pass_field::State::new(
                faraday_pass_field::Kind::KefMake,
                faraday_pass_field::Where::KefCheck,
            );
            kef.compare.forget();
            kef.check = Check::Asking;
        }
        self.kef_mark(i, camera);
    }

    /// The pass part's message for one of the item's two fields.
    fn kef_pass(
        &mut self,
        check: bool,
        msg: faraday_pass_field::Msg,
        cx: &Ctx<'_>,
    ) -> FlowFx<BackUp> {
        let kef = self.kef_mut();
        // A field takes keys only while it is drawn.
        let drawn = if check {
            kef.check.asking()
        } else {
            !kef.sealing() && kef.seed.is_some_and(|i| kef.code(i).is_none())
        };
        if !drawn {
            return FlowFx::<BackUp>::none();
        }
        let field = if check {
            &mut kef.check_pass
        } else {
            &mut kef.pass
        };
        let fx = faraday_pass_field::update(field, msg, cx);
        if check {
            fx.lift(|m| lift(KefMsg::CheckPass(m)), |never| match never {})
        } else {
            fx.lift(|m| lift(KefMsg::Pass(m)), |never| match never {})
        }
    }

    /// What the open Krux code item takes.
    pub(crate) fn kef_own(&mut self, m: KefMsg, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        let Some(i) = self.open_kef() else {
            return none;
        };
        let camera = !cx.view.facts.cameras.is_empty();
        match m {
            KefMsg::Pass(msg) => return self.kef_pass(false, msg, cx),
            KefMsg::CheckPass(msg) => return self.kef_pass(true, msg, cx),
            KefMsg::Drawn { ticket, got } => return self.kef_drawn(ticket, got, cx),
            KefMsg::Sealed { ticket, got } => return self.kef_sealed(ticket, got, cx),
            KefMsg::Saved { ticket, got } => return self.kef_saved(ticket, got),
            KefMsg::Compared { ticket, got } => self.kef_compared(ticket, got, camera),
            KefMsg::Scanned(text) => self.kef_scanned(text.as_str().as_bytes(), camera),
            // On Paper with a camera the drawn copy is scanned first, and its scan asks the
            // passphrase.
            KefMsg::Check if self.kef_scans_first(i, &cx.view) => {}
            KefMsg::Check => {
                let kef = self.kef_mut();
                if kef.code(i).is_some() && kef.check == Check::Idle {
                    kef.check = Check::Asking;
                }
            }
            KefMsg::Skip => {
                let kef = self.kef_mut();
                kef.check_pass = faraday_pass_field::State::new(
                    faraday_pass_field::Kind::KefMake,
                    faraday_pass_field::Where::KefCheck,
                );
                kef.compare.forget();
                if kef.check != Check::Checked {
                    kef.check = Check::Idle;
                }
            }
            KefMsg::Copy => {
                let kef = self.kef_mut();
                let fits = kef
                    .code(i)
                    .and_then(Made::picture)
                    .is_some_and(|q| q.size() <= faraday_present::kef_code::BY_HAND_MAX_SIDE);
                if fits {
                    kef.copying = !kef.copying;
                }
            }
            KefMsg::Mark(b) => self.kef_mut().pin = b,
            KefMsg::Rows(r) => {
                let kef = self.kef_mut();
                kef.by_rows = r;
                kef.pin = 0;
            }
            // Only a code on Paper has a drawn copy to scan, and only with a camera listed.
            KefMsg::Scan => {
                if self.kef_scans_first(i, &cx.view) {
                    return none.out(Out::Scan(ScanFor::CheckKef));
                }
            }
            // Practice's sample is the code made here, so there is nothing to compare.
            KefMsg::OwnCode => {
                if cx.view.mode.samples.is_some() && self.kef_scans_first(i, &cx.view) {
                    self.kef_copied(i, true, camera);
                }
            }
            KefMsg::NotOnPaper => {
                if self.past_lock() || !self.kef_on_paper(i) || self.quick().is_some() {
                    return none;
                }
                let answers = faraday_plan::kef_not_on_paper(self.shape(), self.answers(), i);
                self.set_answers(answers, cx);
                self.kef_mark(i, camera);
            }
            // Make another: the code made is forgotten here (its files stay in the Outbox) and the
            // first step is back.
            KefMsg::Another => {
                if self.kef().working() {
                    return none;
                }
                let kef = self.kef_mut();
                kef.codes.retain(|c| c.seed != i);
                kef.put_away();
                let marks = self.marks_mut();
                marks.kef.retain(|&s| s != i);
                self.remark();
            }
            KefMsg::Options(on) => {
                let offered = self.kef_options_offered(i);
                self.kef_mut().options_open = on && offered;
            }
            KefMsg::Option(_) | KefMsg::OptionKey(..) if !self.kef().options_open => {}
            KefMsg::Option(p) => {
                let plain = self.kef_plain(i, &cx.view);
                self.kef_mut().options.press(p, plain, cx);
            }
            KefMsg::OptionKey(f, t) => {
                let msg = faraday_text_field::Msg::Key(t.key);
                self.kef_mut().options.field(f, msg, cx);
            }
            KefMsg::Ended => {}
        }
        none
    }

    /// Whether **Options** is offered on seed `i`'s item: before its code is made, with no seal
    /// under way.
    pub(crate) fn kef_options_offered(&self, i: usize) -> bool {
        self.kef().code(i).is_none() && !self.kef().sealing()
    }

    /// The bytes of seed `i`'s words, which the code holds.
    pub(crate) fn kef_plain(&self, i: usize, view: &View<'_>) -> usize {
        self.fps
            .get(i)
            .and_then(|&fp| crate::shape::kept_key(view, fp))
            .and_then(|k| k.word_count)
            .map_or(0, |n| usize::from(n) * 4 / 3)
    }

    /// A stick arrived: the typed passphrases are wiped and the jobs dropped, as the Krux tool
    /// does (`main`'s `pass_field::stick_arrived`). With nothing typed and no job out there is
    /// nothing to drop, so Check my code opened with the stick in stands as the stick goes.
    pub(crate) fn kef_stick(&mut self) {
        if self.kef().typed() || self.kef().working() {
            self.kef_mut().put_away();
        }
    }

    /// Whether `item` is the open Krux code item's.
    pub(crate) fn is_kef(item: Option<Item>) -> Option<usize> {
        match item? {
            Item::KefCode(i) => Some(i),
            _ => None,
        }
    }
}
