//! The spend's files For the stick: the signed PSBT, the finished transaction and the part-signed
//! PSBT for the other signers, put in the session's Outbox through `PutOutbox`, and taken back
//! when the nonce check holds the spend or no more signatures are needed (`main`'s
//! `take_signed_file`, `take_tx_file`, `take_result_files`, `apply_nonce_hold`, `part_plan`,
//! `put_outbox_beside`). A file goes beside a different file of its name, never over it; the
//! part file of the same transaction replaces its earlier pass.

use faraday_kernel::session::{Admit, FileView, PublicFile, PutOutbox, RemoveFile, TakeFile};
use faraday_kernel::{Ctx, FileId, FlowFx, FlowMsg, Ticket, View};
use faraday_port::Text;
use faraday_port::bytes::Bytes;

use crate::problem::Problem;
use crate::read::read_psbt;
use crate::work::Work;
use crate::{Out, Own, Spend};
use faraday_present::take_away::FileWrite;

/// Which of the spend's files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Piece {
    /// The signed PSBT.
    Signed,
    /// The finished transaction, as hex.
    Tx,
    /// The part-signed PSBT for the next signer.
    Part,
}

/// The names this spend's files went out under, beside any other transaction's file of the name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct OutNames {
    pub(crate) signed: Option<Text>,
    pub(crate) tx: Option<Text>,
    pub(crate) part: Option<Text>,
}

/// A file asked of the session and not yet answered.
pub(crate) struct OutWait {
    pub(crate) piece: Piece,
    /// The name it is to go under.
    pub(crate) name: Text,
    /// The bytes it is to carry: kept while the file of that name is read.
    pub(crate) bytes: Option<Vec<u8>>,
    /// The part file's name was recorded before this pass.
    pub(crate) recorded: bool,
    /// The file of that name that was read: its answer is used only while that file still waits
    /// under the name (`main` worked a plan out again where the Outbox changed under it).
    pub(crate) read: Option<FileId>,
}

faraday_kernel::plain_at_lock!(OutWait);

/// A file name without its extension.
fn stem(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 => &name[..i],
        _ => name,
    }
}

/// The name a result file takes from the PSBT it came from: the stem, without an `-unsigned` or
/// `-partly-signed` the coordinator put on it.
pub(crate) fn result_stem(source: &str) -> String {
    let s = stem(source);
    ["-unsigned", "-partly-signed"]
        .iter()
        .find_map(|end| s.strip_suffix(end))
        .unwrap_or(s)
        .to_string()
}

/// `name` split before its last dot (a leading dot is no extension).
fn stem_ext(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    }
}

/// The first of `name`, `stem-2.ext`, `stem-3.ext`... that no file of `taken` is called,
/// compared without regard to case as FAT does.
pub(crate) fn free_name(taken: &[FileView], name: &str) -> String {
    let is_taken = |n: &str| {
        taken
            .iter()
            .any(|t| faraday_fat::same_name(t.name.as_str(), n))
    };
    if !is_taken(name) {
        return name.to_string();
    }
    let (stem, ext) = stem_ext(name);
    let mut n = 2u32;
    loop {
        let beside = format!("{stem}-{n}{ext}");
        if !is_taken(&beside) {
            return beside;
        }
        n += 1;
    }
}

/// The file of this name in the Outbox, in letters of either case.
fn named<'a>(outbox: &'a [FileView], name: &str) -> Option<&'a FileView> {
    outbox
        .iter()
        .find(|f| faraday_fat::same_name(f.name.as_str(), name))
}

impl Work {
    /// The signed PSBT's file for the Outbox, marked as gone there: its name and bytes, where
    /// the spend is reviewed and held by no nonce. `None` where it is not; an error where a
    /// version 2 PSBT cannot be written.
    pub(crate) fn take_signed_file(&mut self) -> Option<Result<(Text, Vec<u8>), ()>> {
        if self.spend.nonce_hold || !self.reviewed_now() {
            return None;
        }
        let name = format!("{}-signed.psbt", result_stem(self.spend.source.as_str()));
        let Ok(bytes) = self.spend.out_bytes() else {
            return Some(Err(()));
        };
        self.out_signed = true;
        Some(Ok((Text::of(&name), bytes)))
    }

