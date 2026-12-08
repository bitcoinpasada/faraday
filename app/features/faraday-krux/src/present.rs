use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::Organism;
use faraday_organisms::content::{Block, Content};
use faraday_organisms::qr_grid::{GridWords, QrGridModel, copy_block_name};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, FieldEdit, FieldModel, KeyFn, Offered, QrModel,
    RevealForm, RowModel, Shown, Style, SwitchModel,
};
use faraday_pass_field::Which;
use faraday_present::{ChoiceLine, FlowPress, ShowFlow, pass_model_keyed};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::read::Stage;
use crate::rules::{BY_HAND_MAX_SIDE, IdChoice, Problem, side, sizes};
use crate::state::{Check, Field, Said, Source, wallet_offer};
use crate::{Answer, Krux, Own, Press, Refusal, Slot, Step, Toast};

type Pressed = FlowPress<Step, Press>;

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match self {
            Refusal::Stick => s.read_need_no_stick,
            Refusal::NoKey => s.kef_tool_not_this_key,
            Refusal::NoWallet => s.kef_tool_no_wallet,
            Refusal::Check => s.kef_refuse_passphrase,
            Refusal::Empty => s.kef_refuse_empty,
            Refusal::TooLong => s.krux_text_too_long,
            Refusal::Passphrase => s.kef_refuse_passphrase,
            Refusal::Options(Problem::Count) => s.kef_refuse_count,
            Refusal::Options(Problem::Id) => s.kef_refuse_id,
            Refusal::Options(Problem::Version) => s.kef_refuse_version,
        })
    }
}

impl Refused for Refusal {}

impl Worded for Toast {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Toast::Saved(name) => Line::Filled(Text::fill(s.krux_saved, &[name])),
            Toast::NotSaved => Line::Fixed(s.krux_not_saved),
        }
    }
}

/// The time the count takes here, from the milliseconds the timed run took: "under a second",
/// "about 12 s", "about 3 min" (`main`'s `time_text`).
fn time_text(s: &'static Strings, count: u32, rate_ms: u64) -> Text {
    let ms = u64::from(count) * rate_ms / crate::state::TIMED_ROUNDS;
    if ms < 1000 {
        Text::of(s.kef_under_a_second)
    } else if ms < 120_000 {
        Text::fill(s.kef_seconds, &[&Text::num(ms / 1000)])
    } else {
        Text::fill(s.kef_minutes, &[&Text::num(ms / 60_000)])
    }
}

fn lost<'s>(text: &'static str) -> Block<'s, Pressed> {
    Block::Lost(CautionModel {
        text: Shown::plain(text),
        size: CautionSize::Body,
    })
}

fn pass<'s>(flow: &'s Krux, slot: Slot, which: Which, view: &View<'_>) -> Block<'s, Pressed> {
    // Typing goes to one field: the Options' own while one of them has it.
    let typing = view.facts.may_load_keys() && flow.typing.is_none();
    let read = flow.pass(slot).read(which, typing, view);
    Block::Pass(match slot {
        Slot::Read => pass_model_keyed(
            read,
            |p| FlowPress::Own(Press::Pass(Slot::Read, p)),
            KeyFn::new(|t| FlowPress::Own(Press::Key(Slot::Read, t))),
        ),
        Slot::Text => pass_model_keyed(
            read,
            |p| FlowPress::Own(Press::Pass(Slot::Text, p)),
            KeyFn::new(|t| FlowPress::Own(Press::Key(Slot::Text, t))),
        ),
        Slot::Make => pass_model_keyed(
            read,
            |p| FlowPress::Own(Press::Pass(Slot::Make, p)),
            KeyFn::new(|t| FlowPress::Own(Press::Key(Slot::Make, t))),
        ),
        Slot::Check => pass_model_keyed(
            read,
            |p| FlowPress::Own(Press::Pass(Slot::Check, p)),
            KeyFn::new(|t| FlowPress::Own(Press::Key(Slot::Check, t))),
        ),
    })
}

