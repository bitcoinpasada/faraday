//! My seed makes my wallet's Compare with the wallet app's: the value typed, scanned or taken
//! from Files, held in the Result's field, refused before it goes when it is too long or holds a
//! secret, and sent to the session with the check moved in whole (`Compare`,
//! `CompareSeed::Check`), whose answer gives the check back with one line. The session does the
//! comparing (`faraday-session`'s `compare.rs`); nothing here reads the seed.
//!
//! The tickets of the compare and of the file asked for are the flow's (`Flow::comparing`,
//! `Flow::taking`), kept across a compare closed and opened again and across a flow begun again,
//! so that an answer to an earlier ask is never taken as the answer to a later one.

use faraday_crypto::work::Compute;
use faraday_kernel::session::{Compare, CompareSeed, Compared, Comparison, FileKind, TakeFile};
use faraday_kernel::{Ctx, FileId, FlowFx, FlowMsg, ScanFor, Ticket};
use faraday_keys::Refusal as KeysRefusal;
use faraday_port::bytes::Bytes;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_text_field::{Msg as FieldMsg, Rules};

use crate::flow::Flow;
use crate::{Out, Own};

/// The most bytes a value compared may have: the session's own bound (`faraday_secrets`'
/// `MAX_TEXT`), so the flow refuses what the session would refuse, in the same words.
const MOST: usize = 16 * 1024;

/// The compare open under the Result: the field, the last answer and what is asked of the scanner
/// or of Files. The field's text is wiped as it drops.
pub(crate) struct Comparing {
    /// The value to compare.
    pub(crate) field: faraday_text_field::State,
    /// The last answer, drawn under the field's buttons; a refusal under the field.
    pub(crate) answer: Option<Compared>,
    /// The scan was asked for: its answer goes into the field, once.
    pub(crate) scan: bool,
    /// From Files is open: the files that fit are the Result step's pick.
    pub(crate) files: bool,
}

impl Comparing {
    fn new() -> Comparing {
        Comparing {
            field: faraday_text_field::State::new(Rules::secret()),
            answer: None,
            scan: false,
            files: false,
        }
    }
}

/// Whether a file of Files can be compared: a wallet description, an account key or plain text,
/// never one that holds a secret (as the calculators take a file).
pub(crate) fn fits(kind: FileKind, secret: bool) -> bool {
    !secret && matches!(kind, FileKind::Wallet | FileKind::Key | FileKind::Text)
}

/// Whether any held file can be compared: From Files is offered only then. The files are
/// listed by the fill, as the Result step's pick, never here.
pub(crate) fn fits_any(view: &faraday_kernel::View<'_>) -> bool {
    view.session
        .inbox()
        .iter()
        .any(|file| fits(file.kind, file.secret))
}

/// Costs what `faraday_intake::holds_secret` costs. The refusal of a
/// value before anything is sent, in the session's own words: one over the bytes the session
/// takes, and one that holds a secret (a seed's words, a private key, a secret file).
pub(crate) fn refused_before(c: &Compute, text: &str) -> Option<Text> {
    if text.len() > MOST {
        let size = Text::formatted(format_args!("{:.1}", MOST as f64 / 1e3));
        let size = Text::fill(EN.kind_line_kb, &[&size]);
        return Some(Text::fill(EN.seed_check_compare_too_long, &[&size]));
    }
    faraday_intake::holds_secret(c, text).then(|| Text::of(EN.seed_check_compare_private))
}

/// Whether a compare is out: its answer is waited for and the check is in the session.
pub(crate) fn out(f: &Flow) -> bool {
    f.comparing.live()
}

/// Compare with the wallet app's: the compare opens under the Result, or closes and drops all it
/// held. Only My seed makes my wallet's Result has it, and nothing changes while a compare is out.
pub(crate) fn toggle(f: &mut Flow) {
    if f.for_check || f.made.is_none() || out(f) {
        return;
    }
    if f.compare.is_some() {
        close(f);
    } else {
        f.compare = Some(Comparing::new());
    }
}

/// The compare closes: the field, the answer, the scan and file asked for go. A compare still out
/// keeps its ticket, so the check it carries comes back to the flow.
pub(crate) fn close(f: &mut Flow) {
    f.compare = None;
    f.taking.forget();
}

/// The field emptied, and `line` drawn under it.
fn refuse(c: &mut Comparing, line: Text, cx: &Ctx<'_>) {
    let _ = faraday_text_field::update(&mut c.field, FieldMsg::Clear, cx);
    c.answer = Some(Compared::Secret(line));
}

