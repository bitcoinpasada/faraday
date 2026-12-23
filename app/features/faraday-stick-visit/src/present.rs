use core::marker::PhantomData;

use faraday_kernel::medium::Words;
use faraday_kernel::session::{FileKind, FileView};
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content, EmptyModel, MoreRow};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, Offered, Paint, Role, RowModel, Shown, Style,
};
use faraday_port::storage::StickInfo;
use faraday_present::{Present, file_says, offer};
use faraday_strings::{EN, Strings};
use faraday_text::{Text, text};

use crate::words;
use crate::{Model, Msg, Press, Refusal, State, StickVisit, Unprotected};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match self {
            Refusal::NoStick => Line::Fixed(EN.stick_visit_no_stick),
            Refusal::SecretHeld => Line::Fixed(EN.stick_visit_secret_held),
            Refusal::MessageHeld => Line::Fixed(EN.message_waits_backup),
            Refusal::Removed { medium, keys } => {
                let medium = Words::of(&EN, *medium).cap();
                Line::Filled(match *keys {
                    0 => Text::fill(EN.sticks_changed_removed_only, &[medium]),
                    n => Text::fill(
                        EN.sticks_changed_removed,
                        &[
                            medium,
                            &Text::num(n as u64),
                            if n == 1 {
                                EN.sticks_changed_key
                            } else {
                                EN.sticks_changed_keys
                            },
                        ],
                    ),
                })
            }
        }
    }
}

impl Refused for Refusal {}

/// A control and the press it sends, through the one gate.
pub(crate) fn control(
    state: &State,
    view: &View<'_>,
    label: Shown<'static>,
    style: Style,
    press: Press,
    on: bool,
) -> ButtonModel<'static, Press> {
    ButtonModel {
        label,
        style,
        offered: if on {
            offer::<Press, StickVisit>(state, &Msg::Press(press.clone()), press, view)
        } else {
            Offered::No
        },
        chosen: false,
        icon: None,
    }
}

fn row(
    state: &State,
    view: &View<'_>,
    (name, line): (&Text, Text),
    tag: Option<(&'static str, Paint)>,
    chosen: bool,
    press: Option<Press>,
) -> RowModel<'static, Press> {
    RowModel {
        headline: Shown::made(name.clone()),
        supporting: Shown::made(line),
        trailing: tag.map(|(t, p)| (Shown::plain(t), p)),
        offered: match press {
            Some(p) => offer::<Press, StickVisit>(state, &Msg::Press(p.clone()), p, view),
            None => Offered::No,
        },
        chosen,
        whole: false,
        chevron: false,
    }
}

/// How the Outbox file is held: public, sealed under a passphrase, or an unprotected secret.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Exposure {
    Public,
    Sealed,
    Secret,
}

fn exposure(kind: FileKind, secret: bool) -> Exposure {
    if secret {
        Exposure::Secret
    } else if kind == FileKind::Vault {
        Exposure::Sealed
    } else {
        Exposure::Public
    }
}

fn caution(text: Text) -> CautionModel<'static> {
    CautionModel {
        text: Shown::made(text),
        size: CautionSize::Label,
    }
}

/// The notice of the secret files left on a stick: its label, how many and which.
fn notice_line(s: &'static Strings, u: &Unprotected) -> Text {
    let list = Text::joined(&u.names, ", ");
    match u.names.len() {
        1 => Text::fill(s.unprotected_one, &[&u.label, &list]),
        n => Text::fill(s.unprotected_many, &[&u.label, &Text::num(n as u64), &list]),
    }
}

/// A row's ⋮: its press and its tooltip.
fn more(s: &'static Strings, press: Press) -> (Press, Shown<'static>) {
    (press, Shown::plain(s.tip_more))
}