    /// Whether `bytes` are still the file the spend gives for `piece`: not held by the nonce
    /// check, still reviewed, and the same bytes.
    pub(crate) fn current_for(&self, piece: Piece, bytes: &[u8]) -> bool {
        match piece {
            Piece::Signed => {
                !self.spend.nonce_hold
                    && self.reviewed_now()
                    && self.spend.out_bytes().is_ok_and(|b| b == bytes)
            }
            Piece::Tx => {
                !self.spend.nonce_hold
                    && self.reviewed_now()
                    && self
                        .spend
                        .finished_hex()
                        .is_some_and(|h| h.as_bytes() == bytes)
            }
            Piece::Part => true,
        }
    }

    /// The finished transaction's file for the Outbox, marked as gone there, where the spend is
    /// reviewed and finished.
    pub(crate) fn take_tx_file(&mut self) -> Option<(Text, Vec<u8>)> {
        if !self.reviewed_now() {
            return None;
        }
        let hex = self.spend.finished_hex()?;
        let name = format!("{}-final.txn", result_stem(self.spend.source.as_str()));
        self.out_tx = true;
        Some((Text::of(&name), hex.as_bytes().to_vec()))
    }

    /// The files of a finished, reviewed spend not made yet, marked as gone to the Outbox. An
    /// error where a version 2 PSBT cannot take the signatures back.
    pub(crate) fn take_result_files(&mut self) -> Result<Vec<(Piece, Text, Vec<u8>)>, ()> {
        if self.spend.finished.is_none() || !self.reviewed_now() {
            return Ok(Vec::new());
        }
        let stem = result_stem(self.spend.source.as_str());
        let mut made = Vec::new();
        if !self.out_signed {
            let Ok(bytes) = self.spend.out_bytes() else {
                return Err(());
            };
            self.out_signed = true;
            made.push((
                Piece::Signed,
                Text::of(&format!("{stem}-signed.psbt")),
                bytes,
            ));
        }
        if !self.out_tx
            && let Some(hex) = self.spend.finished_hex()
        {
            self.out_tx = true;
            made.push((
                Piece::Tx,
                Text::of(&format!("{stem}-final.txn")),
                hex.as_bytes().to_vec(),
            ));
        }
        Ok(made)
    }

    /// The file the part-signed PSBT goes under, and whether this spend put one before: the name
    /// recorded, else the fixed one.
    pub(crate) fn part_name(&self) -> (Text, bool) {
        match &self.out_names.part {
            Some(name) => (name.clone(), true),
            None => (
                Text::of(&format!(
                    "{}-part.psbt",
                    result_stem(self.spend.source.as_str())
                )),
                false,
            ),
        }
    }

    /// The name result `piece` went out under, where it still waits in `outbox`.
    pub(crate) fn waiting(&self, outbox: &[FileView], piece: Piece) -> Option<Text> {
        let name = match piece {
            Piece::Signed => self.out_names.signed.as_ref(),
            Piece::Tx => self.out_names.tx.as_ref(),
            Piece::Part => self.out_names.part.as_ref(),
        }?;
        named(outbox, name.as_str()).map(|f| f.name.clone())
    }

    /// How many of the spend's two results wait in the Outbox.
    pub(crate) fn files_waiting(&self, outbox: &[FileView]) -> usize {
        [Piece::Signed, Piece::Tx]
            .into_iter()
            .filter(|&piece| self.waiting(outbox, piece).is_some())
            .count()
    }

    /// The name result `piece` went out under, waiting or not.
    pub(crate) fn out_name(&self, piece: Piece) -> Option<&Text> {
        match piece {
            Piece::Signed => self.out_names.signed.as_ref(),
            Piece::Tx => self.out_names.tx.as_ref(),
            Piece::Part => self.out_names.part.as_ref(),
        }
    }

    /// Where result `piece`'s write stands, where it went out: Writing while a Write pressed for
    /// it waits on the visit, Written once that file has left the Outbox, Waiting otherwise.
    /// None for a result not out, or taken back without a Write.
    pub(crate) fn write_of(&self, outbox: &[FileView], piece: Piece) -> Option<FileWrite> {
        let name = self.out_name(piece)?;
        let waits = named(outbox, name.as_str()).is_some();
        let pressed = self.writes.contains(name);
        match (waits, pressed) {
            (true, true) => Some(FileWrite::Writing),
            (true, false) => Some(FileWrite::Waiting),
            (false, true) => Some(FileWrite::Written),
            (false, false) => None,
        }
    }

