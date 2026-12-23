use faraday_crypto::work::Compute;
use faraday_kernel::session::{
    Admit, Placed, PublicFile as Admitted, PutOutbox, PutOutboxBeside, PutOutboxParts, WalletView,
};
use faraday_kernel::shared::silent::{RecordCheck, record_check};
use faraday_kernel::{
    Carried, CodeOf, Ctx, Effects, Feature, Job, JobKind, Notice, PublicCode, Ticket, View,
    WalletId,
};
use faraday_port::Text;
use faraday_port::bytes::Bytes;

use faraday_plan::Item;

use crate::code::{file_code, picture, silent_code};
use crate::msg::Coded;
use crate::{
    Built, CodeRow, Inputs, KeyOut, Made, Msg, Order, Out, Part, Press, PublicFile, PublicFiles,
    Ready, Refusal, State, Toast, account_key_files, address_waits, inputs_of, key_code, key_rows,
    made, offers, one_key_file, parts, parts_made, pngs,
};

/// The job that makes a wallet's files of one kind.
pub(crate) const MAKE: JobKind = JobKind("public_files.make");

/// What the worker is handed: the press's ticket, the kind and the owned public inputs.
struct Work {
    ticket: Ticket,
    what: PublicFile,
    inputs: Inputs,
}

fn run(work: Work, c: &Compute) -> Msg {
    let m = made(c, &work.inputs, &Built::of(&work.inputs), work.what);
    let (ready, toast) = ready(c, m);
    Msg::Made(work.ticket, ready, toast)
}

/// What the worker makes a code of: the wallet's file, from its owned public inputs, or a key's,
/// whose code was made where the keys are.
enum CodeFrom {
    File(PublicFile, Box<Inputs>),
    Key(PublicCode),
}

/// What the worker is handed for a row's code: the press's ticket, the wallet, what the code is
/// of, and whether it is kept as a picture.
struct Coding {
    ticket: Ticket,
    id: WalletId,
    from: CodeFrom,
    png: bool,
}

fn run_code(work: Coding, c: &Compute) -> Msg {
    let code = match work.from {
        CodeFrom::File(what, inp) => file_code(c, work.id, &inp, &Built::of(&inp), what),
        CodeFrom::Key(code) => Some(code),
    };
    let coded = match code {
        None => Coded::Nothing,
        Some(code) if work.png => match picture(c, code) {
            Ok((name, png)) => Coded::Picture(name, png),
            Err(said) => Coded::Said(said),
        },
        Some(code) => Coded::Show(Box::new(code)),
    };
    Msg::Coded(work.ticket, coded)
}

/// What the worker is handed for the checklist: the wallet, its item, what it makes
/// and the inputs.
struct Listing {
    id: WalletId,
    item: Item,
    parts: Vec<Part>,
    inputs: Inputs,
}

fn run_listing(work: Listing, c: &Compute) -> Msg {
    let m = parts_made(c, &work.inputs, &Built::of(&work.inputs), work.parts);
    let (ready, toast) = ready(c, m);
    Msg::Listed(work.id, work.item, ready, toast)
}

/// Costs a QR encoding and a PNG per picture's code. What was made, its pictures drawn, and what
/// the making said.
fn ready(c: &Compute, m: Made) -> (Ready, Option<Text>) {
    let pictures = m.pictures.iter().map(|p| pngs(c, p)).collect();
    let ready = Ready {
        files: m.files,
        pictures,
        keys: m.keys,
    };
    (ready, m.toast.map(|said| Text::of(&said)))
}