/// A typed, public field of the Options: the rounds, or the label.
fn typed_field<'s>(
    flow: &'s Krux,
    which: Field,
    label: &'static str,
    view: &View<'_>,
) -> Block<'s, Pressed> {
    let field = match which {
        Field::Rounds => &flow.rounds,
        Field::Label => &flow.label,
    };
    let read = field.read(view.clock.now_ms);
    let edit = read.window_edit();
    let keys = match which {
        Field::Rounds => KeyFn::new(|t| FlowPress::Own(Press::Typed(Field::Rounds, t))),
        Field::Label => KeyFn::new(|t| FlowPress::Own(Press::Typed(Field::Label, t))),
    };
    Block::Field(FieldModel {
        keys: keys.placed(move |p| {
            FlowPress::Own(Press::Field(
                which,
                faraday_text_field::Press::placed(p.to, p.double, p.drag),
            ))
        }),
        label: Some(Shown::plain(label)),
        text: Shown::made(Text::of(read.window())),
        focused: flow.typing == Some(which),
        error: None,
        offered: Offered::Yes(FlowPress::Own(Press::Field(
            which,
            faraday_text_field::Press::Field,
        ))),
        edit: Some(FieldEdit {
            first: read.first(),
            caret: edit.caret,
            anchor: edit.anchor,
        }),
    })
}

/// A button whose press the flow's own refusals gate.
fn button<'s>(
    flow: &Krux,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: Press,
    chosen: bool,
) -> ButtonModel<'s, Pressed> {
    let own = Own::from(press.clone());
    let offered = match <Krux as StepFlow>::refuses(flow, &own, view) {
        None => Offered::Yes(FlowPress::Own(press)),
        Some(why) => Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why)),
    };
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered,
        chosen,
        icon: None,
    }
}

/// Open, or Open anyway once a count above what Krux writes has been asked about
/// (`seeds/kef.rs:867-871`).
fn open_button<'s>(
    flow: &Krux,
    view: &View<'_>,
    read: &crate::read::Read,
    s: &'static Strings,
) -> ButtonModel<'s, Pressed> {
    let label = if read.code.high() && read.sure {
        s.kef_open_anyway
    } else {
        s.kef_open
    };
    button(flow, view, label, Style::Filled, Press::Open, false)
}

