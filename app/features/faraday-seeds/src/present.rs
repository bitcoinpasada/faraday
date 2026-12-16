use faraday_kernel::{Line, Show, View, Worded};
use faraday_organisms::PassModel;
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{
    ButtonModel, ButtonsModel, CautionModel, CautionSize, HoldModel, HoldTone, QrModel, Shown,
    Style,
};
use faraday_pass_field::Which;
use faraday_port::values::Anchor;
use faraday_present::{Present, offer, pass_model_keyed};
use faraday_strings::EN;
use faraday_text::Text;

use crate::read::{ReadAs, Sheet as ReadSheet, Source};
use crate::sweep::{Sheet as SweepSheet, Stop};
use crate::{Model, Msg, Press, Seeds, State};

pub(crate) const SCROLL: Anchor = Anchor {
    scope: "seeds.Scroll",
    n: 0,
};

/// The Sweep sheet's Hold to sign.
pub(crate) const HOLD: Anchor = Anchor {
    scope: "seeds.Hold",
    n: 2,
};

fn line_text(line: Line) -> Text {
    match line {
        Line::Fixed(s) => Text::of(s),
        Line::Filled(t) => t,
    }
}

fn button<'s>(
    state: &State,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: Press,
) -> ButtonModel<'s, Press> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: offer::<Press, Seeds>(state, &Msg::Press(press.clone()), press, view),
        chosen: false,
        icon: None,
    }
}

fn dialog<'s>(
    blocks: Vec<Block<'s, Press>>,
    foot: Vec<ButtonModel<'s, Press>>,
    beside: Option<Press>,
    close: faraday_organisms::Close<Press>,
) -> DialogModel<'s, Press> {
    DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(blocks),
            foot: ButtonsModel::row(foot),
            beside,
            close,
            scroll: SCROLL,
        },
        want: 0.0,
    }
}

fn lost<'s>(text: Text) -> Block<'s, Press> {
    Block::Lost(CautionModel {
        text: Shown::made(text),
        size: CautionSize::Body,
    })
}

/// The line for the id of the Krux code a seed came out of (`docs/KEF.md` §7.3): an id of 8 hex
/// characters is compared with the key's fingerprint, a difference only noted, since an id may
/// be anything; another id is shown as it is, as text or else as hex.
fn code_id_line(id: &[u8], plain: Option<faraday_bip::keys::Fingerprint>) -> Text {
    let Some(text) = faraday_codec::kef::id_text(id) else {
        let hex = Text::fill("0x{}", &[&faraday_crypto::hex::encode_string(id)]);
        return Text::fill(EN.kef_id_line, &[&hex]);
    };
    let fingerprint = text.len() == 8 && text.bytes().all(|b| b.is_ascii_hexdigit());
    match plain {
        Some(fp) if fingerprint => {
            let same = text.as_bytes().eq_ignore_ascii_case(&fp.to_hex());
            let line = if same {
                EN.kef_id_matches
            } else {
                EN.kef_id_differs
            };
            Text::fill(line, &[text])
        }
        Some(_) | None => Text::fill(EN.kef_id_line, &[text]),
    }
}