    /// Write was pressed for `name`, which waits in the Outbox.
    pub(crate) fn writing(&mut self, name: Text) {
        self.writes.push(name);
    }

    /// Result `piece` is no longer being written: Remove took it back.
    pub(crate) fn unwrite(&mut self, piece: Piece) {
        if let Some(name) = self.out_name(piece).cloned() {
            self.writes.retain(|n| *n != name);
        }
    }

    /// The stick was pulled: a write still waiting in `outbox` did not happen, and Write is
    /// pressed again for it once a stick is in.
    pub(crate) fn writes_stopped(&mut self, outbox: &[FileView]) {
        self.writes.retain(|n| named(outbox, n.as_str()).is_none());
    }

    fn record(&mut self, piece: Piece, name: Text) {
        // Put out again (Make again, a hold lifted): written to no stick yet.
        self.writes.retain(|n| *n != name);
        let slot = match piece {
            Piece::Signed => &mut self.out_names.signed,
            Piece::Tx => &mut self.out_names.tx,
            Piece::Part => &mut self.out_names.part,
        };
        *slot = Some(name);
    }
}

/// The transaction a file's PSBT is of, in whatever version.
fn tx_of(cx: &Ctx<'_>, bytes: &[u8]) -> Option<faraday_bip::bitcoin::Transaction> {
    read_psbt(cx, bytes).map(|p| p.unsigned_tx().clone())
}

impl Spend {
    /// Waits for the file of `piece`: a wait of the piece before is dropped with its ticket.
    pub(crate) fn begin_out(&mut self, wait: OutWait) -> Ticket {
        self.outs.retain(|w| w.piece != wait.piece);
        let ticket = self.waits.begin(wait.piece);
        self.outs.push(wait);
        ticket
    }

    /// The wait of the file whose answer came under `ticket`: `None` once it was dropped or taken.
    fn end_out(&mut self, ticket: Ticket) -> Option<OutWait> {
        let piece = self.waits.take(ticket)?;
        let at = self.outs.iter().position(|w| w.piece == piece)?;
        Some(self.outs.remove(at))
    }

    /// Puts the file under `name` in the Outbox (a file of that name is replaced).
    fn put_out(
        &mut self,
        piece: Piece,
        name: Text,
        bytes: Vec<u8>,
        recorded: bool,
    ) -> FlowFx<Spend> {
        // A signed or part-signed PSBT, or the transaction: public files.
        let kind = match piece {
            Piece::Signed | Piece::Part => PublicFile::Psbt,
            Piece::Tx => PublicFile::Transaction,
        };
        let ticket = self.begin_out(OutWait {
            piece,
            name: name.clone(),
            bytes: None,
            recorded,
            read: None,
        });
        FlowFx::<Spend>::none().change(
            PutOutbox {
                name,
                bytes: Bytes::new(bytes),
                admit: Admit::Public(kind),
            },
            ticket,
            |ticket, done| {
                FlowMsg::Own(Own::Put {
                    ticket,
                    ok: done.is_ok(),
                })
            },
        )
    }

    /// A file to the Outbox that goes beside a different file of its name and not over it; a
    /// file of that name holding the same bytes is left as it is.
    fn put_beside(
        &mut self,
        cx: &Ctx<'_>,
        piece: Piece,
        name: Text,
        bytes: Vec<u8>,
        recorded: bool,
    ) -> FlowFx<Spend> {
        let outbox = cx.view.session.outbox();
        let Some(file) = named(outbox, name.as_str()) else {
            return self.put_out(piece, name, bytes, recorded);
        };
        let id = file.id;
        let ticket = self.begin_out(OutWait {
            piece,
            name,
            bytes: Some(bytes),
            recorded,
            read: Some(id),
        });
        FlowFx::<Spend>::none().change(TakeFile(id), ticket, |ticket, got| {
            FlowMsg::Own(Own::Waiting { ticket, got })
        })
    }

