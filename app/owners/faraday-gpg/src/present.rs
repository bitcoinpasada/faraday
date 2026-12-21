use faraday_kernel::vaults::GpgBackup;
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_keys::vault::gpg_facts;
use faraday_organisms::content::{Block, Content, EmptyModel};
use faraday_organisms::sheet::{DialogModel, Head, HeadTone, SheetModel};
use faraday_organisms::{
    ButtonModel, ButtonsModel, CautionModel, Close, FieldModel, HoldModel, HoldTone, Icon, KeyFn,
    Offered, PublicField, QrModel, RevealForm, RowModel, Shown, Style, Typing,
};
use faraday_pgp::{fingerprint_text, utc_date};
use faraday_port::Text;
use faraday_port::values::Anchor;
use faraday_present::{Present, offer};
use faraday_strings::Strings;

use crate::fault::Fault;
use crate::make::{Making, On};
use crate::rules::{self, Unusable};
use crate::state::Revoking;
use crate::{Gpg, Model, Msg, Press, Refusal, State};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match self {
            Refusal::NoRestore => s.gpg_restore_no_public_key,
            Refusal::NoKey => s.gpg_no_key_selected,
            Refusal::Practice => s.gpg_practice_restores_nothing,
            Refusal::SelfTest => s.vault_load_after_selftest,
            Refusal::NoClock => s.gpg_this_computer_s,
            Refusal::ChooseTerm => s.gpg_choose_the_term,
            Refusal::TimeConflict => s.gpg_time_conflict,
            Refusal::Revoked(t) => {
                return Line::Filled(Text::fill(s.gpg_revoked, &[&utc_date(u64::from(*t))]));
            }
            Refusal::MakesNoKey => s.practice_refused,
            Refusal::NoName => s.gpg_a_key_needs_a_name,
            Refusal::WaitsForBackup => s.plan_a_key_made_here,
        })
    }
}

impl Refused for Refusal {}

/// How far in the future, as GnuPG says it: seconds below a day, then days.
fn span(s: &Strings, secs: u32) -> Text {
    match secs {
        1 => Text::fill(s.gpg_second, &["1"]),
        n if n < 86_400 => Text::fill(s.gpg_seconds, &[&Text::num(u64::from(n))]),
        n if n / 86_400 == 1 => Text::fill(s.gpg_day, &["1"]),
        n => Text::fill(s.gpg_days, &[&Text::num(u64::from(n / 86_400))]),
    }
}

impl Worded for Unusable {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Unusable::NoClock => Line::Fixed(s.gpg_this_computer_s),
            Unusable::Revoked(t) => {
                Line::Filled(Text::fill(s.gpg_revoked, &[&utc_date(u64::from(*t))]))
            }
            Unusable::Expired(t) => {
                Line::Filled(Text::fill(s.gpg_expired, &[&utc_date(u64::from(*t))]))
            }
            Unusable::Future(fp, secs) => Line::Filled(Text::fill(
                s.gpg_future,
                &[&rules::key_id(fp), &span(s, *secs)],
            )),
        }
    }
}