impl Krux {
    /// The Read card: Files' codes, or the code held with its header and the passphrase asked.
    fn read_card<'s>(&'s self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        let Some(read) = self.read.as_ref() else {
            let load = view.facts.may_load_keys();
            let rows = view
                .session
                .inbox()
                .iter()
                .filter(|f| Krux::files(view).contains(&f.id))
                .enumerate()
                .map(|(i, f)| RowModel {
                    headline: Shown::made(Text::fill(s.kef_read_file, &[&f.name])),
                    supporting: Shown::plain(s.kef_open_as),
                    trailing: None,
                    offered: match u8::try_from(i) {
                        Ok(i) if load => Offered::Yes(FlowPress::Own(Press::File(i))),
                        Ok(_) | Err(_) => Offered::No,
                    },
                    chosen: false,
                    whole: false,
                    chevron: false,
                })
                .collect::<Vec<_>>();
            let mut blocks = vec![Block::Heading(Shown::plain(s.kef_read_files))];
            if self.not_code {
                blocks.push(lost(s.kef_read_not_code));
            }
            if self.handed {
                blocks.push(lost(s.krux_handed));
            }
            if !rows.is_empty() {
                blocks.push(Block::Rows(rows));
            }
            if load {
                blocks.push(Block::Buttons(vec![button(
                    self,
                    view,
                    s.kef_read_scan,
                    Style::Tonal,
                    Press::Scan,
                    false,
                )]));
            }
            return blocks;
        };
        let code = &read.code;
        let id = faraday_codec::kef::id_text(&code.id).map_or_else(
            || Text::fill("0x{}", &[&faraday_crypto::hex::encode_string(&code.id)]),
            Text::of,
        );
        let mut blocks = vec![
            Block::Heading(Shown::made(match self.rate {
                Some(rate) => Text::fill(
                    s.kef_count_fact,
                    &[
                        &Text::num(u64::from(code.count)),
                        &time_text(s, code.count, rate),
                    ],
                ),
                None => Text::fill(s.kef_count_only, &[&Text::num(u64::from(code.count))]),
            })),
            Block::Heading(Shown::made(Text::fill(s.kef_id_line, &[&id]))),
        ];
        match read.stage() {
            Stage::Ask => {
                blocks.push(Block::Heading(Shown::plain(if read.hex {
                    s.kef_hex
                } else {
                    s.kef_passphrase
                })));
                blocks.push(pass(self, Slot::Read, Which::First, view));
                if read.failed {
                    blocks.push(lost(s.kef_failed));
                }
                if read.held {
                    blocks.push(lost(s.krux_held));
                }
                if read.bad_hex {
                    blocks.push(lost(s.kef_hex_bad));
                }
                if read.blocked {
                    blocks.push(lost(s.read_need_no_stick));
                }
                blocks.push(Block::Buttons(vec![
                    button(
                        self,
                        view,
                        if read.hex {
                            s.kef_enter_text
                        } else {
                            s.kef_enter_hex
                        },
                        Style::Tonal,
                        Press::Hex,
                        false,
                    ),
                    button(
                        self,
                        view,
                        s.kef_cancel,
                        Style::Outlined,
                        Press::CancelRead,
                        false,
                    ),
                    open_button(self, view, read, s),
                ]));
            }
            Stage::Working => {
                blocks.push(Block::Buttons(vec![button(
                    self,
                    view,
                    s.kef_cancel,
                    Style::Outlined,
                    Press::CancelRead,
                    false,
                )]));
            }
            Stage::Offer => {
                blocks.push(Block::Buttons(vec![
                    button(
                        self,
                        view,
                        s.kef_cancel,
                        Style::Outlined,
                        Press::CancelRead,
                        false,
                    ),
                    button(
                        self,
                        view,
                        s.kef_not_encrypted,
                        Style::Tonal,
                        Press::NotEncrypted,
                        false,
                    ),
                    open_button(self, view, read, s),
                ]));
            }
            Stage::Note | Stage::Bytes => {
                let bytes = read.stage() == Stage::Bytes;
                let label = Shown::plain(if bytes {
                    s.kef_bytes_title
                } else {
                    s.kef_note_title
                });
                // The value is lent to the drawing only while the eye is open.
                let lent = read
                    .shown
                    .as_ref()
                    .filter(|_| self.reveal.is_open(()))
                    .map(|t| t.as_str());
                let eye = button(self, view, s.krux_show, Style::Tonal, Press::Eye, false);
                blocks.push(faraday_present::reveal::block(
                    &self.reveal,
                    (),
                    vec![(label, lent)],
                    bytes,
                    RevealForm::Button {
                        offered: eye.offered,
                        show: Shown::plain(s.krux_show),
                        hide: Shown::plain(s.krux_hide),
                    },
                ));
                if read.retried {
                    blocks.push(Block::Heading(Shown::plain(s.kef_retried)));
                }
                // A note may be a passphrase, and one of 16 or 32 bytes may be a seed that reads
                // as text (`docs/KEF.md` §6); bytes go no further.
                if !bytes {
                    let mut uses = vec![button(
                        self,
                        view,
                        s.kef_use_passphrase,
                        Style::Tonal,
                        Press::UsePassphrase,
                        false,
                    )];
                    if read.note_seed_sized() {
                        uses.push(button(
                            self,
                            view,
                            s.kef_read_as_seed,
                            Style::Tonal,
                            Press::ReadAsSeed,
                            false,
                        ));
                    }
                    blocks.push(Block::Buttons(uses));
                }
            }
        }
        blocks
    }

    /// The Make card: the passphrase twice, the options, and Make the code, which is not
    /// pressable until the session owner seals.
    fn make_card<'s>(&'s self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        if self.making() {
            return vec![Block::Buttons(vec![button(
                self,
                view,
                s.kef_cancel,
                Style::Outlined,
                Press::CancelMake,
                false,
            )])];
        }
        let o = &self.options;
        let mut blocks = vec![
            Block::Heading(Shown::plain(s.kef_passphrase)),
            pass(self, Slot::Make, Which::First, view),
            Block::Heading(Shown::plain(s.kef_passphrase_again)),
            pass(self, Slot::Make, Which::Again, view),
            Block::Heading(Shown::plain(s.kef_opt_version)),
        ];
        let modes = vec![
            button(
                self,
                view,
                s.kef_mode_gcm,
                Style::Tonal,
                Press::Version(20),
                o.version == 20,
            ),
            button(
                self,
                view,
                s.kef_mode_ecb,
                Style::Tonal,
                Press::Version(5),
                o.version == 5,
            ),
        ];
        blocks.push(Block::Buttons(modes));
        if o.low_offered() {
            let low = button(self, view, s.kef_opt_low, Style::Tonal, Press::Low, o.low);
            blocks.push(Block::Switch(SwitchModel {
                on: o.low,
                offered: low.offered,
                label: low.label,
            }));
        }
        blocks.push(Block::Heading(Shown::plain(s.kef_opt_rounds)));
        blocks.push(typed_field(self, Field::Rounds, s.kef_opt_rounds, view));
        blocks.push(Block::Heading(Shown::plain(s.kef_opt_id)));
        let mut ids = vec![
            button(
                self,
                view,
                s.kef_opt_id_random8,
                Style::Tonal,
                Press::Id(8),
                o.id == IdChoice::Random(8),
            ),
            button(
                self,
                view,
                s.kef_opt_id_random16,
                Style::Tonal,
                Press::Id(16),
                o.id == IdChoice::Random(16),
            ),
        ];
        match self.source {
            Source::Key(..) => ids.push(button(
                self,
                view,
                s.kef_opt_id_fingerprint,
                Style::Tonal,
                Press::IdKey,
                o.id == IdChoice::WordsFingerprint,
            )),
            Source::Wallet(_, Some(fp)) => ids.push(button(
                self,
                view,
                s.kef_opt_id_fingerprint,
                Style::Tonal,
                Press::IdWallet,
                o.id == IdChoice::Fingerprint(fp),
            )),
            Source::Wallet(_, None) | Source::Typed => {}
        }
        let labelled = matches!(o.id, IdChoice::Label(_));
        ids.push(button(
            self,
            view,
            s.kef_opt_id_label,
            Style::Tonal,
            Press::IdLabel,
            labelled,
        ));
        blocks.push(Block::Buttons(ids));
        if labelled {
            blocks.push(typed_field(self, Field::Label, s.kef_opt_label, view));
        }
        let plain = self.plain_len(view);
        let sides = sizes(o, plain);
        blocks.push(Block::Heading(Shown::plain(s.krux_sizes)));
        if sides.is_empty() {
            // No sheet takes these contents: the one line that says so.
            blocks.push(Block::Heading(Shown::made(no_sheet_line(s))));
        } else {
            let now = side(o, plain);
            blocks.push(Block::Rows(
                sides
                    .iter()
                    .filter_map(|(side, _)| {
                        let n = Text::num(*side as u64);
                        u8::try_from(*side).ok().map(|side_u8| RowModel {
                            headline: Shown::made(Text::fill(s.kef_opt_side, &[&n, &n])),
                            supporting: Shown::made(Text::fill(s.kef_by_hand_sheet, &[&n, &n])),
                            trailing: None,
                            offered: Offered::Yes(FlowPress::Own(Press::Size(side_u8))),
                            chosen: now == Some(*side),
                            whole: false,
                            chevron: false,
                        })
                    })
                    .collect(),
            ));
        }
        if let Some(said) = self.said {
            blocks.push(lost_filled(said, s));
        }
        blocks
    }
}