    /// The answer of a put: the name the file went out under is kept.
    /// A spend the nonce check holds since the put was asked takes the file back at once and
    /// records nothing.
    pub(crate) fn put_answered(&mut self, ticket: Ticket, ok: bool, cx: &Ctx<'_>) -> FlowFx<Spend> {
        let none = FlowFx::<Spend>::none();
        let Some(w) = self.end_out(ticket) else {
            return none;
        };
        let (true, Some(o)) = (ok, self.open.as_mut()) else {
            return none;
        };
        if o.work.spend.nonce_hold {
            return self.take_back(cx, &[w.name]);
        }
        o.work.record(w.piece, w.name);
        none
    }

    /// The answer of a read of the file waiting under the name: where the file goes now.
    pub(crate) fn waiting_answered(
        &mut self,
        ticket: Ticket,
        got: Result<Bytes, faraday_keys::Refusal>,
        cx: &Ctx<'_>,
    ) -> FlowFx<Spend> {
        let none = FlowFx::<Spend>::none();
        let Some(w) = self.end_out(ticket) else {
            return none;
        };
        let waiting = got.ok();
        // The answer holds only while the file read still waits under the name, as read; where
        // the Outbox changed under it, what to do is worked out again from what waits now.
        let unchanged = named(cx.view.session.outbox(), w.name.as_str()).map(|f| f.id) == w.read;
        if !unchanged {
            return self.worked_again(cx, w);
        }
        if w.piece == Piece::Part {
            return self.part_decided(cx, w, waiting.as_ref().map(|b| &**b.expose()));
        }
        let Some(bytes) = w.bytes else {
            return none;
        };
        // The spend may have been held, or its PSBT changed, while the file was read: what is
        // put is what the spend gives now, else it is made again from what it is.
        if let Some(o) = self.open.as_mut()
            && !o.work.current_for(w.piece, &bytes)
        {
            match w.piece {
                Piece::Signed => o.work.out_signed = false,
                Piece::Tx => o.work.out_tx = false,
                Piece::Part => {}
            }
            return none;
        }
        if waiting
            .as_ref()
            .is_some_and(|b| b.expose() == bytes.as_slice())
        {
            if let Some(o) = self.open.as_mut() {
                o.work.record(w.piece, w.name);
            }
            return none;
        }
        let free = free_name(cx.view.session.outbox(), w.name.as_str());
        self.put_out(w.piece, Text::of(&free), bytes, w.recorded)
    }

    /// A file whose plan was made against a file that has since gone or been replaced: planned
    /// again against the Outbox as it is.
    fn worked_again(&mut self, cx: &Ctx<'_>, w: OutWait) -> FlowFx<Spend> {
        match (w.piece, w.bytes) {
            (Piece::Part, _) => self.part_out(cx),
            (piece, Some(bytes)) => self.put_beside(cx, piece, w.name, bytes, w.recorded),
            (_, None) => FlowFx::<Spend>::none(),
        }
    }

    /// Puts the spend's result files in the Outbox once it is finished and reviewed; one the
    /// person took back is not made again unless they ask; neither is one where a version 2
    /// PSBT cannot take the signatures back.
    pub(crate) fn files_out(&mut self, cx: &Ctx<'_>) -> FlowFx<Spend> {
        let mut fx = FlowFx::<Spend>::none();
        let Some(o) = self.open.as_mut() else {
            return fx;
        };
        let made = match o.work.take_result_files() {
            Ok(made) => made,
            Err(()) => {
                o.work.error = Some(Problem::V2NotWritten);
                return fx;
            }
        };
        for (piece, name, bytes) in made {
            fx = fx.and(self.put_beside(cx, piece, name, bytes, false));
        }
        fx
    }

    /// The signed PSBT to the Outbox, on the person's press.
    pub(crate) fn signed_out(&mut self, cx: &Ctx<'_>) -> FlowFx<Spend> {
        let none = FlowFx::<Spend>::none();
        let Some(o) = self.open.as_mut() else {
            return none;
        };
        let taken = o.work.take_signed_file();
        match taken {
            None => none,
            Some(Err(())) => {
                o.work.error = Some(Problem::V2NotWritten);
                none
            }
            Some(Ok((name, bytes))) => self.put_beside(cx, Piece::Signed, name, bytes, false),
        }
    }