/// The seed passphrase sheet: the key the words make with no passphrase, and the choice: use it
/// as it is, add a passphrase typed twice, not this one, or cancel.
fn read<'s>(
    s: &'s ReadSheet,
    state: &State,
    view: &View<'s>,
    show: &Show<'s>,
) -> DialogModel<'s, Press> {
    use faraday_kernel::Worded as _;
    let on = |label, style, press| button(state, view, label, style, press);
    let title = match s.read_as() {
        Some(ReadAs::SeedQr) => EN.seed_read_seedqr_read,
        Some(ReadAs::Compact) => EN.seed_read_compact_read,
        // Nothing was read: a loaded key is asked for its passphrase.
        None if matches!(s.source, Source::Loaded(_)) => EN.seed_read_passphrase_label,
        Some(ReadAs::Words) | None => EN.seed_read_words_read,
    };
    let mut blocks = vec![Block::Headline(Shown::plain(title))];
    if let Some((n, name)) = s.key_of() {
        blocks.push(Block::Heading(Shown::made(Text::fill(
            EN.seed_read_key_of,
            &[&n.to_string(), name],
        ))));
    }
    // Why a wallet's key scanner asks: the seed alone is none of the wallet's keys.
    if let (Some(wallet), Some(fp)) = (s.wallet().and_then(|w| view.session.wallet(w)), s.plain())
        && !s.plain_is_the_wallets()
    {
        let why = crate::words::not_a_key(fp, &wallet.name);
        blocks.push(Block::Heading(Shown::made(why)));
    }
    if let Some(fp) = s.plain() {
        blocks.push(Block::Fact {
            label: Shown::plain(EN.seed_read_no_passphrase),
            value: Shown::made(Text::of(&fp.to_string().to_uppercase())),
            mono: true,
        });
    }
    if let Some(id) = s.code_id() {
        blocks.push(Block::Heading(Shown::made(code_id_line(id, s.plain()))));
    }
    let typing = !s.busy();
    if s.adding() {
        blocks.push(Block::Heading(Shown::plain(EN.seed_read_passphrase_label)));
        blocks.push(Block::Pass(asked(
            s.typing(),
            pass_model_keyed(
                s.pass().read(Which::First, typing, view),
                Press::Pass,
                faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, Press::PassKey),
            ),
        )));
        blocks.push(Block::Heading(Shown::plain(EN.seed_read_passphrase)));
        blocks.push(Block::Pass(asked(
            s.typing(),
            pass_model_keyed(
                s.pass().read(Which::Again, typing, view),
                Press::Pass,
                faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, Press::PassKey),
            ),
        )));
        if let Some(fp) = s.with() {
            blocks.push(Block::Fact {
                label: Shown::plain(EN.seed_read_with_passphrase),
                value: Shown::made(Text::of(&fp.to_string().to_uppercase())),
                mono: true,
            });
        }
    }
    if let Some(p) = s.problem() {
        blocks.push(lost(line_text(p.words(show))));
    }
    let mut foot = vec![on(EN.seed_read_cancel, Style::Text, Press::Cancel)];
    if s.spend().is_some() || s.plain_sheet() {
        foot.push(on(EN.seed_read_not_this_one, Style::Text, Press::Skip));
    }
    if s.xor() {
        foot.push(on(EN.read_go_xor, Style::Tonal, Press::Xor));
    }
    if s.kef() {
        foot.push(on(EN.kef_open_as, Style::Tonal, Press::Kef));
    }
    if s.adding() {
        foot.push(on(
            EN.seed_read_use_passphrase,
            Style::Filled,
            Press::WithPass,
        ));
    } else {
        foot.push(on(
            EN.seed_read_add_a_passphrase,
            Style::Tonal,
            Press::AddPass,
        ));
        foot.push(on(EN.seed_read_use_without, Style::Filled, Press::Plain));
    }
    dialog(
        blocks,
        foot,
        Some(Press::Cancel),
        faraday_organisms::Close::Press(Press::Cancel),
    )
}