impl Feature for PublicFiles {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Open(id) => {
                if let Some(w) = cx.view.session.wallet(id) {
                    state.set_open(Some(id), key_rows(w, cx));
                }
                Effects::none()
            }
            Msg::Press(Press::Close) => {
                state.set_open(None, Vec::new());
                Effects::none()
            }
            Msg::Press(Press::More) => {
                state.show_more();
                Effects::none()
            }
            Msg::Press(Press::Make(PublicFile::SpDescriptor)) => sp_descriptor(state, cx),
            Msg::Press(Press::Make(what)) => make(state, what, None, cx),
            Msg::AsPlanned(what, omit) => make(state, what, Some(omit), cx),
            Msg::OfKey(id, fp, KeyOut::File) => of_key_file(id, fp, cx),
            Msg::OfKey(id, fp, KeyOut::Code) => of_key_code(state, id, fp, cx),
            Msg::Press(Press::Key(row)) => key_file(state, row, cx),
            Msg::Press(Press::Show(row)) => show(state, row, cx),
            Msg::Press(Press::Png(row)) => png(state, row, cx),
            Msg::Coded(ticket, coded) => {
                if !state.take(ticket) || opened(state, &cx.view).is_none() {
                    return Effects::none();
                }
                let wallet = state.open();
                if state.quiet() {
                    state.set_open(None, Vec::new());
                }
                match coded {
                    Coded::Show(code) => Effects::none().out(Out::PublicCode(code)),
                    Coded::Picture(name, png) => match wallet {
                        Some(id) => put_one(Effects::none(), id, Admitted::Picture, name, png),
                        None => Effects::none(),
                    },
                    Coded::Said(said) => Effects::none().note(Toast::Said(said)),
                    Coded::Nothing => Effects::none().note(Toast::NoneMade),
                }
            }
            Msg::Made(ticket, files, toast) => {
                if !state.take(ticket) || opened(state, &cx.view).is_none() {
                    return Effects::none();
                }
                if let Some(said) = toast {
                    return Effects::none().note(Toast::Said(said));
                }
                if files.is_empty() {
                    return Effects::none().note(Toast::NoneMade);
                }
                match state.open() {
                    Some(id) => put(files, id),
                    None => Effects::none(),
                }
            }
            Msg::Checklist(order) => list(state, &order, cx),
            Msg::Listed(id, item, files, toast) => {
                if state.listing() != Some((id, item)) {
                    return Effects::none();
                }
                state.set_listing(None);
                if cx.view.session.wallet(id).is_none() {
                    return Effects::none();
                }
                let names = files.names();
                let fx = put(files, id).out(Out::Listed {
                    wallet: id,
                    item,
                    names,
                });
                match toast {
                    Some(said) => fx.note(Toast::Said(said)),
                    None => fx,
                }
            }
            Msg::Went(wallet, name, file) => {
                let said = Toast::Waits(name.clone(), cx.view.facts.medium);
                let fx = Effects::none().note(said);
                fx.out(Out::Went { wallet, name, file })
            }
            Msg::Put(name, true) => Effects::none().note(Toast::Waits(name, cx.view.facts.medium)),
            // A sheet's PDF the Outbox would not make (its text held a secret, or made no PDF).
            Msg::Put(name, false) if name.as_str().ends_with(".pdf") => {
                Effects::none().note(Toast::NoPdf(name))
            }
            Msg::Put(name, false) if name.as_str().ends_with(".png") => {
                Effects::none().note(Toast::NoPicture)
            }
            Msg::Put(name, false) => Effects::none().note(Toast::NotPut(name)),
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        // The sheet is put away with the page it was over.
        if matches!(notice, Notice::Left) {
            state.set_open(None, Vec::new());
        }
        // A making for the checklist whose wallet went is not waited for.
        if let Some((id, _)) = state.listing()
            && cx.view.session.wallet(id).is_none()
        {
            state.set_listing(None);
        }
        Effects::none()
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        let Msg::Press(Press::Make(PublicFile::SpDescriptor)) = msg else {
            return None;
        };
        // As on the wallet's own page: Practice makes no secret to take away, and a key waiting
        // for its backup goes out by no tool.
        if view.mode.practice {
            return Some(Refusal::Practice);
        }
        opened(state, view)
            .is_some_and(|w| address_waits(w, view))
            .then_some(Refusal::NoAddress)
    }
}

/// The wallet whose sheet is up.
fn opened<'v>(state: &State, view: &View<'v>) -> Option<&'v WalletView> {
    state.open().and_then(|id| view.session.wallet(id))
}

/// Costs `check_record`'s derivations. The `sp()` descriptor, to the Secret out sheet.
fn sp_descriptor(state: &State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some((w, record)) = opened(state, &cx.view).and_then(|w| Some((w, w.policy.silent()?)))
    else {
        return Effects::none();
    };
    match crate::sp::descriptor_out(w, cx) {
        Some(secret) => Effects::none().out(Out::Secret(Box::new(secret))),
        None => Effects::none().note(Toast::NeedsKey(record.fingerprint)),
    }
}