/// In Faraday's column: the Outbox by who may read it, the Inbox's files to copy out, Write, and
/// the last write's receipt.
pub(crate) fn faraday(
    state: &State,
    view: &View<'_>,
    s: &'static Strings,
    stick: Option<&StickInfo>,
    usable: bool,
) -> Content<'static, Press> {
    let m = view.facts.medium;
    let mut blocks = Vec::new();
    // The settings file, which is no Outbox file: its row stands, with its tick, while a choice
    // differs from the boot stick's file (`main`'s `settings_changed`).
    let settings = usable && view.settings.differs_from_stick;
    if settings {
        blocks.push(Block::MoreRows(vec![MoreRow {
            row: row(
                state,
                view,
                (&Text::of(crate::SETTINGS_FILE), Text::of(s.visit_settings)),
                Some((s.visit_public, Role::OnSurfaceVariant.paint())),
                state.settings_on(view),
                Some(Press::Settings),
            ),
            button: None,
            more: None,
        }]));
    }
    let outbox = view.session.outbox();
    let same = |f: &FileView| stick.is_some_and(|st| state.same.on(st, &f.name, f.id));
    for (group, label) in [
        (Exposure::Public, s.files_public),
        (Exposure::Sealed, s.files_written_sealed),
        (Exposure::Secret, s.files_unprotected_secrets),
    ] {
        let rows: Vec<MoreRow<'static, Press>> = outbox
            .iter()
            .filter(|f| exposure(f.kind, f.secret) == group)
            .map(|f| {
                let says = file_says::outbox(view, s, f, words::kind_name(s, f.kind));
                let held = says.held;
                let (tag, tone) = if !held && usable && same(f) {
                    (Words::of(s, m).on_this_cap(), Role::Ok)
                } else {
                    says.tag
                };
                MoreRow {
                    row: row(
                        state,
                        view,
                        (&f.name, says.line),
                        Some((tag, tone.paint())),
                        state.out.contains(&f.name),
                        (usable && !held).then_some(Press::Out(f.id)),
                    ),
                    button: None,
                    more: Some(more(s, Press::FileMenu(f.id))),
                }
            })
            .collect();
        if rows.is_empty() {
            continue;
        }
        let head = text!("{} · {}", label, rows.len());
        blocks.push(Block::Heading(Shown::made(head)));
        blocks.push(Block::MoreRows(rows));
    }
    if outbox.is_empty() {
        blocks.push(Block::Empty(EmptyModel {
            line: Shown::made(Text::fill(
                s.visit_nothing_waits,
                &[Words::of(s, m).for_the()],
            )),
            ways: Vec::new(),
        }));
    }
    // The Inbox's files, written from here to the stick.
    let held = crate::ticks::held_on_stick(state, view);
    let inbox = view.session.inbox();
    if !inbox.is_empty() {
        let head = text!("{} · {}", Words::of(s, m).from_the_cap(), inbox.len());
        blocks.push(Block::Heading(Shown::made(head)));
        let rows = inbox
            .iter()
            .map(|f| {
                let on_it = held.contains(&f.name);
                let (line, says) = file_says::inbox(view, s, f, words::kind_name(s, f.kind));
                let (tag, tone) = if on_it {
                    (Words::of(s, m).on_this_cap(), Role::OnSurfaceVariant)
                } else {
                    says
                };
                let pick = usable && !on_it && !f.secret;
                MoreRow {
                    row: row(
                        state,
                        view,
                        (&f.name, Text::of(line)),
                        Some((tag, tone.paint())),
                        state.from_inbox.contains(&f.name),
                        pick.then_some(Press::Inbox(f.id)),
                    ),
                    button: None,
                    more: Some(more(s, Press::FileMenu(f.id))),
                }
            })
            .collect();
        blocks.push(Block::MoreRows(rows));
    }
    if let Some(stick) = stick.filter(|_| usable) {
        let n = outbox
            .iter()
            .filter(|f| state.out.contains(&f.name))
            .count()
            + inbox
                .iter()
                .filter(|f| state.from_inbox.contains(&f.name))
                .count()
            + usize::from(settings && state.settings_on(view));
        let word = if n == 1 { s.visit_file } else { s.visit_files };
        let label = Text::fill(s.visit_write, &[&Text::num(n as u64), word]);
        let every = outbox
            .iter()
            .filter(|f| !f.secret)
            .filter(|f| !view.facts.held_files.holds(&f.name))
            .all(|f| state.out.contains(&f.name))
            && inbox
                .iter()
                .filter(|f| !f.secret && !held.contains(&f.name))
                .all(|f| state.from_inbox.contains(&f.name))
            && (!settings || state.settings_on(view));
        let all = if every {
            s.visit_unselect_all
        } else {
            s.visit_select_all
        };
        blocks.push(Block::Buttons(vec![
            control(
                state,
                view,
                Shown::plain(all),
                Style::Text,
                Press::OutAll,
                true,
            ),
            control(
                state,
                view,
                Shown::made(label),
                Style::Filled,
                Press::Write(stick.id.clone()),
                n > 0,
            ),
        ]));
    }
    if let Some(r) = &state.receipt {
        let head = match r.at {
            Some(t) => Text::fill(
                s.heading_written_to_time,
                &[
                    &r.label,
                    &words::time_of_day(t, view.settings.zone_min.unwrap_or(0)),
                ],
            ),
            None => Text::fill(s.heading_written_to_label, &[&r.label]),
        };
        blocks.push(Block::Good(caution(head)));
        let rows = r
            .files
            .iter()
            .map(|f| {
                let (word, paint) = match f.failed {
                    None => (s.receipt_rows_verified, Role::Ok.paint()),
                    Some(w) => (words::why(s, w), Role::Error.paint()),
                };
                row(
                    state,
                    view,
                    (&f.name, Text::new()),
                    Some((word, paint)),
                    false,
                    None,
                )
            })
            .collect();
        blocks.push(Block::Rows(rows));
    }
    Content(blocks)
}