/// Costs what [`refused_before`] costs. The field's value goes to the session as `Compare`, the
/// check moved in whole; a value refused before it goes is refused with its line and the field
/// emptied, and nothing is sent. An empty field sends nothing.
pub(crate) fn send(f: &mut Flow, cx: &Ctx<'_>) -> FlowFx<Flow> {
    let none = FlowFx::<Flow>::none;
    if out(f) {
        return none();
    }
    let loaded = f.loaded_key();
    let Some(c) = f.compare.as_mut() else {
        return none();
    };
    if c.field.is_empty() {
        return none();
    }
    // A value that is no secret is public text.
    let text = Text::of(c.field.secret().as_str());
    if let Some(why) = refused_before(cx.compute, text.as_str()) {
        refuse(c, why, cx);
        return none();
    }
    let Some(m) = &f.made else {
        return none();
    };
    // A loaded key stays the session's, named to it; the check's own key goes in whole.
    let seed = match loaded {
        Some(key) => CompareSeed::Loaded(key),
        None => match f.keys.check_take() {
            Some(check) => CompareSeed::Check(check),
            None => return none(),
        },
    };
    c.answer = None;
    c.scan = false;
    c.files = false;
    let change = Compare {
        seed,
        fingerprint: m.fingerprint,
        without: m.without,
        derivation: m.derivation.clone(),
        path: m.path.clone(),
        xpub: m.xpub,
        kind: m.kind,
        cosigner: m.cosigner,
        text,
    };
    // A file asked for and not yet read is no longer the value: its late answer cannot replace
    // the one just sent.
    f.taking.forget();
    let ticket = f.comparing.begin();
    none().change(change, ticket, |ticket, done| {
        FlowMsg::Own(Own::Compared { ticket, done })
    })
}

/// Costs what [`send`] costs. A value scanned or read from a file goes into the field in place of
/// what it held and is compared at once; one too long is refused before it is put in.
fn fill_and_send(f: &mut Flow, text: &str, cx: &Ctx<'_>) -> FlowFx<Flow> {
    let Some(c) = f.compare.as_mut() else {
        return FlowFx::<Flow>::none();
    };
    let text = text.trim();
    if text.len() > MOST {
        if let Some(why) = refused_before(cx.compute, text) {
            refuse(c, why, cx);
        }
        return FlowFx::<Flow>::none();
    }
    let _ = faraday_text_field::update(&mut c.field, FieldMsg::Fill(SecretText::of(text)), cx);
    send(f, cx)
}

/// What a wallet app shows of the account picked, for Practice's sample in the compare's field:
/// its key with the origin. None unless the field is open and empty, with no answer under it
/// (`main`'s `compare_sample_text`). A lookup.
pub(crate) fn sample(f: &Flow, view: &faraday_kernel::View<'_>) -> Option<Text> {
    let samples = view.mode.samples.is_some();
    let c = f.compare.as_ref().filter(|_| samples && !out(f))?;
    let m = f.made.as_ref()?;
    (f.open == crate::flow::step::RESULT && c.field.is_empty() && c.answer.is_none())
        .then(|| Text::formatted(format_args!("{}{}", m.origin.as_str(), m.plain.as_str())))
}

/// Practice's sample put in the compare's field, as typed: Compare is the person's own press.
pub(crate) fn put_sample(f: &mut Flow, cx: &Ctx<'_>) {
    if let Some(text) = sample(f, &cx.view)
        && let Some(c) = f.compare.as_mut()
    {
        let fill = FieldMsg::Fill(SecretText::of(text.as_str()));
        let _ = faraday_text_field::update(&mut c.field, fill, cx);
    }
}

/// The compare's Scan: the scanner is asked for anything it reads.
pub(crate) fn scan(f: &mut Flow) -> FlowFx<Flow> {
    if out(f) {
        return FlowFx::<Flow>::none();
    }
    let Some(c) = f.compare.as_mut() else {
        return FlowFx::<Flow>::none();
    };
    c.scan = true;
    FlowFx::<Flow>::none().out(Out::Scan(ScanFor::SeedCompare))
}

/// Whether the compare waits for a scan: its answer is the compare's, not the Seed card's.
pub(crate) fn waits_scan(f: &Flow) -> bool {
    f.begun && f.compare.as_ref().is_some_and(|c| c.scan)
}

/// Costs what [`send`] costs. The scan's text goes into the field and is compared, once.
pub(crate) fn scanned(f: &mut Flow, text: &str, cx: &Ctx<'_>) -> FlowFx<Flow> {
    let Some(c) = f.compare.as_mut() else {
        return FlowFx::<Flow>::none();
    };
    if !core::mem::take(&mut c.scan) || out(f) {
        return FlowFx::<Flow>::none();
    }
    fill_and_send(f, text, cx)
}

/// From Files opens, or closes: while open the files that fit are the step's pick.
pub(crate) fn files(f: &mut Flow) {
    if out(f) {
        return;
    }
    if let Some(c) = f.compare.as_mut() {
        c.files = !c.files;
    }
}