/// What a fault says (`docs/GPG-PAPERKEY.md` §4.4), the vault's name looked up in `names`.
fn fault_text(s: &Strings, f: &Fault, names: &[(faraday_keys::vault::VaultId, Text)]) -> Text {
    let num = |n: u32| Text::num(u64::from(n));
    let name_of = |id: &faraday_keys::vault::VaultId| {
        names
            .iter()
            .find(|(v, _)| v == id)
            .map_or("", |(_, n)| n.as_str())
    };
    match f {
        Fault::NotPublic => Text::of(s.gpg_restore_not_public),
        Fault::FileGone => Text::of(s.gpg_file_gone),
        Fault::Algorithm(a) => Text::fill(s.gpg_restore_algorithm, &[a]),
        Fault::Version(v) => Text::fill(s.gpg_restore_version, &[&num(u32::from(*v))]),
        Fault::Shape => Text::of(s.gpg_restore_shape),
        Fault::NoUserId => Text::of(s.gpg_restore_no_user_id),
        Fault::Format(v) => Text::fill(s.gpg_restore_format, &[&num(u32::from(*v))]),
        Fault::OtherKey(fp) => Text::fill(s.gpg_restore_other_key, &[&fingerprint_text(fp)]),
        Fault::OtherSubkey(fp) => Text::fill(s.gpg_restore_other_subkey, &[&fingerprint_text(fp)]),
        Fault::Count(n) => Text::fill(s.gpg_restore_count, &[&Text::num(*n as u64)]),
        Fault::Protected => Text::of(s.gpg_restore_protected),
        Fault::CrcAll => Text::of(s.gpg_restore_crc_all),
        Fault::Unreadable => Text::of(s.gpg_restore_unreadable),
        Fault::Mismatch => Text::of(s.gpg_restore_mismatch),
        Fault::NotOurs => Text::of(s.gpg_restore_not_ours),
        Fault::Chars => Text::of(s.gpg_restore_chars),
        Fault::Number { line, typed } => {
            Text::fill(s.gpg_restore_number, &[&num(*line), &num(*typed)])
        }
        Fault::Crc(n) => Text::fill(s.gpg_restore_crc, &[&num(*n)]),
        Fault::NotPaperkey => Text::of(s.gpg_restore_not_paperkey),
        Fault::CrcMissing => Text::of(s.gpg_restore_crc_missing),
        Fault::After(n) => Text::fill(s.gpg_restore_after, &[&num(*n)]),
        Fault::InVault(id) => Text::fill(s.vault_holds_key, &[name_of(id)]),
        Fault::NoVault => Text::of(s.secrets_no_vault_open),
        Fault::NotKept(why, id) => {
            faraday_present::vault_put::put_words(s, *why, Some(&Text::of(name_of(id))))
        }
        Fault::NoName => Text::of(s.gpg_a_key_needs_a_name),
        Fault::NoRandomness => Text::of(s.no_randomness),
        Fault::RemoveFirst => Text::of(s.gpg_restore_remove_first),
    }
}

/// A button of the page, offered as the page's one gate answers its press.
fn button<'s>(
    state: &State,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: Press,
) -> ButtonModel<'s, Press> {
    faraday_present::button::<Press, Gpg>(
        Shown::plain(label),
        style,
        (state, &Msg::Press(press.clone()), press),
        view,
    )
}

/// The Backup row of a key a backup flow made (`docs/BACKUP-FLOW.md` §8, `main`'s `backup_row`):
/// how many places are written, and **Continue the backup** until every one is.
fn backup_row<'s>(
    state: &State,
    view: &View<'_>,
    s: &'static Strings,
    backup: GpgBackup,
) -> Vec<Block<'s, Press>> {
    let label = Shown::plain(s.backup_flow_row);
    if backup.all {
        return vec![Block::Fact {
            label,
            value: Shown::plain(s.backup_flow_row_all),
            mono: false,
        }];
    }
    let value = if backup.written == 0 {
        Shown::plain(s.backup_flow_row_none)
    } else {
        Shown::made(Text::fill(
            s.backup_flow_row_some,
            &[
                &Text::num(backup.written as u64),
                &Text::num(backup.places as u64),
            ],
        ))
    };
    vec![
        Block::Warned { label, value },
        Block::Buttons(vec![button(
            state,
            view,
            s.backup_flow_continue,
            Style::Tonal,
            Press::Backup,
        )]),
    ]
}

fn lost<'s>(text: Text) -> Block<'s, Press> {
    Block::Lost(CautionModel {
        text: Shown::made(text),
        size: faraday_organisms::CautionSize::Body,
    })
}

/// The revocation's reason and description, and the button that makes it: the reason is GnuPG's
/// menu (`gpg --generate-revocation`), the description is optional.
fn revocation_form<'s>(
    state: &'s State,
    view: &View<'s>,
    s: &'static Strings,
    form: &'s Revoking,
    blocks: &mut Vec<Block<'s, Press>>,
) {
    blocks.push(Block::Heading(Shown::plain(s.vault_reason)));
    let reasons = [
        s.vault_reason_0,
        s.vault_reason_1,
        s.vault_reason_2,
        s.vault_reason_3,
    ];
    for (n, label) in (0u8..).zip(reasons) {
        let mut b = button(state, view, label, Style::Tonal, Press::Reason(n));
        b.chosen = form.reason == n;
        blocks.push(Block::Buttons(vec![b]));
    }
    blocks.push(Block::Field(FieldModel {
        keys: faraday_organisms::KeyFn::new(
            faraday_organisms::Typing::Public(faraday_organisms::PublicField::Label),
            Press::Key,
        ),
        edit: None,
        label: Some(Shown::plain(s.vaults_description)),
        text: Shown::made(Text::of(form.text.as_str())),
        focused: true,
        error: None,
        offered: Offered::No,
    }));
    blocks.push(Block::Buttons(vec![
        button(
            state,
            view,
            s.vault_make_the_revocation,
            Style::Filled,
            Press::MakeTheRevocation,
        ),
        button(
            state,
            view,
            s.vault_cancel,
            Style::Tonal,
            Press::RevocationCancel,
        ),
    ]));
}