/// Costs a key derivation, and a signature for a record. The file of a key loaded here, beside
/// any of its name: another wallet's file of the same key is kept.
fn key_file(state: &State, row: CodeRow, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    put_key_file(opened(state, &cx.view), row, cx)
}

/// Costs a key derivation. A key's details' Xpub file: key `fp` of wallet `id`'s account key file,
/// put in the Outbox with no sheet.
fn of_key_file(id: WalletId, fp: [u8; 4], cx: &Ctx<'_>) -> Effects<Msg, Out> {
    put_key_file(cx.view.session.wallet(id), CodeRow::Key(fp), cx)
}

/// A key's details' Show xpub QR: key `fp` of wallet `id`'s account key, made on the worker and
/// shown as a code. The wallet stands open for it alone, without its sheet.
fn of_key_code(state: &mut State, id: WalletId, fp: [u8; 4], cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if state.busy() || cx.view.session.wallet(id).is_none() {
        return Effects::none();
    }
    state.set_open(Some(id), Vec::new());
    state.set_quiet();
    let fx = coded(state, CodeRow::Key(fp), false, cx);
    // No code to make: the wallet is not left standing.
    if !state.busy() {
        state.set_open(None, Vec::new());
    }
    fx
}

/// The made file of `row`'s account key of wallet `w`, put in the Outbox beside any of its name.
fn put_key_file(w: Option<&WalletView>, row: CodeRow, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let file = w.and_then(|w| match row {
        CodeRow::Key(fp) => one_key_file(w, fp, false, cx),
        CodeRow::Record(fp) => one_key_file(w, fp, true, cx),
        CodeRow::File(_) => None,
    });
    let Some((name, bytes)) = file else {
        return Effects::none();
    };
    Effects::none().change(
        PutOutboxBeside {
            name: Text::of(&name),
            bytes: Bytes::new(bytes),
            admit: Admit::Public(Admitted::AccountKey),
        },
        Text::of(&name),
        |name, done: Result<Placed, faraday_keys::Refusal>| match done {
            Ok(placed) => Msg::Put(placed.name, true),
            Err(_) => Msg::Put(name, false),
        },
    )
}

/// What the worker makes `row`'s code from, where the wallet has that row and a code of it.
fn code_from(w: &WalletView, row: CodeRow, cx: &Ctx<'_>) -> Option<CodeFrom> {
    match row {
        CodeRow::File(what) => {
            let held = address_waits(w, &cx.view);
            (offers(&w.policy, held, what) && row.has_code(held))
                .then(|| CodeFrom::File(what, Box::new(inputs_of(w, None, cx))))
        }
        CodeRow::Key(fp) => key_code(w, fp, false, cx).map(CodeFrom::Key),
        CodeRow::Record(fp) => key_code(w, fp, true, cx).map(CodeFrom::Key),
    }
}

/// A row's code goes to the worker, to show or to keep as a picture.
fn coded(state: &mut State, row: CodeRow, png: bool, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(w) = opened(state, &cx.view).filter(|_| !state.busy()) else {
        return Effects::none();
    };
    let Some(from) = code_from(w, row, cx) else {
        return Effects::none();
    };
    let work = Coding {
        ticket: state.begin(),
        id: w.id,
        from,
        png,
    };
    Effects::none().job(Job::new(MAKE, work, run_code))
}

/// Costs `record_check`'s derivations for a silent payments wallet. Show as QR: the descriptor
/// as every page shows one; a silent payments wallet's, which is its address, marked where no
/// loaded key has checked it and none where one contradicts it; another row's from the worker.
fn show(state: &mut State, row: CodeRow, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if row != CodeRow::File(PublicFile::Descriptor) {
        return coded(state, row, false, cx);
    }
    let Some(w) = opened(state, &cx.view).filter(|w| !address_waits(w, &cx.view)) else {
        return Effects::none();
    };
    let Some(record) = w.policy.silent() else {
        let text = w.policy.to_descriptor_checksummed();
        return Effects::none().out(Out::Code(CodeOf::Descriptor(w.id), text));
    };
    match record_check(cx.compute, cx.view.session.keys(), record) {
        RecordCheck::Differs => Effects::none().note(Toast::NoneMade),
        check => {
            let code = silent_code(w, record, check == RecordCheck::Matches);
            Effects::none().out(Out::PublicCode(Box::new(code)))
        }
    }
}