/// "By hand: No, Largest: 37 × 37": the line for contents no sheet takes.
fn no_sheet_line(s: &'static Strings) -> Text {
    let n = Text::num(BY_HAND_MAX_SIDE as u64);
    Text::fill(s.krux_no_sheet, &[&Text::fill(s.kef_opt_side, &[&n, &n])])
}

/// What the Make press, the draw or the seal said, in words (`worker/kef_make.rs:208-229`).
fn lost_filled<'s>(said: Said, s: &'static Strings) -> Block<'s, Pressed> {
    let text = match said {
        Said::NoRandom => Shown::plain(s.kef_form_need_random),
        Said::Empty => Shown::plain(s.kef_refuse_empty),
        Said::Passphrase => Shown::plain(s.kef_refuse_passphrase),
        Said::Count => Shown::plain(s.kef_refuse_count),
        Said::Id => Shown::plain(s.kef_refuse_id),
        Said::Version => Shown::plain(s.kef_refuse_version),
        Said::Duplicate(v) => Shown::made(Text::fill(
            s.kef_refuse_duplicate,
            &[&Text::num(u64::from(v))],
        )),
        Said::NulEnd(v) => Shown::made(Text::fill(
            s.kef_refuse_nul_end,
            &[&Text::num(u64::from(v))],
        )),
        Said::Stick => Shown::plain(s.read_need_no_stick),
        Said::NoKey => Shown::plain(s.kef_not_offered),
        Said::Held => Shown::plain(s.krux_held),
    };
    Block::Lost(CautionModel {
        text,
        size: CautionSize::Body,
    })
}