/// Whether the files a spend's Lock and write sent are on the stick and checked: the page ends on
/// the card Finish has (`main`'s `signed_end`).
fn signed_end(state: &State) -> bool {
    state.signed_end
        && state.out.is_empty()
        && state.receipt.as_ref().is_some_and(|r| {
            // This write's, not the one before the lock.
            r.ticket == Some(state.write_ticket)
                && !r.files.is_empty()
                && r.files.iter().all(|f| f.failed.is_none())
        })
}

/// The name of On the stick's tab on one column (DESIGN §5, Files): "On {stick}" with the
/// stick shown, else "On the stick", or "On the card or stick" where the medium is a card's.
#[must_use]
pub fn on_the_stick(state: &State, view: &View<'_>, show: &Show<'_>) -> Text {
    let s = show.strings();
    let listed = &view.facts.sticks.listed;
    listed
        .get(state.shown.min(listed.len().saturating_sub(1)))
        .map_or_else(
            || Text::of(Words::of(s, view.facts.medium).on_the_cap()),
            |st| Text::fill(s.backups_on_stick, &[&st.label]),
        )
}

/// The stick's column: its chips, its files and what Import does; or why there is no stick to use.
fn stick_column(
    state: &State,
    view: &View<'_>,
    s: &'static Strings,
    stick: Option<&StickInfo>,
    usable: bool,
) -> Content<'static, Press> {
    let m = view.facts.medium;
    let mut blocks = vec![Block::Heading(Shown::plain(Words::of(s, m).on_the_cap()))];
    let listed = &view.facts.sticks.listed;
    if listed.len() > 1 {
        let chips = listed
            .iter()
            .enumerate()
            .map(|(k, st)| {
                let mut b = control(
                    state,
                    view,
                    Shown::made(st.label.clone()),
                    Style::Outlined,
                    Press::Stick(st.id.clone()),
                    true,
                );
                b.chosen = k == state.shown;
                b
            })
            .collect();
        blocks.push(Block::Buttons(chips));
    }
    let Some(st) = stick else {
        let line = if view.facts.sticks.attached {
            Text::fill(s.files_attached_unreadable, &[Words::of(s, m).noun()])
        } else {
            Text::fill(s.files_waiting_medium, &[Words::of(s, m).a_noun()])
        };
        blocks.push(Block::Heading(Shown::made(line)));
        return Content(blocks);
    };
    if let Some(u) = state.unprotected.iter().find(|u| u.stick == st.id) {
        blocks.push(Block::Lost(caution(notice_line(s, u))));
        // Its button, while the stick can be written to (`main` drew the notice only then).
        if usable {
            blocks.push(Block::Buttons(vec![control(
                state,
                view,
                Shown::plain(s.unprotected_delete),
                Style::Outlined,
                Press::DeleteUnprotected(st.id.clone()),
                true,
            )]));
        }
    }
    if !usable {
        // A stick in while something is held: Lock first.
        blocks.push(Block::Heading(Shown::made(Text::fill(
            s.files_lock_to_use,
            &[Words::of(s, m).noun()],
        ))));
        blocks.push(Block::Buttons(vec![control(
            state,
            view,
            Shown::plain(s.files_lock),
            Style::Filled,
            Press::Lock,
            true,
        )]));
        return Content(blocks);
    }
    if st.files.is_empty() {
        blocks.push(Block::Empty(EmptyModel {
            line: Shown::made(Text::fill(s.visit_no_files, &[Words::of(s, m).noun()])),
            ways: Vec::new(),
        }));
    }
    let rows = st
        .files
        .iter()
        .enumerate()
        .map(|(i, (name, size))| {
            let settings = crate::arrive::is_settings(name);
            let unread = crate::ticks::unread_why(st, name, *size);
            let vault = st.vaults.iter().any(|v| v == name);
            let line = if settings {
                Text::of(s.visit_settings)
            } else if let Some(u) = unread {
                Text::of(words::unread(s, u))
            } else if state
                .reading
                .iter()
                .any(|r| r.ask.stick == st.id && r.ask.name == *name)
            {
                Text::fill(s.visit_being_read, &[&words::size_text(s, *size)])
            } else {
                text!(
                    "{} · {}",
                    words::stick_kind(s, name, vault),
                    words::size_text(s, *size).as_str()
                )
            };
            // Only while Faraday holds it still: a file written from the Outbox has left it.
            let session = view.session;
            let held = (session.outbox().iter().chain(session.inbox()))
                .any(|f| state.same.on(st, name, f.id));
            let tag = held.then_some((s.visit_in_faraday, Role::Ok.paint()));
            let pick = !settings && unread.is_none();
            // Every file but the settings file has its ⋮ (F54).
            let menu = u16::try_from(i).ok().filter(|_| !settings);
            MoreRow {
                row: row(
                    state,
                    view,
                    (name, line),
                    tag,
                    state.inn.contains(name),
                    pick.then(|| Press::In(st.id.clone(), name.clone())),
                ),
                button: None,
                more: menu.map(|i| more(s, Press::Menu(st.id.clone(), i, name.clone()))),
            }
        })
        .collect();
    blocks.push(Block::MoreRows(rows));
    let n = state.inn.len();
    let word = if n == 1 { s.visit_file } else { s.visit_files };
    let import = Text::fill(s.visit_import, &[&Text::num(n as u64), word]);
    let mut buttons = Vec::new();
    if n > 0 {
        buttons.push(control(
            state,
            view,
            Shown::plain(s.visit_unselect_all),
            Style::Text,
            Press::InAll(st.id.clone()),
            true,
        ));
    }
    buttons.push(control(
        state,
        view,
        Shown::made(import),
        Style::Tonal,
        Press::Copy(st.id.clone()),
        n > 0,
    ));
    // Import and load: the ticked files come in, and the keys and wallets among them load once
    // the stick is pulled; with one PSBT alone ticked it reads Import and sign, and its review
    // opens once it is in (`main` drew it in Import and load's place).
    let load = match crate::ticks::sign_one(&state.inn) {
        Some(psbt) => Shown::made(Text::fill(s.visit_import_and_sign, &[psbt.as_str()])),
        None => Shown::plain(s.visit_import_and_load),
    };
    buttons.push(control(
        state,
        view,
        load,
        Style::Filled,
        Press::CopyLoad(st.id.clone()),
        n > 0,
    ));
    buttons.push(control(
        state,
        view,
        Shown::made(Text::fill(
            s.stick_name_button,
            &[Words::of(s, view.facts.medium).noun()],
        )),
        Style::Text,
        Press::StickName(st.id.clone()),
        true,
    ));
    buttons.push(control(
        state,
        view,
        Shown::plain(s.visit_delete_files),
        Style::Text,
        Press::DeleteFiles(st.id.clone()),
        true,
    ));
    blocks.push(Block::Buttons(buttons));
    Content(blocks)
}

impl Present for StickVisit {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let s = show.strings();
        let m = view.facts.medium;
        let listed = &view.facts.sticks.listed;
        let stick = listed.get(state.shown.min(listed.len().saturating_sub(1)));
        let holds = view.facts.holds;
        let usable = stick.is_some() && view.facts.clean && !(holds.kept || holds.typed);
        // Above the log, as on `main`: the stick's card is the one a stick's arrival brings up.
        let mut log = if usable && signed_end(state) {
            let next = [Press::SignAnother, Press::Lock, Press::PowerOff];
            faraday_present::end_card::end_card(s, m, 0, next.map(Offered::Yes))
        } else {
            Vec::new()
        };
        log.extend(state.log.iter().rev().take(2).map(|l| {
            let (t, ok) = words::logged(show, m, l);
            if ok {
                Block::Good(caution(t))
            } else {
                Block::Lost(caution(t))
            }
        }));
        Model {
            faraday: faraday(state, view, s, stick, usable),
            stick: stick_column(state, view, s, stick, usable),
            log: Content(log),
            held: PhantomData,
        }
    }
}
