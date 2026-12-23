use faraday_kernel::medium::Words;
use faraday_kernel::{CodeOf, Line, Refused, ScanFor, Show, View, Worded};
use faraday_organisms::viewfinder::{Picture, Seen};
use faraday_organisms::{Offered, Shown, Style};
use faraday_present::aids::Aids;
use faraday_present::{Present, offer};
use faraday_qr::send::Format;
use faraday_scan_part::{Card, Way, said};
use faraday_strings::EN;
use faraday_text::Text;

use crate::model::{CameraRow, CardView, ChoiceRow, Foot, QrSheet, Sheet};
use crate::{Model, Msg, Press, QrView, Refusal, Said, Scan, State, Title, way};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match self {
            Refusal::StickIn => Line::Fixed(EN.read_need_no_stick),
            Refusal::ReadOnly => Line::Fixed(EN.vault_error_read_only),
        }
    }
}

impl Refused for Refusal {}

/// The scanner is titled for what its opener asked for.
fn title(ask: ScanFor, view: &View<'_>) -> Text {
    if let ScanFor::WalletKey(wallet) = ask
        && let Some(w) = view.session.wallet(wallet)
    {
        return Text::fill(EN.scan_key_for_wallet, &[&w.name]);
    }
    if let ScanFor::Xpub(n) | ScanFor::SlotKey(n) = ask {
        return Text::fill(EN.scan_title_xpub, &[&Text::num(u64::from(n))]);
    }
    Text::of(match ask {
        ScanFor::Psbt => EN.scan_title_psbt,
        ScanFor::CheckSent => EN.signer_scan_sent,
        ScanFor::CheckReturned => EN.signer_scan_returned,
        ScanFor::Key | ScanFor::WalletKey(_) | ScanFor::AddKey => EN.scan_scan_a_seedqr,
        ScanFor::Sweep => EN.catalog_sweep_key,
        ScanFor::Cosigner => EN.scan_title_cosigner,
        ScanFor::Krux => EN.scan_title_krux,
        ScanFor::Wallet | ScanFor::Description => EN.scan_title_description,
        ScanFor::Address => EN.scan_title_address,
        ScanFor::Message | ScanFor::CheckMessage => EN.message_scan_title,
        ScanFor::Entries => EN.scan_title_totp,
        ScanFor::Paperkey => EN.gpg_restore_scan_paperkey,
        ScanFor::GpgPublic => EN.gpg_restore_scan,
        ScanFor::Text | ScanFor::CheckCopy | ScanFor::CheckKef | ScanFor::CheckSeedQr { .. } => {
            EN.scan_scan_your_copy
        }
        ScanFor::File => EN.scan_scan_what_you,
        ScanFor::Any
        | ScanFor::Home
        | ScanFor::HomeForSlot
        | ScanFor::Invoice
        | ScanFor::SeedCompare => EN.scan_scan_a_qr_code,
        ScanFor::ToolText => EN.tools_scan_title,
        ScanFor::Transfer => EN.scan_receive_into_downloads,
        ScanFor::OtsHeader => EN.ots_scan_title,
        ScanFor::OtsFileHash => EN.ots_scan_hash_title,
        ScanFor::MultisigSetup => EN.mscheck_scan_title,
        // Named above, before the match: its title carries the key's number.
        ScanFor::Xpub(_) | ScanFor::SlotKey(_) => EN.scan_title_xpub,
    })
}

/// The keys a wallet's key scanner takes, a line per key not here: "Key 2 · 1A2B3C4D" (`main`'s
/// `wallet_key_lines`). None for any other scan.
fn wallet_keys(ask: ScanFor, view: &View<'_>) -> Vec<Text> {
    let ScanFor::WalletKey(wallet) = ask else {
        return Vec::new();
    };
    let Some(w) = view.session.wallet(wallet) else {
        return Vec::new();
    };
    let held = view.session.keys();
    let keys = w.policy.keys().iter().map(|k| k.fingerprint());
    keys.enumerate()
        .filter_map(|(n, fp)| Some((n, fp?)))
        .filter(|(_, fp)| held.find(*fp).is_none())
        .map(|(n, fp)| {
            Text::fill(
                EN.scan_key_key,
                &[&Text::num(n as u64 + 1), &faraday_organisms::fp_text(fp.0)],
            )
        })
        .collect()
}

