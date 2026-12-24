use faraday_kernel::medium::stick_in_the_way;
use faraday_kernel::session::{self, Admit, Draw, FileKind, PublicFile, PutOutbox, TakeFile};
use faraday_kernel::shared::Changed;
use faraday_kernel::{Carried, Ctx, Effects, Feature, FileId, Job, Notice, Public, View, vaults};
use faraday_keys::Refusal as KeysRefusal;
use faraday_keys::vault::sb_field as f;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_sb::Policy;
use faraday_vault::records::kind;

use crate::facts::{Failure, is_image, shown};
use crate::make::{self, MakeRefusal};
use crate::msg::Part;
use crate::release::{self, judge};
use crate::said::Said;
use crate::state::{Backup, Collect, Got, Making, Page, Put, Stage, State, Subject, Then};
use crate::{JOB_MAKE, Msg, Out, Press, SecureBoot};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// Practice makes no key a person could take away (A32).
    Practice,
    /// An ask is in flight: the sheet takes no press but Close (A26), and a second Make waits
    /// for the first.
    Waiting,
}

type Fx = Effects<Msg, Out>;

impl Feature for SecureBoot {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Fx) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Fx {
        match msg {
            Msg::Press(p) => press(state, p, cx),
            Msg::Open(subject, backup) => open(state, subject, backup, &cx.view),
            Msg::Close => {
                state.close();
                Effects::none()
            }
            Msg::Away => {
                state.away = state.subject.is_some();
                Effects::none()
            }
            Msg::Again => {
                state.away = false;
                Effects::none()
            }
            Msg::Make { by, owner } => make_keys(state, by, owner, &cx.view),
            Msg::Drew(ticket, drew) => drew_for(state, ticket, drew, cx),
            Msg::Taken(ticket, part, taken) => taken_for(state, ticket, part, taken, cx),
            Msg::Made(ticket, made) => match state.take_make(ticket) {
                Some(Making::Pool { by }) => Effects::none().out(Out::Made(by, made)),
                Some(Making::Draw { .. }) | None => Effects::none(),
            },
            Msg::Put(ticket, put) => put_for(state, ticket, put, &cx.view),
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Fx {
        match notice {
            Notice::Left => state.close(),
            Notice::Shared(Changed::Vaults(
                vaults::Changed::Closed(id) | vaults::Changed::Edited(id),
            )) => {
                if state.subject.as_ref().is_some_and(|s| s.vault == *id) {
                    refresh(state, &cx.view);
                }
            }
            Notice::Shared(Changed::Session(session::Changed::FileGone(id))) => {
                if state.picked.as_ref().is_some_and(|(file, _)| file == id) {
                    state.picked = None;
                    if state.page != Page::Keys {
                        state.page = Page::Images;
                    }
                }
            }
            // A lock that stopped drops the job's answer (05 §7.2): the backup flow's pooled
            // Make is answered with an error and its slot cleared, so the next Make is taken.
            // A draw is an ask and is answered after a stop.
            Notice::LockStopped => {
                return match state
                    .making
                    .take_if(|(_, m)| matches!(m, Making::Pool { .. }))
                {
                    Some((_, Making::Pool { by })) => {
                        Effects::none().out(Out::Made(by, Box::new(Err(MakeRefusal::Stopped))))
                    }
                    Some((_, Making::Draw { .. })) | None => Effects::none(),
                };
            }
            Notice::Hide
            | Notice::Facts(_)
            | Notice::Shared(
                Changed::Vaults(
                    vaults::Changed::Opened(_)
                    | vaults::Changed::Nonces
                    | vaults::Changed::Keys(_)
                    | vaults::Changed::Loaded(_)
                    | vaults::Changed::WalletSaved(..)
                    | vaults::Changed::MovedIn(..),
                )
                | Changed::Session(
                    session::Changed::KeyCame(_)
                    | session::Changed::KeyGone(_)
                    | session::Changed::WalletCame(_)
                    | session::Changed::WalletGone(_)
                    | session::Changed::FileCame(_)
                    | session::Changed::Held(_)
                    | session::Changed::Renamed
                    | session::Changed::HeldReleased(_)
                    | session::Changed::HeldByFlow(_)
                    | session::Changed::Network(_),
                )
                | Changed::Settings(_),
            ) => {}
        }
        Effects::none()
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Make { .. } if view.mode.practice => Some(Refusal::Practice),
            Msg::Press(Press::Close | Press::Back | Press::Images) => None,
            Msg::Press(_) if state.pending.is_some() => Some(Refusal::Waiting),
            Msg::Make { .. }
            | Msg::Press(_)
            | Msg::Open(..)
            | Msg::Close
            | Msg::Away
            | Msg::Again
            | Msg::Drew(..)
            | Msg::Taken(..)
            | Msg::Made(..)
            | Msg::Put(..) => None,
        }
    }
}