/// The key shown: what it says of itself in public, its paperkey behind the eye, Sign.
fn key_blocks<'s>(
    state: &'s State,
    view: &View<'s>,
    s: &'static Strings,
    blocks: &mut Vec<Block<'s, Press>>,
) {
    let Some((vault, record)) = state.shown else {
        return;
    };
    let Some(r) = view.vaults.open().records(vault).get(record) else {
        return;
    };
    let Some(facts) = gpg_facts(r) else {
        return;
    };
    // Dates are the person's own zone (`main`'s `shown`); the key's own times stay UTC.
    let zone = view.settings.zone_min;
    let local = |t: u32| utc_date(rules::local_secs(u64::from(t), zone));
    let id = facts.user_ids.first().map_or("", |u| u.as_str());
    blocks.push(Block::Heading(Shown::made(Text::of(id))));
    blocks.push(Block::Fact {
        label: Shown::made(Text::fill(
            s.gpg_fingerprint,
            &[&fingerprint_text(&facts.fingerprint)],
        )),
        value: Shown::plain(""),
        mono: true,
    });
    blocks.push(Block::Fact {
        label: Shown::plain(s.gpg_subkey),
        value: Shown::made(fingerprint_text(&facts.subkey_fingerprint)),
        mono: true,
    });
    blocks.push(Block::Fact {
        label: Shown::plain(s.gpg_created),
        value: Shown::made(local(facts.created)),
        mono: false,
    });
    blocks.push(Block::Fact {
        label: Shown::plain(s.gpg_expires),
        value: if facts.expiry == 0 {
            Shown::plain(s.gpg_never)
        } else {
            Shown::made(local(facts.created.saturating_add(facts.expiry)))
        },
        mono: false,
    });
    if let Some(t) = rules::revoked_at(r) {
        blocks.push(lost(Text::fill(s.vault_revoked_date, &[&local(t)])));
    }
    let shown = state
        .paperkey
        .as_ref()
        .filter(|p| p.vault == vault && p.record == record);
    // The paperkey stands masked behind its eye, through the reveal part (DESIGN's Masked
    // secret): it is lent only while the eye is open on the answer to its own ask.
    let eye = button(state, view, s.gpg_show_paperkey, Style::Tonal, Press::Eye);
    blocks.push(faraday_present::reveal::block(
        &state.reveal,
        (),
        vec![(Shown::plain(s.gpg_paperkey), shown.map(|p| p.text.as_str()))],
        true,
        RevealForm::Masked {
            offered: eye.offered,
            show: Shown::plain(s.gpg_show_paperkey),
            hide: Shown::plain(s.gpg_hide_paperkey),
        },
    ));
    blocks.push(Block::Buttons(vec![button(
        state,
        view,
        s.gpg_sign_a_file,
        Style::Tonal,
        Press::Sign,
    )]));
    let kept = faraday_keys::vault::gpg_revocation_kept_at(r);
    blocks.push(Block::Fact {
        label: Shown::plain(s.vault_revocation_certificate),
        value: match kept {
            Some(t) => Shown::made(Text::fill(s.vault_kept_with_the_key, &[&local(t)])),
            None => Shown::plain(s.vault_none_kept),
        },
        mono: false,
    });
    if kept.is_none() && rules::revoked_at(r).is_none() {
        blocks.push(Block::Buttons(vec![button(
            state,
            view,
            s.gpg_keep_revocation_action,
            Style::Tonal,
            Press::KeepRevocation,
        )]));
    }
    // Export is offered for every key: one that keeps none has one made and kept first (F32).
    blocks.push(Block::Buttons(vec![
        button(
            state,
            view,
            s.vault_make_a_revocation,
            Style::Tonal,
            Press::MakeRevocation,
        ),
        button(
            state,
            view,
            s.vault_export_revocation,
            Style::Tonal,
            Press::ExportRevocation,
        ),
    ]));
    if let Some(form) = state.revoking.as_ref() {
        revocation_form(state, view, s, form, blocks);
    }
    // The term now, then the new term to choose: nothing is renewed until one is chosen.
    blocks.push(Block::Fact {
        label: Shown::plain(s.vault_renew_label),
        value: if facts.expiry == 0 {
            Shown::plain(s.vault_term_never)
        } else {
            Shown::made(Text::fill(
                s.vault_term_until,
                &[&local(facts.created.saturating_add(facts.expiry))],
            ))
        },
        mono: false,
    });
    let terms = [
        (s.vault_1_year, 1),
        (s.vault_2_years, 2),
        (s.vault_3_years, 3),
        (s.vault_5_years, 5),
        (s.vault_never, 0),
    ];
    blocks.push(Block::Buttons(
        terms
            .into_iter()
            .map(|(label, years)| {
                let mut b = button(state, view, label, Style::Tonal, Press::Term(years));
                b.chosen = state.term == Some(years);
                b
            })
            .collect(),
    ));
    // While its backup waits, Back up first stands where Renew does (`main`'s `gpg_rows`).
    let backup = state.backup(view);
    let (label, press) = match backup {
        Some(b) if !b.all => (s.backup_flow_first, Press::Backup),
        _ => (s.vault_renew, Press::Renew),
    };
    blocks.push(Block::Buttons(vec![button(
        state,
        view,
        label,
        Style::Tonal,
        press,
    )]));
    if let Some(b) = backup {
        blocks.extend(backup_row(state, view, s, b));
    }
    let mut qr = button(state, view, s.show_as_qr, Style::Tonal, Press::PublicCode);
    qr.chosen = state.public_code.is_some();
    blocks.push(Block::Buttons(vec![
        button(
            state,
            view,
            s.vault_export_public,
            Style::Tonal,
            Press::ExportPublic,
        ),
        qr,
    ]));
    if let Some(code) = state.public_code.as_ref() {
        blocks.push(Block::Code(QrModel {
            code,
            caption: Shown::plain(s.gpg_public_checks_signatures),
        }));
    }
    blocks.push(Block::Hold(HoldModel {
        label: Shown::plain(s.vault_hold_to_mark_revoked),
        tone: HoldTone::Warning,
        id: crate::HOLD,
        offered: offer::<Press, Gpg>(
            state,
            &Msg::Press(Press::MarkRevoked),
            Press::MarkRevoked,
            view,
        ),
    }));
}