    /// The finished transaction to the Outbox, on the person's press.
    pub(crate) fn tx_out(&mut self, cx: &Ctx<'_>) -> FlowFx<Spend> {
        let Some(o) = self.open.as_mut() else {
            return FlowFx::<Spend>::none();
        };
        let taken = o.work.take_tx_file();
        match taken {
            None => FlowFx::<Spend>::none(),
            Some((name, bytes)) => self.put_beside(cx, Piece::Tx, name, bytes, false),
        }
    }

    /// The part file of the open spend: put for the next signer while more signatures are
    /// needed, taken back once none are. A spend the nonce check holds gives out no file.
    pub(crate) fn part_out(&mut self, cx: &Ctx<'_>) -> FlowFx<Spend> {
        let none = FlowFx::<Spend>::none();
        let Some(o) = self.open.as_ref() else {
            return none;
        };
        let (name, recorded) = o.work.part_name();
        let outbox = cx.view.session.outbox();
        let waiting = named(outbox, name.as_str());
        let out_wait = |piece, name: Text| OutWait {
            piece,
            name,
            bytes: None,
            recorded,
            read: waiting.map(|f| f.id),
        };
        match (waiting, o.work.complete, recorded) {
            // Nothing waiting and nothing to put: nothing to do.
            (None, true, _) => none,
            // A spend that needs no more takes back the file it sent.
            (Some(file), true, true) => {
                FlowFx::<Spend>::none().change(RemoveFile(file.id), 0u32, |_, _| {
                    FlowMsg::Own(Own::TakenBack)
                })
            }
            // Not known to be ours: read what waits.
            (Some(file), _, _) => {
                let id = file.id;
                let ticket = self.begin_out(out_wait(Piece::Part, name));
                FlowFx::<Spend>::none().change(TakeFile(id), ticket, |ticket, got| {
                    FlowMsg::Own(Own::Waiting { ticket, got })
                })
            }
            // Nothing waiting and more are needed: the part goes out under its name.
            (None, false, _) => self.part_put(cx, name, recorded, None),
        }
    }

    /// The part file once the file waiting under its name is known.
    fn part_decided(&mut self, cx: &Ctx<'_>, w: OutWait, waiting: Option<&[u8]>) -> FlowFx<Spend> {
        let none = FlowFx::<Spend>::none();
        let Some(o) = self.open.as_ref() else {
            return none;
        };
        if o.work.complete {
            // The part file this spend sent is not the answer of a spend that needs no more: it
            // is taken back. Another file of its name stays. A spend opened again has no name
            // recorded, and the Outbox outlives it: the fixed name goes only if it holds this
            // transaction.
            let ours = w.recorded
                || waiting
                    .and_then(|b| tx_of(cx, b))
                    .is_some_and(|tx| tx == *o.work.spend.psbt.unsigned_tx());
            let Some(file) = named(cx.view.session.outbox(), w.name.as_str()) else {
                return none;
            };
            if !ours {
                return none;
            }
            return FlowFx::<Spend>::none().change(RemoveFile(file.id), 0u32, |_, _| {
                FlowMsg::Own(Own::TakenBack)
            });
        }
        self.part_put(cx, w.name, w.recorded, waiting)
    }

    /// Puts the part file: over the file waiting where it is the same transaction's earlier
    /// pass, else beside it.
    fn part_put(
        &mut self,
        cx: &Ctx<'_>,
        name: Text,
        recorded: bool,
        waiting: Option<&[u8]>,
    ) -> FlowFx<Spend> {
        let none = FlowFx::<Spend>::none();
        let Some(o) = self.open.as_mut() else {
            return none;
        };
        // A spend held back by the nonce history gives out no file for the next signer.
        if o.work.spend.nonce_hold {
            return none;
        }
        let Ok(bytes) = o.work.spend.out_bytes() else {
            o.work.error = Some(Problem::V2NotWritten);
            return none;
        };
        let waiting_tx = waiting.and_then(|b| tx_of(cx, b));
        let same = waiting_tx.is_some() && waiting_tx == tx_of(cx, &bytes);
        if same || waiting.is_none() {
            return self.put_out(Piece::Part, name, bytes, recorded);
        }
        if waiting == Some(bytes.as_slice()) {
            o.work.record(Piece::Part, name);
            return none;
        }
        let free = free_name(cx.view.session.outbox(), name.as_str());
        self.put_out(Piece::Part, Text::of(&free), bytes, recorded)
    }