impl Krux {
    /// The Code card: the code made, as a picture with its version and rounds under it
    /// (`worker/kef_make.rs:295-330`), what a sheet can take of it, Check my code and, where the
    /// code fits a blank template, Copy by hand.
    fn code_card<'s>(&'s self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        let Some(made) = self.made.as_ref() else {
            return Vec::new();
        };
        let mut blocks = Vec::new();
        if let Source::Key(id, _) = self.source
            && crate::state::key_has_passphrase(view, id)
        {
            blocks.push(Block::Heading(Shown::plain(s.kef_tool_words_only)));
        }
        blocks.push(Block::Heading(Shown::made(Text::fill(
            s.kef_code_label_version,
            &[
                &Text::num(u64::from(made.version)),
                &Text::num(u64::from(made.count)),
            ],
        ))));
        let side = self.code_side();
        match (made.picture(), self.copying) {
            (Some(code), true) => blocks.push(self.grid(code, s)),
            (Some(code), false) => blocks.push(Block::Code(QrModel {
                code,
                caption: Shown::plain(""),
            })),
            (None, _) => blocks.push(lost(s.krux_too_big)),
        }
        if let Some(side) = side {
            let n = Text::num(side as u64);
            let size = Text::fill(s.kef_opt_side, &[&n, &n]);
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.krux_pair,
                &[&Text::of(s.kef_opt_size), &size],
            ))));
            let by_hand = if side <= BY_HAND_MAX_SIDE {
                Text::fill(s.kef_by_hand_sheet, &[&n, &n])
            } else {
                Text::of(s.kef_opt_by_hand_no)
            };
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.krux_pair,
                &[&Text::of(s.kef_opt_by_hand), &by_hand],
            ))));
            if side > BY_HAND_MAX_SIDE {
                let big = Text::num(BY_HAND_MAX_SIDE as u64);
                blocks.push(Block::Heading(Shown::made(Text::fill(
                    s.krux_pair,
                    &[
                        &Text::of(s.kef_largest),
                        &Text::fill(s.kef_opt_side, &[&big, &big]),
                    ],
                ))));
            } else {
                blocks.push(Block::Buttons(vec![button(
                    self,
                    view,
                    if self.copying {
                        s.kef_show_code
                    } else {
                        s.kef_copy_by_hand
                    },
                    Style::Outlined,
                    Press::CopyByHand,
                    self.copying,
                )]));
            }
        }
        blocks.extend(self.check_card(view, s));
        blocks
    }

    /// The code's squares to copy by hand: the marked block and the grid, blocks lettered as the
    /// Starter's Krux sheet letters them, the structure its blank prints in grey.
    fn grid<'s>(
        &self,
        code: &'s faraday_codec::qr::QrMatrix,
        s: &'static Strings,
    ) -> Block<'s, Pressed> {
        let n = code.size();
        let name = if self.by_rows {
            Text::fill(s.seed_grid_row, &[Text::num(self.pin as u64).as_str()])
        } else {
            Text::fill(
                s.copy_grid_block,
                &[copy_block_name(self.pin, n, true).as_str()],
            )
        };
        Block::Part(Organism::QrGrid(QrGridModel {
            code,
            printed: faraday_paper::pdf::structural_fixed,
            lettered: true,
            rows: self.by_rows,
            pin: self.pin,
            pick: |b| FlowPress::Own(Press::Mark(b)),
            mode: |r| FlowPress::Own(Press::ByRows(r)),
            words: GridWords {
                blocks: Shown::plain(s.copy_grid_blocks),
                rows: Shown::plain(s.copy_grid_rows),
                printed: Shown::plain(s.copy_grid_printed),
                draw: Shown::plain(s.copy_grid_draw),
                previous: Shown::plain(s.copy_grid_prev),
                next: Shown::plain(s.copy_grid_next),
            },
            name: Shown::made(name),
        }))
    }

    /// Check my code: the passphrase asked once more, and what came of opening the code with it.
    fn check_card<'s>(&'s self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        match self.check {
            Check::Idle => vec![Block::Buttons(vec![button(
                self,
                view,
                s.kef_check_my_code,
                Style::Tonal,
                Press::Check,
                false,
            )])],
            Check::Comparing => vec![
                Block::Heading(Shown::plain(s.kef_comparing)),
                Block::Buttons(vec![button(
                    self,
                    view,
                    s.kef_cancel,
                    Style::Outlined,
                    Press::CheckSkip,
                    false,
                )]),
            ],
            Check::Checked => vec![Block::Good(CautionModel {
                text: Shown::plain(s.kef_checked),
                size: CautionSize::Body,
            })],
            Check::Asking | Check::Failed | Check::Other => {
                let mut blocks = vec![
                    Block::Heading(Shown::plain(s.kef_check_pass)),
                    pass(self, Slot::Check, Which::First, view),
                ];
                match self.check {
                    Check::Failed => blocks.push(lost(s.krux_check_failed)),
                    Check::Other => blocks.push(lost(s.krux_check_other)),
                    Check::Idle | Check::Asking | Check::Comparing | Check::Checked => {}
                }
                blocks.push(Block::Buttons(vec![button(
                    self,
                    view,
                    s.krux_check_skip,
                    Style::Outlined,
                    Press::CheckSkip,
                    false,
                )]));
                blocks
            }
        }
    }
}