/// PNG: the descriptor's and Specter DIY's pictures are kinds of their own, in parts where one
/// code does not hold them; another row's is its one code.
fn png(state: &mut State, row: CodeRow, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match row {
        CodeRow::File(PublicFile::Descriptor) => make(state, PublicFile::DescriptorQr, None, cx),
        CodeRow::File(PublicFile::SpecterDiy) => make(state, PublicFile::SpecterDiyQr, None, cx),
        _ => coded(state, row, true, cx),
    }
}

/// Each file made for `wallet` put in the Outbox, a namesake replaced; its answer comes back as
/// `Msg::Went`, or `Msg::Put` where it was not put.
///
/// A text's picture goes as a public code's, and the pictures of one text's parts together.
fn put(ready: Ready, wallet: WalletId) -> Effects<Msg, Out> {
    let files = ready.files.into_iter().map(|(name, bytes)| {
        (
            faraday_present::wallet_files::sheet_admit(&name),
            name,
            bytes,
        )
    });
    let keys = ready
        .keys
        .into_iter()
        .map(|(name, bytes)| (Admitted::AccountKey, name, bytes));
    let mut fx = Effects::none();
    for (what, name, bytes) in files {
        fx = put_one(fx, wallet, what, Text::of(&name), Bytes::new(bytes));
    }
    for mut codes in ready.pictures {
        if codes.len() > 1 {
            let first = codes[0].0.clone();
            fx = fx.change(PutOutboxParts { files: codes }, first, |name, done| {
                Msg::Put(name, done.is_ok())
            });
        } else if let Some((name, png)) = codes.pop() {
            fx = put_one(fx, wallet, Admitted::Picture, name, png);
        }
    }
    for (what, name, bytes) in keys {
        fx = put_one(fx, wallet, what, Text::of(&name), Bytes::new(bytes));
    }
    fx
}

fn put_one(
    fx: Effects<Msg, Out>,
    wallet: WalletId,
    what: Admitted,
    name: Text,
    bytes: Bytes,
) -> Effects<Msg, Out> {
    fx.change(
        PutOutbox {
            name: name.clone(),
            bytes,
            admit: Admit::Public(what),
        },
        (wallet, name),
        |(wallet, name), done| match done {
            Ok(file) => Msg::Went(wallet, name, file),
            Err(_) => Msg::Put(name, false),
        },
    )
}

/// The checklist's **Make it** or **Make them**: the wallet's owned public inputs go to the
/// worker with what the item makes, in the form the plan chose. A wallet not in the session, an item that makes no
/// kind, or a making already under way is not started.
fn list(state: &mut State, order: &Order, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(w) = cx.view.session.wallet(order.wallet) else {
        return Effects::none();
    };
    let inputs = inputs_of(w, Some(order.omit), cx);
    let mut parts = parts(&inputs, order);
    if state.listing().is_some() || parts.is_empty() {
        return Effects::none();
    }
    // The account keys' files are made here, from the keys held, and go to the worker made.
    if order.item == Item::PublicFiles {
        parts.push(Part::Ready(account_key_files(w, cx)));
    }
    let work = Listing {
        id: w.id,
        item: order.item,
        parts,
        inputs,
    };
    state.set_listing(Some((w.id, order.item)));
    Effects::none().job(Job::new(MAKE, work, run_listing))
}

/// A press on a kind: the wallet's owned public inputs go to the worker. A kind the wallet is not
/// offered, a sheet with no wallet, or one making already is not started. `omit` is how many keys a
/// backup past its lock leaves off each split sheet; without one, the wallet's usual number.
fn make(
    state: &mut State,
    what: PublicFile,
    omit: Option<usize>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let Some(w) = state.open().and_then(|id| cx.view.session.wallet(id)) else {
        return Effects::none();
    };
    if state.busy() || !offers(&w.policy, address_waits(w, &cx.view), what) {
        return Effects::none();
    }
    let work = Work {
        ticket: state.begin(),
        what,
        inputs: inputs_of(w, omit, cx),
    };
    Effects::none().job(Job::new(MAKE, work, run))
}