/// The restore under way: the line being typed, those checked, what was refused.
fn restore_blocks<'s>(
    state: &'s State,
    view: &View<'s>,
    s: &'static Strings,
    blocks: &mut Vec<Block<'s, Press>>,
) {
    let Some(live) = state.restore.as_ref() else {
        if let Some(f) = &state.begin_fault {
            blocks.push(lost(fault_text(s, f, &state.names)));
        }
        if let Some((vault, set_aside)) = &state.kept {
            let name = state
                .names
                .iter()
                .find(|(v, _)| v == vault)
                .map_or("", |(_, n)| n.as_str());
            blocks.push(Block::Heading(Shown::plain(s.gpg_restore_title)));
            blocks.push(Block::Fact {
                label: Shown::made(Text::fill(s.gpg_restore_into, &[name])),
                value: Shown::plain(""),
                mono: false,
            });
            if *set_aside > 0 {
                blocks.push(Block::Fact {
                    label: Shown::made(Text::fill(
                        s.gpg_restore_set_aside,
                        &[&Text::num(*set_aside as u64)],
                    )),
                    value: Shown::plain(""),
                    mono: false,
                });
            }
        }
        return;
    };
    blocks.push(Block::Heading(Shown::plain(s.gpg_restore_title)));
    blocks.push(Block::Heading(Shown::made(Text::of(live.user_id.as_str()))));
    if let Some(fp) = &live.named {
        blocks.push(Block::Fact {
            label: Shown::made(Text::fill(s.gpg_fingerprint, &[fp])),
            value: Shown::plain(""),
            mono: true,
        });
    }
    let next = Text::num(u64::from(live.next()));
    let line = match live.lines() {
        Some(n) => Text::fill(s.gpg_restore_line_of, &[&next, &Text::num(n as u64)]),
        None => Text::fill(s.gpg_restore_line, &[&next]),
    };
    blocks.push(Block::Fact {
        label: Shown::made(line),
        value: Shown::plain(""),
        mono: false,
    });
    if !live.complete() {
        let mut line = faraday_present::text_field_model(
            &live.typed.read(0),
            Some(Shown::plain(s.gpg_restore_card)),
            true,
            offer::<Press, Gpg>(state, &Msg::Press(Press::Line), Press::Line, view),
            Press::LineAt,
            faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, Press::LineKey),
        );
        line.error = live
            .error
            .as_ref()
            .map(|f| Shown::made(fault_text(s, f, &state.names)));
        blocks.push(Block::Field(line));
        blocks.push(Block::Buttons(vec![
            button(state, view, s.gpg_restore_next, Style::Tonal, Press::Next),
            button(
                state,
                view,
                s.gpg_restore_scan_paperkey,
                Style::Tonal,
                Press::Scan,
            ),
        ]));
    } else if !state.keeps.live() {
        // While the vault owner is asked to keep the key, the button is not drawn: a second
        // press would make it again.
        blocks.push(Block::Buttons(vec![button(
            state,
            view,
            s.gpg_restore_button,
            Style::Filled,
            Press::Restore,
        )]));
    }
    if let Some(f) = &live.refused {
        blocks.push(lost(fault_text(s, f, &state.names)));
    }
}