/// The place of the subject's record in its vault, when it is still there.
fn place(view: &View<'_>, subject: &Subject) -> Option<usize> {
    view.vaults
        .open()
        .records(subject.vault)
        .of(kind::SECURE_BOOT)
        .find(|(_, r)| r.public(f::OWNER) == Some(&subject.owner[..]))
        .map(|(i, _)| i)
}

/// What the record shows, read again; the sheet goes down when the record is gone.
fn refresh(state: &mut State, view: &View<'_>) {
    let read = state.subject.as_ref().and_then(|s| {
        let i = place(view, s)?;
        shown(view.vaults.open().records(s.vault).get(i)?)
    });
    match read {
        Some(shown) => state.shown = Some(shown),
        None => state.close(),
    }
}

fn open(state: &mut State, subject: Subject, backup: Option<Backup>, view: &View<'_>) -> Fx {
    let read = place(view, &subject)
        .and_then(|i| view.vaults.open().records(subject.vault).get(i))
        .and_then(shown);
    let Some(read) = read else {
        return Effects::none();
    };
    state.close();
    state.subject = Some(subject);
    state.shown = Some(read);
    state.backup = backup;
    Effects::none()
}

fn policy(state: &State) -> Policy {
    if state.own_only {
        Policy::OwnKeysOnly
    } else {
        Policy::Windows
    }
}

/// An image of the Inbox, by what the Inbox holds now.
fn image(view: &View<'_>, file: FileId) -> Option<(Text, bool)> {
    let item = view.session.inbox().iter().find(|f| f.id == file)?;
    is_image(item.name.as_str()).then(|| (item.name.clone(), item.kind == FileKind::EfiImage))
}

/// The Inbox's file of this name, in letters of either case.
fn named(view: &View<'_>, name: &str) -> Option<FileId> {
    view.session
        .inbox()
        .iter()
        .find(|f| faraday_fat::same_name(f.name.as_str(), name))
        .map(|f| f.id)
}

fn press(state: &mut State, press: Press, cx: &Ctx<'_>) -> Fx {
    let view = &cx.view;
    match press {
        Press::OwnOnly(own) => {
            state.own_only = own;
            Effects::none()
        }
        Press::Images => {
            // Leaving the page forgets the ask: its ticket then drops the late answer.
            state.pending = None;
            if state.page == Page::Keys {
                state.page = Page::Images;
                state.picked = None;
                state.checked = None;
            } else {
                state.reset();
            }
            Effects::none()
        }
        Press::Back => {
            state.pending = None;
            state.picked = None;
            state.page = Page::Images;
            Effects::none()
        }
        Press::Close => {
            state.close();
            Effects::none()
        }
        Press::BackUp => back_up(state),
        Press::Randomness => Effects::none().out(Out::Randomness),
        Press::Enrol => enrol(state, view),
        Press::Pick(file) => {
            if state.waits() {
                return back_up(state);
            }
            collect(state, view, file, Then::Pick)
        }
        Press::Sign => {
            if state.waits() {
                return back_up(state);
            }
            match state.picked.as_ref().map(|(file, _)| *file) {
                Some(file) => collect(state, view, file, Then::Sign),
                None => Effects::none(),
            }
        }
        Press::Check(file) => check(state, view, file),
    }
}

/// The keys wait for their backup: the sheet goes down and the backup flow opens where it stands
/// (`main`'s `flow_resume_selected`, which leaves the record's page).
fn back_up(state: &mut State) -> Fx {
    let owner = state.subject.as_ref().map(|s| s.owner);
    state.close();
    match owner {
        Some(owner) => Effects::none().out(Out::BackUp(owner)),
        // quiet: the sheet went down since the press was drawn.
        None => Effects::none(),
    }
}

