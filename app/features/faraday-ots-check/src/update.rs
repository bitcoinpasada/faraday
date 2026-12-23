use faraday_crypto::work::Compute;
use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Effects, Ending, FileId, FlowFx, Onward, Public, ScanFor,
    StepFlow, Steps, Ticket, View,
    session::{
        FileKind, FileView, HeldDigest, HeldHash, HeldIsDigest, ProofFile, ReadTimestamp, TakeFile,
        TimestampFile,
    },
};
use faraday_ots::{HashOp, Proof};
use faraday_port::Text;
use faraday_port::bytes::Bytes;

use crate::read::{
    HashName, JOB_BYTES, Why, header_bytes, hex_of, hex_text_digest, network_of, parse_header,
    shown, unhex,
};
use crate::state::{Field, FileGiven, HeaderGiven, Named, ProofGiven, Verdict, Which};
use crate::{HASH, Msg, OtsCheck, Out, Own};

/// The flow's steps, in order.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// The step for the proof.
    Proof,
    /// The step for the file.
    File,
    /// The step for the block header.
    Header,
    /// The step that shows the result.
    Result,
}

const ORDER: [Step; 4] = [Step::Proof, Step::File, Step::Header, Step::Result];

/// Why a step or a message is refused.
#[derive(Public)]
pub enum Refusal {
    /// A file is being read or hashed.
    Busy,
    /// The file chosen is no longer held.
    FileGone,
    /// The file chosen may hold a secret and is not offered.
    Secret,
}

/// The value an answered step shows in Your choices.
#[derive(Public)]
pub enum Answer {
    /// Where a value came from.
    Named(Named),
    /// How the result stands.
    Verdict(Verdict),
}

impl OtsCheck {
    fn index(step: Step) -> usize {
        ORDER.iter().position(|s| *s == step).unwrap_or(0)
    }

    /// Moves on to the next card that is not filled, or to the Result.
    fn advance(&mut self, from: Step) {
        self.typing = None;
        let next = ORDER[Self::index(from) + 1..]
            .iter()
            .copied()
            .find(|k| *k == Step::Result || !self.filled(*k))
            .unwrap_or(Step::Result);
        self.at = next;
        if self.shown.is_none() && self.at == Step::Result {
            self.at = ORDER[..3]
                .iter()
                .copied()
                .find(|k| !self.filled(*k))
                .unwrap_or(Step::Result);
        }
    }

    /// Puts `text` in a field, as a fill: it is what a file, a scan or a digest gave.
    fn set_field(&mut self, cx: &Ctx<'_>, f: Field, text: &str) {
        let _ = faraday_text_field::update(
            self.field_mut(f),
            faraday_text_field::Msg::Fill(faraday_text::secret::SecretText::of(text)),
            cx,
        );
    }

    /// Starts again; the ticket count goes on, so an answer to an ask made before is never taken
    /// as the answer to one made after.
    fn reset(&mut self) {
        self.waiting.forget();
        let waiting = core::mem::take(&mut self.waiting);
        *self = OtsCheck::new();
        self.waiting = waiting;
    }

    /// Whether a card offers a held file: Proof each that starts as a proof, Header each that is a
    /// header, File each that is no proof and either holds no secret or may be compared.
    pub(crate) fn offers(&self, which: Which, f: &FileView, view: &View<'_>) -> bool {
        let told = view.session.timestamp_file(f.id);
        match which {
            Which::Proof => told.proof.is_some(),
            Which::Header => told.header,
            Which::File => told.proof.is_none() && (!f.secret || self.stands_for_digest(f, told)),
        }
    }

    /// Whether a secret file may be asked of the session as the proof's digest: a key line or a
    /// binary file the session lets be compared, before a proof is in (it waits for the proof) or with
    /// one whose file hash is one the session compares (any of the three a proof may name).
    fn stands_for_digest(&self, f: &FileView, told: TimestampFile) -> bool {
        (f.kind == FileKind::KeyLine || told.compared)
            && (self.proof.is_none() || self.held_wanted().is_some())
    }

    fn proof_op(&self) -> Option<HashOp> {
        self.proof.as_ref().map(|p| p.proof.file_op())
    }