/// The sheet of Files' public keys a restore begins from.
pub const RESTORE_SHEET: Anchor = Anchor {
    scope: "gpg.Restore",
    n: 0,
};
/// Where that sheet's scroll stands.
pub(crate) const RESTORE_SCROLL: Anchor = Anchor {
    scope: "gpg.Restore",
    n: 1,
};

/// **Restore a GPG key** (`docs/GPG-PAPERKEY.md` §4.1), declared to the sheet organism: Files'
/// public keys, a row each with its user ID and fingerprint, or where there is none the line that
/// says how one comes in; Cancel at its foot and as its way out (Back and Escape). None while no
/// restore was asked.
pub fn sheet<'s>(
    state: &'s State,
    view: &View<'s>,
    show: &Show<'s>,
) -> Option<(Anchor, DialogModel<'s, Press>)> {
    let sheet = state.sheet.as_ref()?;
    let s = show.strings();
    let mut body = Vec::new();
    if sheet.rows.is_empty() {
        // The kit has no empty state yet: the line stands as a fact with no value.
        if sheet.pending.is_empty() {
            body.push(Block::Fact {
                label: Shown::plain(s.gpg_restore_none),
                value: Shown::plain(""),
                mono: false,
            });
        }
    } else {
        let rows = sheet
            .rows
            .iter()
            .enumerate()
            .map(|(k, r)| {
                let press = Press::Pick(k as u32);
                RowModel::opens(
                    Shown::made(Text::of(r.user_id.as_str())),
                    Shown::made(Text::of(r.fingerprint.as_str())),
                    offer::<Press, Gpg>(state, &Msg::Press(press.clone()), press, view),
                )
            })
            .collect();
        body.push(Block::Rows(rows));
    }
    let cancel = button(
        state,
        view,
        s.vault_cancel,
        Style::Outlined,
        Press::PickCancel,
    );
    Some((
        RESTORE_SHEET,
        DialogModel {
            sheet: SheetModel {
                head: Some(Head {
                    icon: Icon::Keys.into(),
                    tone: HeadTone::Plain.paint(),
                    title: Shown::plain(s.gpg_restore_title),
                }),
                body: Content(body),
                foot: ButtonsModel::row(vec![cancel]),
                beside: Some(Press::PickCancel),
                close: Close::Press(Press::PickCancel),
                scroll: RESTORE_SCROLL,
            },
            want: 0.0,
        },
    ))
}