    /// The finished spend's results still waiting in the Outbox, the finished transaction first:
    /// the take-away's Write sends them, and Decode it reads the transaction's.
    pub(crate) fn waiting_results(&self, view: &View<'_>) -> Vec<(Piece, Text)> {
        let Some(o) = self.open.as_ref() else {
            return Vec::new();
        };
        let outbox = view.session.outbox();
        [Piece::Tx, Piece::Signed]
            .into_iter()
            .filter_map(|p| o.work.waiting(outbox, p).map(|n| (p, n)))
            .collect()
    }

    /// Finish's Remove: the result is taken back out of the Outbox, and is not made again unless
    /// Make again is pressed.
    pub(crate) fn remove(&mut self, cx: &Ctx<'_>, piece: Piece) -> FlowFx<Spend> {
        let Some(o) = self.open.as_mut() else {
            return FlowFx::<Spend>::none();
        };
        match o.work.waiting(cx.view.session.outbox(), piece) {
            Some(name) => {
                // Taken back, not written: no Written row is left for it.
                o.work.unwrite(piece);
                self.take_back(cx, &[name])
            }
            None => FlowFx::<Spend>::none(),
        }
    }

    /// The take-away's Write: every result waiting in the Outbox goes to the stick (`main`'s
    /// `spend_outbox_names`), the finished transaction first, and Write stands Writing until each
    /// has left the Outbox. A press while one is writing does nothing.
    pub(crate) fn write(&mut self, cx: &Ctx<'_>) -> FlowFx<Spend> {
        let outbox = cx.view.session.outbox();
        let waiting = self.waiting_results(&cx.view);
        let Some(o) = self.open.as_mut() else {
            return FlowFx::<Spend>::none();
        };
        if [Piece::Tx, Piece::Signed]
            .into_iter()
            .any(|p| o.work.write_of(outbox, p) == Some(FileWrite::Writing))
        {
            return FlowFx::<Spend>::none();
        }
        let names: Vec<Text> = waiting.into_iter().map(|(_, name)| name).collect();
        for name in &names {
            o.work.writing(name.clone());
        }
        if names.is_empty() {
            return FlowFx::<Spend>::none();
        }
        FlowFx::<Spend>::none().out(Out::Write(names))
    }

    /// Show as QR of the spend's PSBT (`main`'s `QrSigned` and `QrPart`): its bytes as they go to
    /// a file, in base64. A version 2 PSBT that cannot take the signatures back is said, and shows
    /// nothing.
    pub(crate) fn psbt_code(&mut self, of: faraday_kernel::CodeOf) -> FlowFx<Spend> {
        let Some(o) = self.open.as_mut() else {
            return FlowFx::<Spend>::none();
        };
        match o.work.spend.out_bytes() {
            Ok(bytes) => FlowFx::<Spend>::none().out(Out::Code(
                of,
                Text::of(&faraday_bip::base64::encode(&bytes)),
            )),
            Err(_) => {
                o.work.error = Some(Problem::V2NotWritten);
                FlowFx::<Spend>::none()
            }
        }
    }

    /// Finish's Make again of result `piece`: put in the Outbox again, unless it was written to a
    /// stick (a written result is not put back for the next one).
    pub(crate) fn again(&mut self, cx: &Ctx<'_>, piece: Piece) -> FlowFx<Spend> {
        let written = self.open.as_ref().is_some_and(|o| {
            o.work.write_of(cx.view.session.outbox(), piece) == Some(FileWrite::Written)
        });
        match (written, piece) {
            (true, _) | (false, Piece::Part) => FlowFx::<Spend>::none(),
            (false, Piece::Signed) => self.signed_out(cx),
            (false, Piece::Tx) => self.tx_out(cx),
        }
    }

    /// Takes back the files named from the Outbox.
    pub(crate) fn take_back(&self, cx: &Ctx<'_>, names: &[Text]) -> FlowFx<Spend> {
        let mut fx = FlowFx::<Spend>::none();
        for name in names {
            if let Some(file) = named(cx.view.session.outbox(), name.as_str()) {
                fx = fx.change(RemoveFile(file.id), 0u32, |_, _| {
                    FlowMsg::Own(Own::TakenBack)
                });
            }
        }
        fx
    }
}