    /// Asks for a held file's bytes: a proof's or a header's as the session gives them, for no
    /// other file, and a stamped file's that holds no secret.
    fn ask(&mut self, which: Which, id: FileId, name: Text, again: bool) -> FlowFx<OtsCheck> {
        let asked = (self.waiting.begin(), which, id, name, again);
        match which {
            Which::Proof | Which::Header => Effects::none().change(ReadTimestamp(id), asked, taken),
            Which::File => Effects::none().change(TakeFile(id), asked, taken),
        }
    }

    /// What the session says of a held key line or binary file against the proof's digest, under
    /// the proof's hash: its text under SHA-256, its whole file's hash, neither, or not held. No
    /// byte comes here, and a file over a few MiB is hashed as the session's job.
    fn ask_digest(&mut self, id: FileId, name: Text) -> FlowFx<OtsCheck> {
        let Some((kind, digest)) = self.held_wanted() else {
            if self.proof.is_none() {
                // No proof names the hash yet: the file waits, as main's hashed under SHA-256, and
                // the proof that comes asks the session with its own hash and digest.
                self.file = Some(FileGiven {
                    name: Named::File(name),
                    id: None,
                    digests: Vec::new(),
                    digest_only: true,
                    from_text: false,
                    differs: false,
                    compared: Some(id),
                });
                self.shown = None;
                self.refused[1] = None;
                self.advance(Step::File);
            }
            return Effects::none();
        };
        let ticket = self.waiting.begin();
        Effects::none().change(
            HeldIsDigest {
                file: id,
                kind,
                digest,
            },
            (ticket, id, name),
            |(ticket, id, name), held| {
                Msg::Own(Own::Matched {
                    ticket,
                    id,
                    name,
                    held,
                })
            },
        )
    }

    /// The proof's file hash and digest, as the session compares them.
    fn held_wanted(&self) -> Option<(HeldHash, Vec<u8>)> {
        let p = self.proof.as_ref()?;
        let kind = match p.proof.file_op() {
            HashOp::Sha256 => HeldHash::Sha256,
            HashOp::Sha1 => HeldHash::Sha1,
            HashOp::Ripemd160 => HeldHash::Ripemd160,
            HashOp::Keccak256 => return None,
        };
        Some((kind, p.proof.file_digest().to_vec()))
    }

    /// Costs what `shown` costs: makes the Result once all three are in, drops it while one is
    /// not, and asks for the file again where the proof names a hash it was not given under.
    fn judge(&mut self, c: &Compute) -> FlowFx<OtsCheck> {
        if let (Some(p), Some(f)) = (&self.proof, &self.file)
            && let Some(id) = f.id
            && f.digest(p.proof.file_op()).is_none()
        {
            let name = match &f.name {
                Named::File(n) | Named::DigestFrom(n) => n.duplicate(),
                Named::Typed | Named::Scanned => Text::default(),
            };
            self.shown = None;
            return self.ask(Which::File, id, name, true);
        }
        self.shown = match (&self.proof, &self.file, &self.header) {
            (Some(p), Some(f), Some(h)) => Some(shown(c, &p.proof, f, &h.header)),
            _ => None,
        };
        if self.shown.is_some() {
            self.at = Step::Result;
        }
        Effects::none()
    }

    /// Costs `Proof::parse`.
    fn take_proof(
        &mut self,
        c: &Compute,
        id: FileId,
        name: Text,
        bytes: &[u8],
    ) -> FlowFx<OtsCheck> {
        match Proof::parse(c, bytes) {
            Ok(proof) => {
                self.proof = Some(ProofGiven {
                    name: Named::File(name),
                    id: Some(id),
                    proof,
                });
                self.refused[0] = None;
                // A file the session compared is asked of the session again with this
                // proof's hash and digest, never read.
                if let Some(held) = self.file.as_ref().and_then(|f| f.compared.map(|k| (k, f))) {
                    let (k, f) = held;
                    let name = match &f.name {
                        Named::File(n) | Named::DigestFrom(n) => n.duplicate(),
                        Named::Typed | Named::Scanned => Text::default(),
                    };
                    self.file = None;
                    self.shown = None;
                    let fx = self.ask_digest(k, name);
                    self.advance(Step::Proof);
                    return fx;
                }
                let fx = self.judge(c);
                self.advance(Step::Proof);
                fx
            }
            Err(e) => self.refuse_proof(e),
        }
    }