/// The signing page of the key shown: the Inbox's files with their ticks, and **Sign with {key}**
/// once Sign opened it (`main`'s signing page and `gpg_sign_sheet`).
fn sign_blocks<'s>(
    state: &'s State,
    view: &View<'s>,
    s: &'static Strings,
    blocks: &mut Vec<Block<'s, Press>>,
) {
    let Some(page) = state.sign.as_ref() else {
        return;
    };
    let inbox = view.session.inbox();
    blocks.push(Block::Heading(Shown::plain(s.gpg_sign_files_title)));
    let rows = page.rows(inbox);
    if rows.is_empty() {
        if page.pending.is_empty() {
            blocks.push(Block::Empty(EmptyModel {
                line: Shown::plain(s.gpg_sign_no_files),
                ways: Vec::new(),
            }));
        }
        return;
    }
    for (k, f) in rows.iter().enumerate() {
        let k = k as u32;
        let line = Text::fill(
            s.gpg_sign_file_line,
            &[f.name.as_str(), &Text::num(f.size as u64)],
        );
        let mut tick = button(state, view, "", Style::Tonal, Press::Tick(k));
        tick.label = Shown::made(line);
        tick.chosen = page.ticked(f);
        blocks.push(Block::Buttons(vec![tick]));
        let hex = faraday_crypto::hex::encode_string(&f.hash[..8]);
        blocks.push(Block::Fact {
            label: Shown::made(Text::fill("{}…", &[hex.as_str()])),
            value: Shown::plain(""),
            mono: true,
        });
        if let Some(text) = &f.text {
            let open = page.shown.contains(&f.hash);
            blocks.push(Block::Buttons(vec![button(
                state,
                view,
                if open {
                    s.gpg_sign_hide_text
                } else {
                    s.gpg_sign_show_text
                },
                Style::Text,
                Press::ShowText(k),
            )]));
            if open {
                blocks.push(Block::Fact {
                    label: Shown::plain(""),
                    value: Shown::secret(text.as_str()),
                    mono: false,
                });
            }
        }
    }
    blocks.push(Block::Buttons(vec![
        button(
            state,
            view,
            s.gpg_sign_tick_all,
            Style::Tonal,
            Press::TickAll,
        ),
        button(state, view, s.vault_sign, Style::Filled, Press::SignSheet),
    ]));
    if !page.sheet {
        return;
    }
    let id = state
        .shown
        .and_then(|(v, r)| view.vaults.open().records(v).get(r))
        .and_then(gpg_facts)
        .and_then(|f| f.user_ids.first().cloned())
        .unwrap_or_default();
    blocks.push(Block::Heading(Shown::made(Text::fill(
        s.vault_sign_sheet_title,
        &[id.as_str()],
    ))));
    let now = rules::clock(view.clock.known());
    blocks.push(Block::Fact {
        label: Shown::plain(s.vault_signature_time),
        value: match now {
            Some(t) => Shown::made(rules::clock_reading(u64::from(t), view.settings.zone_min)),
            None => Shown::plain(s.set_time_not_known),
        },
        mono: false,
    });
    blocks.push(Block::Buttons(vec![button(
        state,
        view,
        s.vault_set_the_time,
        Style::Tonal,
        Press::SetTime,
    )]));
    let chosen = page.chosen(inbox).len();
    let label = match chosen {
        0 => Shown::plain(s.vault_hold_to_sign),
        1 => Shown::plain(s.vault_hold_to_sign_1_file),
        n => Shown::made(Text::fill(
            s.vault_hold_to_sign_files,
            &[&Text::num(n as u64)],
        )),
    };
    blocks.push(Block::Hold(HoldModel {
        label,
        tone: HoldTone::Primary,
        id: crate::SIGN_HOLD,
        offered: if now.is_some() && chosen > 0 {
            offer::<Press, Gpg>(state, &Msg::Press(Press::SignHold), Press::SignHold, view)
        } else {
            Offered::No
        },
    }));
    blocks.push(Block::Buttons(vec![button(
        state,
        view,
        s.vault_cancel,
        Style::Tonal,
        Press::SignCancel,
    )]));
}