/// The enrolment files: the backup first when the key waits, Set the time when the time is not
/// asked, nothing without the record, the clock's words without a clock, then the draw.
fn enrol(state: &mut State, view: &View<'_>) -> Fx {
    if state.waits() {
        return back_up(state);
    }
    if view.clock.checked().is_none() {
        return Effects::none().out(Out::SetTime);
    }
    let Some(subject) = state.subject.clone() else {
        return Effects::none();
    };
    if place(view, &subject).is_none() {
        return Effects::none();
    }
    let Some(now) = view.clock.known() else {
        return Effects::none().note(Said::Clock);
    };
    let ticket = state.begin(Stage::Enrol { subject, now });
    draw(ticket, "secure boot enrolment", 32)
}

fn draw(ticket: u32, what: &'static str, n: usize) -> Fx {
    Effects::none().change(Draw { what, n }, ticket, Msg::Drew)
}

/// Makes the keys for the backup flow: the time asked first, the clock, then the draw.
fn make_keys(state: &mut State, by: faraday_kernel::Ticket, owner: Text, view: &View<'_>) -> Fx {
    if view.clock.checked().is_none() {
        return Effects::none()
            .out(Out::SetTime)
            .out(Out::Made(by, Box::new(Err(MakeRefusal::TimeAsked))));
    }
    let Some(now) = view.clock.known() else {
        return Effects::none().out(Out::Made(by, Box::new(Err(MakeRefusal::Clock))));
    };
    // The flow asks once at a time, so a Make still in flight is one its Cancel gave up: the
    // new one takes its place, and what the old one made comes to no one and wipes.
    let given_up = matches!(state.making, Some((_, Making::Pool { .. })));
    let ticket = state.begin_make(Making::Draw { by, owner, now });
    let fx = if given_up {
        Effects::none().stop(crate::JOB_MAKE)
    } else {
        Effects::none()
    };
    // The seed, then the blinding seed.
    fx.and(draw(ticket, "secure boot", 64))
}

/// Asks for the image and the sums beside it, to judge the image.
fn collect(state: &mut State, view: &View<'_>, file: FileId, then: Then) -> Fx {
    let Some(subject) = state.subject.as_ref() else {
        return Effects::none();
    };
    if place(view, subject).is_none() {
        return Effects::none();
    }
    let Some((name, efi)) = image(view, file) else {
        return Effects::none();
    };
    let sums = named(view, faraday_sb::release::SUMS);
    let signature = named(view, faraday_sb::release::SUMS_SIGNATURE);
    let waiting = |id: Option<FileId>| id.map_or(Got::Absent, |_| Got::Waiting);
    let c = Collect {
        file,
        name,
        efi,
        then,
        // A file that is no image is judged without reading it.
        image: if efi { Got::Waiting } else { Got::Absent },
        sums: waiting(sums),
        signature: waiting(signature),
    };
    let asks = [
        (efi.then_some(file), Part::Image),
        (sums, Part::Sums),
        (signature, Part::Signature),
    ];
    if c.complete() {
        // Nothing to take: a file that is no image, and no sums beside it.
        return judged(state, c, view.settings.version);
    }
    let ticket = state.begin(Stage::Collect(c));
    let mut fx = Effects::none();
    for (id, part) in asks {
        if let Some(id) = id {
            fx = fx.change(TakeFile(id), (ticket, part), taken);
        }
    }
    fx
}

fn taken(c: (u32, Part), done: Result<Bytes, KeysRefusal>) -> Msg {
    Msg::Taken(c.0, c.1, done)
}

/// Checks an image's signature against the key's db certificate.
fn check(state: &mut State, view: &View<'_>, file: FileId) -> Fx {
    let Some(subject) = state.subject.as_ref() else {
        return Effects::none();
    };
    let Some(i) = place(view, subject) else {
        return Effects::none();
    };
    let has_cert = view
        .vaults
        .open()
        .records(subject.vault)
        .get(i)
        .is_some_and(|r| r.public(f::DB_CERT).is_some());
    let Some(item) = view.session.inbox().iter().find(|f| f.id == file) else {
        return Effects::none();
    };
    if !has_cert || !is_image(item.name.as_str()) {
        return Effects::none();
    }
    let name = item.name.clone();
    let ticket = state.begin(Stage::Checking { name });
    Effects::none().change(TakeFile(file), (ticket, Part::Image), taken)
}