    /// A file that is no proof: the older proof and the Result go, and the card says why.
    fn refuse_proof(&mut self, why: faraday_ots::Error) -> FlowFx<OtsCheck> {
        self.proof = None;
        self.shown = None;
        self.refused[0] = Some(Why::from(why));
        Effects::none()
    }

    /// Takes a header from a file, a scan or typed text; the effect is the file's ask that
    /// judging may begin.
    fn take_header(
        &mut self,
        cx: &Ctx<'_>,
        (name, id): (Named, Option<FileId>),
        bytes: &[u8],
        raw_ok: bool,
    ) -> FlowFx<OtsCheck> {
        let parsed = match (
            network_of(cx.view.mode.network.name()),
            header_bytes(bytes, raw_ok),
        ) {
            (None, _) => Err(Why::UnknownNetwork),
            (_, None) => Err(Why::NotAHeader),
            (Some(n), Some(b)) => parse_header(n, &b),
        };
        match parsed {
            Ok(header) => {
                self.header = Some(HeaderGiven { name, id, header });
                self.refused[2] = None;
                // A fresh value from a file or a scan leaves no older typed text.
                let fx = self.judge(cx.compute);
                self.advance(Step::Header);
                fx
            }
            Err(why) => {
                self.header = None;
                self.shown = None;
                self.refused[2] = Some(why);
                Effects::none()
            }
        }
    }

    fn hashed(
        &mut self,
        cx: &Ctx<'_>,
        (id, name, again): (FileId, Text, bool),
        (op, digest, text_digest): (HashName, Vec<u8>, Option<Vec<u8>>),
    ) -> FlowFx<OtsCheck> {
        let c = cx.compute;
        if again {
            if let Some(f) = self.file.as_mut()
                && f.id == Some(id)
                && !f.digest_only
            {
                f.digests.push((op, digest));
                return self.judge(c);
            }
            return Effects::none();
        }
        let mut given = FileGiven {
            name: Named::File(name),
            id: Some(id),
            digests: vec![(op, digest)],
            digest_only: false,
            from_text: false,
            differs: false,
            compared: None,
        };
        // A file that is the proof's SHA-256 written as text is that digest, with the file's
        // name as its source; a file whose own hash matches is the file.
        if let Some(p) = &self.proof {
            let want = p.proof.file_digest();
            if p.proof.file_op() == HashOp::Sha256
                && given.digest(HashOp::Sha256) != Some(want)
                && text_digest.as_deref() == Some(want)
                && let Named::File(n) = &given.name
            {
                given.name = Named::DigestFrom(n.duplicate());
                given.digests = vec![(HashName::Sha256, want.to_vec())];
                given.id = None;
                given.digest_only = true;
                given.from_text = true;
                self.set_field(cx, Field::Hash, hex_of(want).as_str());
            }
        }
        if !given.digest_only {
            self.set_field(cx, Field::Hash, "");
        }
        self.file = Some(given);
        self.refused[1] = None;
        let fx = self.judge(c);
        self.advance(Step::File);
        fx
    }

    /// A scan the field refuses: what it held before and the Result go, as a refused typed value's.
    fn refuse_scanned(&mut self, at: usize, why: Why) -> FlowFx<OtsCheck> {
        if at == 1 {
            self.file = None;
        } else {
            self.header = None;
        }
        self.shown = None;
        self.refused[at] = Some(why);
        Effects::none()
    }

    /// The file's SHA-256 a scanner read: 64 hex digits, named Scanned.
    fn take_scanned_hash(&mut self, cx: &Ctx<'_>, text: &str) -> FlowFx<OtsCheck> {
        let Some(d) = unhex(text, 32) else {
            return self.refuse_scanned(1, Why::NotAHash);
        };
        self.file = Some(FileGiven {
            name: Named::Scanned,
            id: None,
            digests: vec![(HashName::Sha256, d)],
            digest_only: true,
            from_text: false,
            differs: false,
            compared: None,
        });
        self.refused[1] = None;
        let fx = self.judge(cx.compute);
        self.advance(Step::File);
        fx
    }