/// The ways over, the last filled; one that loads a key is dimmed (offered with the refusal)
/// while a stick is in.
fn ways(state: &State, view: &View<'_>, card: &Card) -> Vec<Foot> {
    let last = card.ways().len().saturating_sub(1);
    card.ways()
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let press = Press::Go(i);
            Foot {
                label: way(w, &EN),
                style: if i == last {
                    Style::Filled
                } else {
                    Style::Tonal
                },
                offered: offer::<Press, Scan>(state, &Msg::Press(press.clone()), press, view),
            }
        })
        .collect()
}

/// The Qr sheet of the view on show: the frame its turn has come to, and the choices.
fn qr_sheet<'s>(q: &'s QrView, view: &View<'s>) -> QrSheet<'s> {
    let mut rows = Vec::new();
    let formats = q.formats();
    if !formats.is_empty() {
        rows.push(ChoiceRow {
            items: formats
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    let label = match f {
                        Format::Ur => EN.qr_ur,
                        Format::Bbqr => EN.qr_bbqr,
                        Format::Parts => EN.qr_parts,
                    };
                    (label, Press::QrFormat(i))
                })
                .collect(),
            chosen: formats.iter().position(|f| *f == q.format_now()),
        });
    }
    if !q.one_code() && q.count() > 1 {
        rows.push(ChoiceRow {
            items: [EN.qr_small, EN.qr_medium, EN.qr_large]
                .into_iter()
                .enumerate()
                .map(|(i, l)| (l, Press::QrPart(i)))
                .collect(),
            chosen: Some(q.part_now()),
        });
        rows.push(ChoiceRow {
            items: [EN.qr_speed_2, EN.qr_speed_3, EN.qr_speed_5]
                .into_iter()
                .enumerate()
                .map(|(i, l)| (l, Press::QrSpeed(i)))
                .collect(),
            chosen: Some(q.speed_now()),
        });
    }
    let at = q.frame_at(view.clock.now_ms);
    let made = crate::made(q.made(), &EN);
    let subtitle = if q.count() > 1 {
        Text::fill(
            EN.qr_frame_count,
            &[
                &made,
                &Text::num(at as u64 + 1),
                &Text::num(q.count() as u64),
            ],
        )
    } else {
        made
    };
    let title = match q.title() {
        Title::Made(t) => t.clone(),
        Title::Of(of) => match of {
            CodeOf::Address => Text::of(EN.explore_address),
            CodeOf::PublicKey => Text::of(EN.explore_public_key),
            CodeOf::ExtendedKey => Text::of(EN.explore_extended_key),
            CodeOf::Message => Text::of(EN.message_signed_message),
            CodeOf::SentText => Text::of(EN.transfer_text_sheet_title),
            // "Savings · wallet descriptor": the wallet's name while the session holds it.
            CodeOf::NodeId(_) => Text::of(EN.code_view_node_id),
            CodeOf::Transaction => Text::of(EN.decode_card_transaction),
            CodeOf::FinishedTransaction => Text::of(EN.act_finished_tx),
            CodeOf::SignedPsbt => Text::of(EN.act_signed_psbt),
            CodeOf::NextPsbt => Text::of(EN.act_psbt_for_the_next),
            CodeOf::SilentAddress(fp) => Text::fill(
                EN.silent_silent_payment,
                &[faraday_organisms::fp_text(*fp).as_str()],
            ),
            CodeOf::SilentRecord(_) => Text::of(EN.silent_silent_payments_record),
            CodeOf::SilentDns(_) => Text::of(EN.silent_silent_payments_dns_record),
            CodeOf::Descriptor(id) => view.session.wallet(*id).map_or_else(
                || Text::of(EN.descriptor_row_descriptor),
                |w| Text::fill(EN.code_view_wallet_descriptor, &[w.name.as_str()]),
            ),
        },
    };
    let counted = if q.count() > 1 {
        Text::fill(
            EN.qr_sheet_frame_count,
            &[
                &title,
                &Text::num(at as u64 + 1),
                &Text::num(q.count() as u64),
            ],
        )
    } else {
        title.clone()
    };
    QrSheet {
        title,
        counted,
        subtitle,
        caution: q.caution(),
        tag: if q.secret() {
            EN.qr_secret_whoever_scans
        } else {
            EN.qr_public_safe_to_scan
        },
        code: q.code(at),
        next_at: q.next_at(view.clock.now_ms),
        whole: q.whole(),
        rows,
        // One static code of public content is kept as a picture with its label (`main`'s
        // `offers_png`): "PNG for the stick".
        png: q.offers_png(view).then(|| Foot {
            label: Text::fill(EN.qr_png, &[Words::of(&EN, view.facts.medium).for_the()]),
            style: Style::Outlined,
            offered: Offered::Yes(Press::QrPng),
        }),
        done: Foot {
            label: Text::of(EN.qr_done),
            style: Style::Filled,
            offered: Offered::Yes(Press::QrDone),
        },
    }
}