fn drew_for(
    state: &mut State,
    ticket: u32,
    drew: Result<Bytes, session::NoRandomness>,
    cx: &Ctx<'_>,
) -> Fx {
    if let Some(Making::Draw { by, owner, now }) = state.take_make(ticket) {
        // A stick put in since the press makes no keys (`main`'s `flow_make_work`).
        if stick_in_the_way(cx.view.facts).is_some() {
            return Effects::none().out(Out::Made(by, Box::new(Err(MakeRefusal::PullFirst))));
        }
        let Ok(drawn) = drew else {
            return Effects::none().out(Out::Made(by, Box::new(Err(MakeRefusal::NoRandomness))));
        };
        let ticket = state.begin_make(Making::Pool { by });
        let input = make::Input {
            ticket,
            drawn,
            owner,
            own_only: state.own_only,
            now,
        };
        return Effects::none().job(Job::new(JOB_MAKE, input, work));
    }
    let Some(stage) = state.take(ticket) else {
        return Effects::none();
    };
    let view = &cx.view;
    match stage {
        Stage::Enrol { subject, now } => {
            let Some(seed) = drew.ok().and_then(|b| make::seed(b.expose(), 0)) else {
                return Effects::none().note(Said::NoRandomness);
            };
            let Some(i) = place(view, &subject) else {
                return Effects::none();
            };
            let made = view
                .vaults
                .open()
                .sb_enrolment(subject.vault, i, &seed, policy(state), now);
            match made {
                Some(Ok(files)) => put_all(state, files, Put::Enrolment),
                Some(Err(e)) => Effects::none().note(Said::Failed(Failure::from(e))),
                None => Effects::none(),
            }
        }
        Stage::Signing(c) => sign(state, c, drew, cx),
        Stage::Collect(_) | Stage::Checking { .. } | Stage::Putting { .. } => Effects::none(),
    }
}

fn work(input: make::Input, c: &faraday_crypto::work::Compute) -> Msg {
    let (ticket, made) = make::make(input, c);
    Msg::Made(ticket, Box::new(made))
}

/// The files into the Outbox, one ask each, counted under one ticket.
fn put_all(state: &mut State, files: Vec<(Text, Vec<u8>)>, what: Put) -> Fx {
    let asked = u32::try_from(files.len()).unwrap_or(u32::MAX);
    if asked == 0 {
        return Effects::none();
    }
    // Public files: the enrolment's certificates and lists, or the image signed.
    let kind = match what {
        Put::Enrolment => PublicFile::Enrolment,
        Put::Signed(_) => PublicFile::EfiImage,
    };
    let ticket = state.begin(Stage::Putting {
        asked,
        answered: 0,
        put: 0,
        what,
    });
    let mut fx = Effects::none();
    for (name, bytes) in files {
        fx = fx.change(
            PutOutbox {
                name,
                bytes: Bytes::new(bytes),
                admit: Admit::Public(kind),
            },
            ticket,
            Msg::Put,
        );
    }
    fx
}

/// The signature's blinding is drawn: the image is judged once more as the Inbox held it when
/// the hold began, and signed only when it is a release's boot program.
fn sign(
    state: &mut State,
    c: Collect,
    drew: Result<Bytes, session::NoRandomness>,
    cx: &Ctx<'_>,
) -> Fx {
    let view = &cx.view;
    if state.waits() {
        return back_up(state);
    }
    let Some(seed) = drew.ok().and_then(|b| make::seed(b.expose(), 0)) else {
        return Effects::none().note(Said::NoRandomness);
    };
    let Some(subject) = state.subject.as_ref() else {
        return Effects::none();
    };
    let Some(i) = place(view, subject) else {
        return Effects::none();
    };
    let Some(bytes) = c.image.bytes() else {
        return Effects::none();
    };
    let Ok(release) = release::check(
        c.efi,
        bytes,
        c.sums.bytes(),
        c.signature.bytes(),
        view.settings.version,
    ) else {
        return Effects::none();
    };
    let signed = view
        .vaults
        .open()
        .sb_sign_image(subject.vault, i, &seed, &release, bytes);
    match signed {
        Some(Ok(signed)) => put_all(state, vec![(c.name.clone(), signed)], Put::Signed(c.name)),
        Some(Err(e)) => Effects::none().note(Said::Failed(Failure::from(e))),
        None => Effects::none(),
    }
}