    fn take_typed(&mut self, cx: &Ctx<'_>, f: Field) -> FlowFx<OtsCheck> {
        match f {
            Field::Hash => match unhex(self.typed_in(Field::Hash), 32) {
                Some(d) => {
                    self.file = Some(FileGiven {
                        name: Named::Typed,
                        id: None,
                        digests: vec![(HashName::Sha256, d)],
                        digest_only: true,
                        from_text: false,
                        differs: false,
                        compared: None,
                    });
                    self.refused[1] = None;
                    let fx = self.judge(cx.compute);
                    self.advance(Step::File);
                    fx
                }
                None => {
                    self.file = None;
                    self.shown = None;
                    self.refused[1] = Some(Why::NotAHash);
                    Effects::none()
                }
            },
            Field::Header => {
                let text = Text::of(self.typed_in(Field::Header));
                self.take_header(cx, (Named::Typed, None), text.as_bytes(), false)
            }
        }
    }
}

/// The session's answer to a file asked for, as the flow's message.
fn taken<E>(
    (ticket, which, id, name, again): (Ticket, Which, FileId, Text, bool),
    done: Result<Bytes, E>,
) -> Msg {
    Msg::Own(Own::Taken {
        ticket,
        which,
        id,
        name,
        again,
        bytes: done.map_err(|_| ()),
    })
}

/// The work of a file over [`JOB_BYTES`], and the same inline below it.
fn digest_of(op: HashName, bytes: &Bytes, c: &Compute) -> (Vec<u8>, Option<Vec<u8>>) {
    (
        op.op().digest_whole(c, bytes.expose()),
        hex_text_digest(bytes.expose()),
    )
}

fn hash_work(
    (ticket, id, name, again, op, bytes): (Ticket, FileId, Text, bool, HashName, Bytes),
    c: &Compute,
) -> Msg {
    let (digest, text_digest) = digest_of(op, &bytes, c);
    Msg::Own(Own::Hashed {
        ticket,
        id,
        name,
        again,
        op,
        digest,
        text_digest,
    })
}