/// The signatures the last signing put in the Outbox, each with **Show as QR**, and the code of the
/// one shown: the armoured signature as one code, what it signs and by whom (`docs/QR.md` §4).
fn written_blocks<'s>(
    state: &'s State,
    view: &View<'s>,
    s: &'static Strings,
    blocks: &mut Vec<Block<'s, Press>>,
) {
    let Some(page) = state.sign.as_ref().filter(|p| !p.written.is_empty()) else {
        return;
    };
    let by = state
        .shown
        .and_then(|(v, r)| view.vaults.open().records(v).get(r))
        .and_then(gpg_facts)
        .and_then(|f| f.user_ids.first().cloned())
        .unwrap_or_default();
    for (k, w) in page.written.iter().enumerate() {
        let asc = Text::fill("{}.asc", &[w.file.as_str()]);
        blocks.push(Block::Fact {
            label: Shown::made(Text::fill(s.gpg_gpg_signature, &[&asc])),
            value: Shown::plain(""),
            mono: false,
        });
        let code = page.code.as_ref().filter(|(at, _)| *at == k);
        let mut qr = button(
            state,
            view,
            s.show_as_qr,
            Style::Tonal,
            Press::SignatureCode(k as u32),
        );
        qr.chosen = code.is_some();
        blocks.push(Block::Buttons(vec![qr]));
        if let Some((_, code)) = code {
            blocks.push(Block::Code(QrModel {
                code,
                caption: Shown::made(Text::fill(s.gpg_signs, &[w.file.as_str()])),
            }));
            blocks.push(Block::Fact {
                label: Shown::made(Text::fill(s.gpg_signer_line, &[by.as_str()])),
                value: Shown::plain(""),
                mono: false,
            });
        }
    }
}

/// **Make a key**'s form (F32): the name and the email, the user ID they make, the term (GnuPG's
/// 3 years at first), **Make the key** and Cancel, and why the last press made nothing. The
/// button is not drawn while the key is being made, so a second press makes no second key.
fn make_blocks<'s>(
    state: &'s State,
    view: &View<'s>,
    s: &'static Strings,
    form: &'s Making,
    blocks: &mut Vec<Block<'s, Press>>,
) {
    blocks.push(Block::Heading(Shown::plain(s.vault_make_a_key)));
    blocks.push(Block::Field(faraday_present::text_field_model(
        &form.name.read(0),
        Some(Shown::plain(s.vaults_name)),
        form.on == On::Name,
        offer::<Press, Gpg>(state, &Msg::Press(Press::Name), Press::Name, view),
        Press::NameAt,
        KeyFn::new(Typing::Public(PublicField::Name), Press::NameKey),
    )));
    blocks.push(Block::Field(faraday_present::text_field_model(
        &form.email.read(0),
        Some(Shown::plain(s.vaults_email)),
        form.on == On::Email,
        offer::<Press, Gpg>(state, &Msg::Press(Press::Email), Press::Email, view),
        Press::EmailAt,
        KeyFn::new(Typing::Public(PublicField::Label), Press::EmailKey),
    )));
    blocks.push(Block::Fact {
        label: Shown::plain(s.vault_user_id),
        value: Shown::made(form.user_id()),
        mono: false,
    });
    blocks.push(Block::Heading(Shown::plain(s.vault_expires)));
    let terms = [
        (s.vault_1_year, 1),
        (s.vault_2_years, 2),
        (s.vault_3_years, 3),
        (s.vault_5_years, 5),
        (s.vault_never, 0),
    ];
    blocks.push(Block::Buttons(
        terms
            .into_iter()
            .map(|(label, years)| {
                let mut b = button(state, view, label, Style::Tonal, Press::MakeTerm(years));
                b.chosen = form.years == years;
                b
            })
            .collect(),
    ));
    let mut row = Vec::new();
    if !state.draws.live() && !state.makes.live() {
        row.push(button(
            state,
            view,
            s.vault_make_the_key,
            Style::Filled,
            Press::MakeKey,
        ));
    }
    row.push(button(
        state,
        view,
        s.vault_cancel,
        Style::Tonal,
        Press::MakeCancel,
    ));
    blocks.push(Block::Buttons(row));
    if let Some(f) = &form.fault {
        blocks.push(lost(fault_text(s, f, &form.names)));
    }
}

impl Present for Gpg {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let s = show.strings();
        let mut blocks = Vec::new();
        if let Some(form) = state.making.as_ref() {
            make_blocks(state, view, s, form, &mut blocks);
        }
        key_blocks(state, view, s, &mut blocks);
        sign_blocks(state, view, s, &mut blocks);
        written_blocks(state, view, s, &mut blocks);
        restore_blocks(state, view, s, &mut blocks);
        Model(Content(blocks))
    }
}