fn taken_for(
    state: &mut State,
    ticket: u32,
    part: Part,
    taken: Result<Bytes, KeysRefusal>,
    cx: &Ctx<'_>,
) -> Fx {
    let view = &cx.view;
    if matches!(state.pending, Some((t, Stage::Checking { .. })) if t == ticket) {
        let Some(Stage::Checking { name }) = state.take(ticket) else {
            return Effects::none();
        };
        return match taken {
            Ok(bytes) => checked(state, &name, bytes.expose(), view),
            Err(_) => Effects::none(),
        };
    }
    let Some((t, Stage::Collect(c))) = state.pending.as_mut() else {
        return Effects::none();
    };
    if *t != ticket {
        return Effects::none();
    }
    let got = match (&part, taken) {
        (_, Ok(bytes)) => Got::Is(bytes.expose().clone()),
        // The image gone from the Inbox is no image to judge: nothing is said.
        (Part::Image, Err(_)) if c.efi => {
            state.pending = None;
            return Effects::none();
        }
        (_, Err(_)) => Got::Absent,
    };
    match part {
        Part::Image => c.image = got,
        Part::Sums => c.sums = got,
        Part::Signature => c.signature = got,
    }
    if !c.complete() {
        return Effects::none();
    }
    let Some(Stage::Collect(c)) = state.take(ticket) else {
        return Effects::none();
    };
    judged(state, c, view.settings.version)
}

/// The image judged: shown on the Sign page, or signed.
fn judged(state: &mut State, c: Collect, running: &str) -> Fx {
    let verdict = judge(
        c.efi,
        c.image.bytes().unwrap_or(&[]),
        c.sums.bytes(),
        c.signature.bytes(),
        running,
    );
    match c.then {
        Then::Pick => {
            state.picked = Some((c.file, verdict));
            state.page = Page::Sign(c.file);
            Effects::none()
        }
        Then::Sign if !verdict.passed() => Effects::none().note(Said::Refused(verdict)),
        Then::Sign => {
            let ticket = state.begin(Stage::Signing(c));
            draw(ticket, "secure boot signing", 32)
        }
    }
}

/// What image `name`'s signature is against the key's db certificate.
fn checked(state: &mut State, name: &Text, bytes: &[u8], view: &View<'_>) -> Fx {
    let Some(subject) = state.subject.as_ref() else {
        return Effects::none();
    };
    let Some(i) = place(view, subject) else {
        return Effects::none();
    };
    let Some(cert) = view
        .vaults
        .open()
        .records(subject.vault)
        .get(i)
        .and_then(|r| r.public(f::DB_CERT))
    else {
        return Effects::none();
    };
    let line = crate::said::check_line(name, faraday_sb::pe::check(bytes, cert));
    state.checked = Some(line.clone());
    Effects::none().note(Said::Checked(line))
}

fn put_for(
    state: &mut State,
    ticket: u32,
    put: Result<FileId, KeysRefusal>,
    view: &View<'_>,
) -> Fx {
    let Some((
        t,
        Stage::Putting {
            asked,
            answered,
            put: put_n,
            ..
        },
    )) = state.pending.as_mut()
    else {
        return Effects::none();
    };
    if *t != ticket {
        return Effects::none();
    }
    *answered += 1;
    if put.is_ok() {
        *put_n += 1;
    }
    if *answered < *asked {
        return Effects::none();
    }
    let Some(Stage::Putting { put, what, .. }) = state.take(ticket) else {
        return Effects::none();
    };
    if put == 0 {
        return Effects::none();
    }
    match what {
        Put::Enrolment => Effects::none().note(Said::Enrolled {
            n: put,
            medium: view.facts.medium,
        }),
        Put::Signed(name) => {
            state.reset();
            Effects::none().note(Said::Signed {
                name,
                medium: view.facts.medium,
            })
        }
    }
}