/// The newest frame, lent to the viewfinder.
fn picture(state: &State) -> Option<Picture<'_>> {
    state.frame.as_ref().map(|f| Picture {
        width: f.width,
        height: f.height,
        luma: f.luma.expose().as_slice(),
        chroma: f.chroma.as_ref().map(|c| c.expose().as_slice()),
    })
}

/// The code the scanner saw in the last few frames, where it was in the frame it scanned.
fn outline(state: &State) -> Option<Seen> {
    state.seen.map(|s| Seen {
        width: s.width,
        height: s.height,
        corners: s.corners,
        read: s.read,
    })
}

impl Present for Scan {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        if let Some(q) = state.qr() {
            return Model::Qr(Box::new(qr_sheet(q, view)));
        }
        let Some(ask) = state.ask else {
            return Model::Closed;
        };
        let read = state.read();
        let on = |label: &'static str, style, press: Press| Foot {
            label: Text::of(label),
            style,
            offered: offer::<Press, Scan>(state, &Msg::Press(press.clone()), press, view),
        };
        match read.card() {
            Some(card) => {
                let (kind, secret) = (card.kind(), card.masked());
                let mut foot = vec![
                    on(EN.read_again, Style::Text, Press::Again),
                    on(
                        if card.filed().is_some() {
                            EN.scan_done
                        } else {
                            EN.scan_cancel
                        },
                        Style::Outlined,
                        Press::Cancel,
                    ),
                ];
                if matches!(ask, ScanFor::Key | ScanFor::WalletKey(_) | ScanFor::AddKey) {
                    foot.insert(
                        1,
                        on(EN.scan_type_the_words, Style::Outlined, Press::WordsInstead),
                    );
                }
                foot.extend(ways(state, view, card));
                Model::Scan(Box::new(Sheet {
                    title: title(ask, view),
                    keys: Vec::new(),
                    state: Text::new(),
                    parts: None,
                    picture: None,
                    seen: None,
                    corner: None,
                    enlarged: false,
                    never_real: false,
                    cameras: Vec::new(),
                    pane: state.in_pane(),
                    card: Some(CardView {
                        label: EN.read_label,
                        kind: said::label(kind, &EN),
                        secret: kind.secret(),
                        facts: card.facts().iter().map(|f| crate::fact(f, &EN)).collect(),
                        masked: secret,
                        mask: EN.read_text_masked,
                        eye: match secret {
                            Some((_, true)) => EN.tip_hide,
                            _ => EN.tip_show,
                        },
                        not_kept: card.not_kept().then_some(EN.read_not_kept),
                        stick_in: (view.facts.stick_in()
                            && card.ways().iter().any(Way::loads_a_key))
                        .then_some(EN.read_need_no_stick),
                    }),
                    foot,
                    samples: Vec::new(),
                    own_code: false,
                }))
            }
            None => {
                // The line inside the picture: what the scan last said, else why the camera gives
                // none, else that it has sent nothing for `NO_PICTURE_MS`, else what it is doing.
                let line = match read.note() {
                    Some(note) => said::note(note, &EN),
                    None => match state.failed {
                        Some(why) => crate::words::camera_failed(why, &EN),
                        None if state.silent => Text::of(EN.scan_no_picture),
                        None if state.frame.is_none() => Text::of(EN.scan_starting_the_camera),
                        None if state.poor(view.clock.now_ms) => Text::of(EN.scan_hold_square_hint),
                        None => Text::of(EN.scan_hold_the_code),
                    },
                };
                let cameras = &view.facts.cameras;
                Model::Scan(Box::new(Sheet {
                    title: title(ask, view),
                    picture: picture(state),
                    seen: outline(state),
                    // The enlarged picture holds nothing beside it but Put back.
                    keys: if state.enlarged {
                        Vec::new()
                    } else {
                        wallet_keys(ask, view)
                    },
                    state: line,
                    parts: read.parts_read(),
                    corner: (!state.enlarged).then_some((EN.scan_enlarge, Press::Enlarge)),
                    enlarged: state.enlarged,
                    never_real: view.mode.online
                        && !state.enlarged
                        && matches!(
                            ask,
                            ScanFor::Key
                                | ScanFor::AddKey
                                | ScanFor::Home
                                | ScanFor::HomeForSlot
                                | ScanFor::SlotKey(_)
                                | ScanFor::Sweep
                        ),
                    // The choice is drawn where there is more than one camera, in the plain
                    // sheet; the enlarged picture holds nothing beside it but Put back.
                    cameras: if cameras.len() > 1 && !state.enlarged {
                        let at = state.camera_at(cameras);
                        cameras
                            .iter()
                            .enumerate()
                            .map(|(i, c)| CameraRow {
                                name: c.name.clone(),
                                chosen: i == at,
                                press: Press::Camera(i),
                            })
                            .collect()
                    } else {
                        Vec::new()
                    },
                    card: None,
                    pane: state.in_pane(),
                    foot: if state.enlarged {
                        vec![on(EN.scan_put_back, Style::Filled, Press::PutBack)]
                    } else {
                        let mut foot = Vec::new();
                        // A scan of a seed offers its typed way.
                        if matches!(ask, ScanFor::Key | ScanFor::WalletKey(_) | ScanFor::AddKey) {
                            foot.push(on(
                                EN.scan_type_the_words,
                                Style::Outlined,
                                Press::WordsInstead,
                            ));
                        }
                        // Paste only where the shell has a clipboard.
                        if state.pastes() && view.facts.abilities.clipboard {
                            foot.push(on(EN.scan_paste, Style::Outlined, Press::Paste));
                        }
                        foot.push(on(EN.scan_cancel, Style::Outlined, Press::Cancel));
                        foot
                    },
                    // Practice's sample pairs on Check a signer's scanners (MODES §5.3).
                    samples: [false, true]
                        .into_iter()
                        .filter(|&elsewhere| {
                            !state.enlarged && state.sample(elsewhere, view).is_some()
                        })
                        .collect(),
                    own_code: !state.enlarged && state.own_code(view),
                }))
            }
        }
    }

    /// Practice's sample pairs on Check a signer's scanners (MODES §5.3), Load sample PSBT and
    /// Load sample PSBT, signed elsewhere, while the scanner waits: handed to the host strip,
    /// never drawn in the scanner's foot.
    fn aids<'s>(model: &Model<'s>, view: &View<'s>, _show: &Show<'s>) -> Aids<'s, Press> {
        let mut aids = Aids::new(view);
        if let Model::Scan(sheet) = model {
            for &elsewhere in &sheet.samples {
                // The pair signed elsewhere keeps its words where the strip is narrow, so the two
                // never read alike; it goes into More first.
                let (label, short) = if elsewhere {
                    let all = EN.scan_sample_signed_elsewhere;
                    (all, all)
                } else {
                    (EN.scan_sample_psbt, EN.samples_aid_short)
                };
                aids.offer(
                    Shown::plain(label),
                    Shown::plain(short),
                    Offered::Yes(Press::Sample(elsewhere)),
                );
            }
            if sheet.own_code {
                aids.offer(
                    Shown::plain(EN.scan_sample_krux),
                    Shown::plain(EN.samples_aid_short),
                    Offered::Yes(Press::OwnCode),
                );
            }
        }
        aids
    }
}

impl Worded for Said {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Said::Cannot(fault) => {
                let why = crate::words::cannot(*fault, &EN);
                Line::Filled(Text::fill(EN.open_qr_cannot_make, &[why]))
            }
            Said::NothingToPaste => Line::Filled(Text::of(EN.pasted_nothing)),
            Said::WaitsBackup => Line::Fixed(EN.message_waits_backup),
            Said::NotKept => Line::Filled(Text::of(EN.krux_not_saved)),
            Said::Waits(name, medium) => Line::Filled(Text::fill(
                EN.toast_out_waits,
                &[name, show.medium(*medium).for_the()],
            )),
        }
    }
}