/// A file of the pick: its bytes are asked of the session, under a ticket of their own. A file
/// that does not fit, or is gone, is not asked for.
pub(crate) fn take_file(f: &mut Flow, id: FileId, cx: &Ctx<'_>) -> FlowFx<Flow> {
    if out(f) {
        return FlowFx::<Flow>::none();
    }
    let Some(c) = f.compare.as_mut() else {
        return FlowFx::<Flow>::none();
    };
    let fitting = cx
        .view
        .session
        .inbox()
        .iter()
        .any(|file| file.id == id && fits(file.kind, file.secret));
    if !fitting {
        return FlowFx::<Flow>::none();
    }
    c.files = false;
    let ticket = f.taking.begin();
    FlowFx::<Flow>::none().change(TakeFile(id), ticket, |ticket, done| {
        FlowMsg::Own(Own::CompareTaken(ticket, done))
    })
}

/// Costs what [`send`] costs. The file's bytes, read as text, go into the field and are compared;
/// an answer to an ask that is not the live one is dropped.
pub(crate) fn taken(
    f: &mut Flow,
    ticket: Ticket,
    done: Result<Bytes, KeysRefusal>,
    cx: &Ctx<'_>,
) -> FlowFx<Flow> {
    if !f.begun || !f.taking.take(ticket) || f.compare.is_none() {
        return FlowFx::<Flow>::none();
    }
    match done {
        Ok(bytes) => {
            let text = Text::from_utf8_lossy(bytes.expose());
            fill_and_send(f, text.as_str(), cx)
        }
        Err(why) => {
            if let Some(c) = f.compare.as_mut() {
                c.answer = Some(Compared::Refused(crate::present::keys_text(&why, &EN)));
            }
            FlowFx::<Flow>::none()
        }
    }
}

/// The session's answer to Compare. An answer that is not the live one is dropped, and the check
/// it carries is wiped as it drops. The live one gives the check back to the flow's store; where
/// none comes back the flow starts again, as a Result whose key is gone does. A newer compare's
/// `Replaced` changes nothing; a secret empties the field; the rest is the answer's line.
pub(crate) fn compared(
    f: &mut Flow,
    ticket: Ticket,
    done: Comparison,
    cx: &Ctx<'_>,
) -> FlowFx<Flow> {
    if !f.begun || !f.comparing.take(ticket) {
        return FlowFx::<Flow>::none();
    }
    let Comparison { result, check } = done;
    match (check, f.loaded_key()) {
        (Some(check), _) => f.keys.check_return(check),
        (None, Some(key)) if cx.view.session.key(key).is_some() => {}
        (None, _) => {
            crate::update::restart_flow(f, cx);
            return FlowFx::<Flow>::none();
        }
    }
    let answer = match result {
        Ok(Compared::Replaced) => return FlowFx::<Flow>::none(),
        Ok(answer) => answer,
        Err(why) => Compared::Refused(crate::present::keys_text(&why, &EN)),
    };
    if let Some(c) = f.compare.as_mut() {
        if matches!(answer, Compared::Secret(_)) {
            let _ = faraday_text_field::update(&mut c.field, FieldMsg::Clear, cx);
        }
        c.answer = Some(answer);
    }
    FlowFx::<Flow>::none()
}

/// A key typed in the compare's field: Enter compares, Escape closes the compare, and a change of
/// the text drops the answer. Nothing is typed while a compare is out.
pub(crate) fn typed(f: &mut Flow, key: faraday_port::event::Key, cx: &Ctx<'_>) -> FlowFx<Flow> {
    if out(f) {
        return FlowFx::<Flow>::none();
    }
    let Some(c) = f.compare.as_mut() else {
        return FlowFx::<Flow>::none();
    };
    let _ = faraday_text_field::update(&mut c.field, FieldMsg::Key(key), cx);
    match c.field.last() {
        faraday_text_field::Last::Enter => send(f, cx),
        faraday_text_field::Last::Escape => {
            close(f);
            FlowFx::<Flow>::none()
        }
        faraday_text_field::Last::Typed => {
            c.answer = None;
            FlowFx::<Flow>::none()
        }
        faraday_text_field::Last::Nothing
        | faraday_text_field::Last::Moved
        | faraday_text_field::Last::Refused(_)
        | faraday_text_field::Last::Ignored => FlowFx::<Flow>::none(),
    }
}

/// A press on the field: its caret goes where the press landed.
pub(crate) fn placed(f: &mut Flow, p: faraday_text_field::Press, cx: &Ctx<'_>) {
    if let Some(c) = f.compare.as_mut() {
        let _ = faraday_text_field::update(&mut c.field, FieldMsg::Press(p), cx);
    }
}