impl Krux {
    /// The Contents card: what the code is made of (typed text, or a loaded key's words), and the
    /// text's field when it is typed.
    fn contents_card<'s>(
        &'s self,
        view: &View<'_>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressed>> {
        let mut blocks = Vec::new();
        let keys = view.session.key_ids();
        let wallets = view.session.wallets();
        if !keys.is_empty() || !wallets.is_empty() {
            blocks.push(Block::Heading(Shown::plain(s.kef_tool_which)));
            let mut picks = vec![button(
                self,
                view,
                s.kef_tool_type,
                Style::Tonal,
                Press::Source(Source::Typed),
                self.source == Source::Typed,
            )];
            let mut offered = false;
            for &id in &keys {
                let Some(key) = view.session.key(id) else {
                    continue;
                };
                let fp = key.fingerprint.0;
                let source = Source::Key(id, fp);
                let ok = crate::state::key_offer(view, id).is_some();
                offered |= ok;
                let label = Text::fill(
                    s.kef_tool_key_pick,
                    &[&faraday_crypto::hex::encode_string(&fp), key.name],
                );
                let press = Press::Source(source);
                let own = Own::from(press.clone());
                let shown = match <Krux as StepFlow>::refuses(self, &own, view) {
                    None => Offered::Yes(FlowPress::Own(press)),
                    Some(why) => {
                        Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why))
                    }
                };
                picks.push(ButtonModel {
                    label: Shown::made(label),
                    style: Style::Tonal,
                    offered: shown,
                    chosen: self.source == source,
                    icon: None,
                });
            }
            for w in wallets {
                let Some((_, fp)) = wallet_offer(view, w.id) else {
                    continue;
                };
                let source = Source::Wallet(w.id, fp);
                let press = Press::Source(source);
                let own = Own::from(press.clone());
                let shown = match <Krux as StepFlow>::refuses(self, &own, view) {
                    None => Offered::Yes(FlowPress::Own(press)),
                    Some(why) => {
                        Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why))
                    }
                };
                picks.push(ButtonModel {
                    label: Shown::made(Text::fill(s.krux_wallet_pick, &[&w.name])),
                    style: Style::Tonal,
                    offered: shown,
                    chosen: self.source == source,
                    icon: None,
                });
            }
            blocks.push(Block::Buttons(picks));
            if !offered && !keys.is_empty() {
                blocks.push(lost(s.kef_tool_no_key));
            }
        }
        match self.source {
            Source::Typed => {
                blocks.push(Block::Heading(Shown::plain(s.kef_tool_text)));
                blocks.push(pass(self, Slot::Text, Which::First, view));
            }
            Source::Key(..) | Source::Wallet(..) => {}
        }
        blocks
    }
}