/// The Sweep sheet: with no key read, the field; with one, the key's addresses; Scan until a PSBT is read; with a PSBT, its review and the hold; once signed, what was signed and Show as QR.
fn sweep<'s>(
    s: &'s SweepSheet,
    state: &State,
    view: &View<'s>,
    show: &Show<'s>,
) -> DialogModel<'s, Press> {
    let on = |label, style, press| button(state, view, label, style, press);
    let mut blocks = vec![Block::Headline(Shown::plain(EN.catalog_sweep_key))];
    let mut foot = vec![on(EN.sweep_done, Style::Text, Press::SweepDone)];
    if s.review().is_none() {
        foot.push(on(EN.sweep_scan, Style::Tonal, Press::SweepScan));
    }
    match s.name() {
        None => {
            blocks.push(Block::Field(faraday_organisms::FieldModel {
                keys: faraday_organisms::KeyFn::new(
                    faraday_organisms::Typing::Private,
                    Press::SweepKey,
                ),
                edit: None,
                label: Some(Shown::plain(EN.sweep_field)),
                text: Shown::made(Text::repeated("•", s.typed_count())),
                focused: s.typing(),
                error: None,
                offered: offer::<Press, Seeds>(
                    state,
                    &Msg::Press(Press::SweepField),
                    Press::SweepField,
                    view,
                ),
            }));
            blocks.extend(faraday_present::never_real_seed(view.mode.online));
            foot.push(on(
                EN.sweep_use,
                if s.typed_count() > 0 {
                    Style::Filled
                } else {
                    Style::Outlined
                },
                Press::SweepUse,
            ));
        }
        Some(name) => {
            blocks.push(Block::Fact {
                label: Shown::plain(EN.sweep_key_of),
                value: Shown::made(Text::of(name)),
                mono: true,
            });
            blocks.push(Block::Heading(Shown::plain(EN.sweep_not_kept)));
            if !s.compressed() {
                blocks.push(Block::Heading(Shown::plain(EN.wif_uncompressed)));
            }
            match (s.signed(), s.review()) {
                (Some(done), _) => {
                    let line = if done.hex.is_some() {
                        EN.sweep_signed_final
                    } else {
                        EN.sweep_signed_part
                    };
                    blocks.push(Block::Heading(Shown::made(Text::fill(
                        line,
                        &[&done.inputs.to_string()],
                    ))));
                    if let Some(code) = &done.qr {
                        blocks.push(Block::Code(QrModel {
                            code,
                            caption: Shown::plain(if done.hex.is_some() {
                                EN.sweep_qr_transaction
                            } else {
                                EN.sweep_qr_psbt
                            }),
                        }));
                    } else {
                        foot.push(on(EN.show_as_qr, Style::Filled, Press::SweepShowQr));
                    }
                }
                (None, Some(r)) => {
                    blocks.push(Block::Heading(Shown::made(Text::fill(
                        EN.sweep_from,
                        &[&r.from.0.to_string(), &faraday_organisms::btc(r.from.1)],
                    ))));
                    for (address, amount) in &r.inputs {
                        blocks.push(Block::Fact {
                            label: Shown::made(address.clone()),
                            value: Shown::made(amount.clone()),
                            mono: true,
                        });
                    }
                    if r.others > 0 {
                        blocks.push(Block::Heading(Shown::made(Text::fill(
                            EN.sweep_others,
                            &[&r.others.to_string()],
                        ))));
                    }
                    blocks.push(Block::Heading(Shown::plain(EN.sweep_to)));
                    for o in &r.outputs {
                        let whose = match &o.wallet {
                            Some((name, change, index)) => Text::fill(
                                EN.sweep_to_wallet,
                                &[
                                    name,
                                    if *change {
                                        EN.address_note_change
                                    } else {
                                        EN.address_note_receive
                                    },
                                    &index.to_string(),
                                ],
                            ),
                            None => Text::of(EN.sweep_to_other),
                        };
                        blocks.push(Block::Fact {
                            label: Shown::made(o.address.clone()),
                            value: Shown::made(o.amount.clone()),
                            mono: true,
                        });
                        blocks.push(Block::Heading(Shown::made(whose)));
                    }
                    let fee = r
                        .fee
                        .clone()
                        .unwrap_or_else(|| Text::of(EN.step_fee_not_known));
                    blocks.push(Block::Heading(Shown::made(Text::fill(
                        EN.sweep_fee,
                        &[&fee],
                    ))));
                    for w in &r.warnings {
                        let line = if w.blocked {
                            EN.sweep_warning_blocked
                        } else if w.holdable {
                            EN.sweep_warning_danger
                        } else {
                            EN.sweep_warning_not_holdable
                        };
                        blocks.push(lost(Text::of(line)));
                    }
                    match r.stop {
                        Some(Stop::NoInputs) => blocks.push(lost(Text::of(EN.sweep_no_inputs))),
                        // The first warning shown, which may not be the one that blocks.
                        Some(Stop::Warning(_)) => {}
                        None => blocks.push(Block::Hold(HoldModel {
                            label: Shown::plain(EN.sweep_hold),
                            tone: HoldTone::Primary,
                            id: HOLD,
                            offered: offer::<Press, Seeds>(
                                state,
                                &Msg::Press(Press::SweepHold),
                                Press::SweepHold,
                                view,
                            ),
                        })),
                    }
                }
                (None, None) => {
                    for (kind, address, code) in s.addresses() {
                        blocks.push(Block::Heading(Shown::plain(match kind {
                            faraday_bip::keys::ScriptType::Legacy => EN.sweep_legacy,
                            faraday_bip::keys::ScriptType::NestedSegwit => EN.sweep_nested,
                            faraday_bip::keys::ScriptType::NativeSegwit
                            | faraday_bip::keys::ScriptType::Taproot => EN.sweep_native,
                        })));
                        match code {
                            Some(code) => blocks.push(Block::Code(QrModel {
                                code,
                                caption: Shown::made(address.clone()),
                            })),
                            None => blocks.push(Block::Heading(Shown::made(address.clone()))),
                        }
                    }
                }
            }
        }
    }
    if let Some(p) = s.problem() {
        blocks.push(lost(line_text(p.words(show))));
    }
    dialog(
        blocks,
        foot,
        None,
        faraday_organisms::Close::Press(Press::SweepDone),
    )
}

impl Present for Seeds {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let sheet = if let Some(s) = state.read().sheet() {
            Some(read(s, state, view, show))
        } else {
            state.sweep().up().map(|s| sweep(s, state, view, show))
        };
        Model { sheet }
    }
}

/// A passphrase field drawn focused only while typing was asked for: one carried in fills the
/// fields and asks for no typing, so no keyboard rises over the sheet until a field is pressed.
fn asked(typing: bool, mut m: PassModel<'_, Press>) -> PassModel<'_, Press> {
    m.focused &= typing;
    m
}