impl StepFlow for OtsCheck {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;
    const JOBS: &'static [faraday_kernel::JobKind] = &[
        faraday_kernel::JobKind("ots_check.hash"),
        faraday_kernel::JobKind("session.held_hash"),
    ];

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: ORDER.to_vec(),
            known: true,
        }
    }

    fn at(&self) -> Step {
        self.at
    }

    /// Each step's section of the Guide.
    fn guide_part(&self, s: Step) -> Option<&'static str> {
        Some(match s {
            Step::Proof => "ots-check.proof",
            Step::File => "ots-check.file",
            Step::Header => "ots-check.header",
            Step::Result => "ots-check.result",
        })
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        match s {
            Step::Proof => self
                .proof
                .as_ref()
                .map(|g| Answer::Named(clone_named(&g.name))),
            Step::File => self
                .file
                .as_ref()
                .map(|g| Answer::Named(clone_named(&g.name))),
            Step::Header => self
                .header
                .as_ref()
                .map(|g| Answer::Named(clone_named(&g.name))),
            Step::Result => self.shown.as_ref().map(|r| Answer::Verdict(r.verdict)),
        }
    }

    fn back_stop(&self) -> Option<Step> {
        None
    }

    fn running(&self) -> bool {
        false
    }

    fn begun(&self) -> bool {
        self.proof.is_some() || self.file.is_some() || self.header.is_some()
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (OtsCheck, FlowFx<OtsCheck>) {
        (OtsCheck::new(), FlowFx::<OtsCheck>::none())
    }

    /// Moves on to the next card that is not filled.
    fn onward(&self, _view: &View<'_>) -> Onward<Refusal> {
        match self.at {
            // A proof, a file or a header taken moves on by itself: each is one value.
            Step::Proof | Step::File | Step::Header => Onward::Hidden,
            Step::Result => Onward::Ready,
        }
    }

    fn forward(&mut self, _cx: &Ctx<'_>) -> Result<FlowFx<OtsCheck>, Refusal> {
        if self.at == Step::Result {
            return Ok(FlowFx::<OtsCheck>::none().out(Out::Leave(Ending::Finished)));
        }
        self.advance(self.at);
        Ok(FlowFx::<OtsCheck>::none())
    }

    /// Back leaves the tool, as `main`'s did: what was checked goes with it.
    fn back(&mut self) -> Back {
        self.reset();
        Back::Leave
    }

    /// A card is always open: pressing the open one does nothing.
    fn open(&mut self, s: Step) -> bool {
        if self.at != s {
            self.at = s;
            self.typing = None;
        }
        true
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<OtsCheck> {
        let c = cx.compute;
        match m {
            Own::Pick(which, id) => {
                let Some(file) = cx.view.session.inbox().iter().find(|f| f.id == id) else {
                    return Effects::none();
                };
                if !self.offers(which, file, &cx.view) {
                    return Effects::none();
                }
                let name = file.name.duplicate();
                match (which, cx.view.session.timestamp_file(id).proof) {
                    // The session read the file when it came in: no byte of it is asked for.
                    (Which::Proof, Some(ProofFile::Broken(why))) => self.refuse_proof(why),
                    // The session gives no byte of a file it holds as a secret: it compares it.
                    (Which::File, _) if file.secret => self.ask_digest(id, name),
                    _ => self.ask(which, id, name, false),
                }
            }
            Own::Taken {
                ticket,
                which,
                id,
                name,
                again,
                bytes,
            } => {
                if !self.waiting.take(ticket) {
                    return Effects::none();
                }
                let Ok(bytes) = bytes else {
                    // The file is gone: the card says so.
                    let k = match which {
                        Which::Proof => 0,
                        Which::File => 1,
                        Which::Header => 2,
                    };
                    match which {
                        Which::Proof => self.proof = None,
                        Which::File => self.file = None,
                        Which::Header => self.header = None,
                    }
                    self.shown = None;
                    self.refused[k] = Some(Why::FileGone);
                    return Effects::none();
                };
                match which {
                    Which::Proof => self.take_proof(c, id, name, bytes.expose()),
                    Which::Header => {
                        self.set_field(cx, Field::Header, "");
                        self.take_header(cx, (Named::File(name), Some(id)), bytes.expose(), true)
                    }
                    Which::File => {
                        let op = HashName::of(self.proof_op().unwrap_or(HashOp::Sha256));
                        // The ticket is spent: the hash is a new ask where it is a job.
                        let big = bytes.expose().len() > JOB_BYTES;
                        if big {
                            let ticket = self.waiting.begin();
                            return Effects::none().job(faraday_kernel::Job::new(
                                HASH,
                                (ticket, id, name, again, op, bytes),
                                hash_work,
                            ));
                        }
                        let (digest, text_digest) = digest_of(op, &bytes, c);
                        self.hashed(cx, (id, name, again), (op, digest, text_digest))
                    }
                }
            }
            Own::Matched {
                ticket,
                id,
                name,
                held,
            } => {
                if !self.waiting.take(ticket) {
                    return Effects::none();
                }
                let (Some((_, want)), Some(op)) = (self.held_wanted(), self.proof_op()) else {
                    return Effects::none();
                };
                let mut given = FileGiven {
                    name: Named::File(name.duplicate()),
                    id: None,
                    digests: vec![(HashName::of(op), want.clone())],
                    digest_only: true,
                    from_text: false,
                    differs: false,
                    compared: Some(id),
                };
                match held {
                    HeldDigest::Gone => {
                        self.file = None;
                        self.shown = None;
                        self.refused[1] = Some(Why::FileGone);
                        return Effects::none();
                    }
                    HeldDigest::Text => {
                        given.name = Named::DigestFrom(name);
                        given.from_text = true;
                        self.set_field(cx, Field::Hash, hex_of(&want).as_str());
                    }
                    HeldDigest::Whole => self.set_field(cx, Field::Hash, ""),
                    HeldDigest::Neither => {
                        given.digests = Vec::new();
                        given.differs = true;
                        self.set_field(cx, Field::Hash, "");
                    }
                }
                self.file = Some(given);
                self.refused[1] = None;
                let fx = self.judge(c);
                self.advance(Step::File);
                fx
            }
            Own::Hashed {
                ticket,
                id,
                name,
                again,
                op,
                digest,
                text_digest,
            } => {
                if !self.waiting.take(ticket) {
                    return Effects::none();
                }
                self.hashed(cx, (id, name, again), (op, digest, text_digest))
            }
            Own::Focus(f) => {
                self.typing = Some(f);
                Effects::none()
            }
            Own::Field(m) => {
                // Typing goes to the field in focus; a key with none in focus is not taken.
                let Some(f) = self.typing else {
                    return Effects::none();
                };
                let before = Text::of(self.typed_in(f));
                let _ = faraday_text_field::update(self.field_mut(f), m, cx);
                if before != self.typed_in(f) {
                    match f {
                        Field::Hash => {
                            self.file = None;
                            self.refused[1] = None;
                        }
                        Field::Header => {
                            self.header = None;
                            self.refused[2] = None;
                        }
                    }
                    self.shown = None;
                }
                // Enter is Use.
                if self.field_mut(f).last() == faraday_text_field::Last::Enter {
                    return self.take_typed(cx, f);
                }
                Effects::none()
            }
            Own::Use(f) => self.take_typed(cx, f),
            Own::Scan => {
                self.scanning = Some(Field::Header);
                Effects::none().out(Out::Scan(ScanFor::OtsHeader))
            }
            Own::Files => Effects::none().out(Out::Files),
            Own::Stick => Effects::none().out(Out::Stick),
            Own::ScanHash => {
                self.scanning = Some(Field::Hash);
                Effects::none().out(Out::Scan(ScanFor::OtsFileHash))
            }
            Own::Scanned(text) => {
                let Some(field) = self.scanning.take() else {
                    return Effects::none();
                };
                // What a scanner reads is checked for a secret before it is taken; one is refused
                // as the field's own refusal, naming nothing of it (a 64-digit hash is not one).
                let fine = faraday_secrets::check(cx.compute, text.as_str())
                    == faraday_secrets::TextCheck::Fine;
                self.set_field(cx, field, "");
                match field {
                    Field::Header if fine => {
                        self.take_header(cx, (Named::Scanned, None), text.as_bytes(), true)
                    }
                    Field::Hash if fine => self.take_scanned_hash(cx, text.as_str().trim()),
                    Field::Header => self.refuse_scanned(2, Why::NotAHeader),
                    Field::Hash => self.refuse_scanned(1, Why::NotAHash),
                }
            }
            Own::ScannedCode(code) => {
                let Some(field) = self.scanning.take() else {
                    return Effects::none();
                };
                self.set_field(cx, field, "");
                match field {
                    // The header's 80 bytes are taken as read; the file's hash is hex text.
                    Field::Header => {
                        self.take_header(cx, (Named::Scanned, None), code.expose(), true)
                    }
                    Field::Hash => self.refuse_scanned(1, Why::NotAHash),
                }
            }
            Own::Another => {
                self.reset();
                Effects::none()
            }
        }
    }

    /// The person ended the check: the tool starts afresh.
    fn discard(&mut self) {
        self.reset();
    }

    fn refuses(&self, m: &Own, view: &View<'_>) -> Option<Refusal> {
        match m {
            // Answers are matched to their ticket instead.
            Own::Taken { .. }
            | Own::Hashed { .. }
            | Own::Matched { .. }
            | Own::Scanned(_)
            | Own::ScannedCode(_) => None,
            _ if self.waiting.live() => Some(Refusal::Busy),
            Own::Pick(which, id) => match view.session.inbox().iter().find(|f| f.id == *id) {
                None => Some(Refusal::FileGone),
                Some(f) if !self.offers(*which, f, view) => Some(Refusal::Secret),
                Some(_) => None,
            },
            Own::Focus(_)
            | Own::Field(_)
            | Own::Use(_)
            | Own::Scan
            | Own::ScanHash
            | Own::Files
            | Own::Stick
            | Own::Another => None,
        }
    }

    fn cancelled(&mut self) -> Ending {
        self.reset();
        Ending::Cancelled
    }
}

fn clone_named(n: &Named) -> Named {
    match n {
        Named::File(t) => Named::File(t.duplicate()),
        Named::Typed => Named::Typed,
        Named::Scanned => Named::Scanned,
        Named::DigestFrom(t) => Named::DigestFrom(t.duplicate()),
    }
}