impl ShowFlow for Krux {
    type Press = Press;

    fn cancel_question(&self, show: &Show<'_>) -> &'static str {
        show.strings().flow_cancel_krux
    }

    fn onward_label(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        match at {
            Step::Read if self.showing_code() => s.kef_done,
            Step::Read | Step::Contents => s.flow_continue,
            Step::Make => s.kef_form_make,
            Step::Code if self.check.asking() => s.krux_check,
            Step::Code => s.flow_done,
        }
    }

    fn title(&self, step: Step, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match step {
            Step::Read => s.kef_tool_read,
            Step::Contents => s.kef_tool_contents,
            Step::Make => s.kef_tool_make,
            Step::Code => s.kef_tool_code,
        })
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        ChoiceLine::plain(match a {
            Answer::Typed(n) => {
                Line::Filled(Text::fill(s.kef_tool_typed_sum, &[&Text::num(*n as u64)]))
            }
            Answer::Wallet(name) => Line::Filled(Text::fill(s.kef_tool_wallet_sum, &[name])),
            Answer::Key(name, fp) => Line::Filled(Text::fill(
                s.kef_tool_key_sum,
                &[name, &Text::of(&faraday_crypto::hex::encode_string(fp))],
            )),
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, FlowPress<Step, Press>> {
        let s = show.strings();
        Content(match self.at {
            Step::Read => self.read_card(view, s),
            Step::Contents => self.contents_card(view, s),
            Step::Make => self.make_card(view, s),
            Step::Code => self.code_card(view, s),
        })
    }
}
