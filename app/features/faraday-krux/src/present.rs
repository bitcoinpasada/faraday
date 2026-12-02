use faraday_kernel::{JobKind, Line, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, Offered, QrModel, RowModel, Shown, Style,
};
use faraday_pass_field::Which;
use faraday_present::{ChoiceLine, FlowPress, ShowFlow, pass_model_keyed};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::read::Stage;
use crate::rules::{IdChoice, Problem, sizes};
use crate::state::{Said, Source};
use crate::{Answer, Krux, Own, Press, Refusal, Slot, Step};

/// The session's jobs the cards show the bar of (`faraday-session`'s `KEF_OPEN`, `KEF_SEAL`).
const OPEN_JOB: JobKind = JobKind("session.kef_open");
const SEAL_JOB: JobKind = JobKind("session.kef_seal");

type Pressed = FlowPress<Step, Press>;

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match self {
            Refusal::Stick => s.read_need_no_stick,
            Refusal::NoKey => s.kef_tool_not_this_key,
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
    let typing = view.facts.may_load_keys();
    let read = flow.pass(slot).read(which, typing, view.mode.practice);
    use faraday_organisms::KeyFn;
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
    fn read_card<'s>(
        &'s self,
        view: &View<'_>,
        show: &Show<'s>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressed>> {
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
                        Style::Text,
                        Press::CancelRead,
                        false,
                    ),
                    open_button(self, view, read, s),
                ]));
            }
            Stage::Working => {
                match faraday_present::busy(view.running, OPEN_JOB, show) {
                    Some(bar) => blocks.push(Block::Busy(bar)),
                    None => blocks.push(Block::Heading(Shown::plain(s.kef_working))),
                }
                blocks.push(Block::Buttons(vec![button(
                    self,
                    view,
                    s.kef_cancel,
                    Style::Text,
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
                        Style::Text,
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
                if let Some(text) = read.shown.as_ref() {
                    let value = if read.eye.is_open() {
                        Shown::secret(text.as_str())
                    } else {
                        Shown::made(Text::of(&"\u{2022}".repeat(text.as_str().chars().count())))
                    };
                    blocks.push(Block::Fact {
                        label: Shown::plain(if read.stage() == Stage::Bytes {
                            s.kef_bytes_title
                        } else {
                            s.kef_note_title
                        }),
                        value,
                        mono: read.stage() == Stage::Bytes,
                    });
                }
                if read.retried {
                    blocks.push(Block::Heading(Shown::plain(s.kef_retried)));
                }
                blocks.push(Block::Buttons(vec![
                    button(
                        self,
                        view,
                        if read.eye.is_open() {
                            s.krux_hide
                        } else {
                            s.krux_show
                        },
                        Style::Tonal,
                        Press::Eye,
                        read.eye.is_open(),
                    ),
                    button(
                        self,
                        view,
                        s.kef_done,
                        Style::Filled,
                        Press::CancelRead,
                        false,
                    ),
                ]));
            }
        }
        blocks
    }

    /// The Make card: the passphrase twice, the options, and Make the code, which is not
    /// pressable until the session owner seals.
    fn make_card<'s>(
        &'s self,
        view: &View<'_>,
        show: &Show<'s>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressed>> {
        if self.making() {
            return vec![
                match faraday_present::busy(view.running, SEAL_JOB, show) {
                    Some(bar) => Block::Busy(bar),
                    None => Block::Heading(Shown::plain(s.kef_making)),
                },
                Block::Buttons(vec![button(
                    self,
                    view,
                    s.kef_cancel,
                    Style::Text,
                    Press::CancelMake,
                    false,
                )]),
            ];
        }
        let o = &self.options;
        let mut blocks = vec![
            Block::Heading(Shown::plain(s.kef_passphrase)),
            pass(self, Slot::Make, Which::First, view),
            Block::Heading(Shown::plain(s.kef_passphrase_again)),
            pass(self, Slot::Make, Which::Again, view),
            Block::Heading(Shown::plain(s.kef_opt_version)),
        ];
        let mut modes = vec![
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
        if o.low_offered() {
            modes.push(button(
                self,
                view,
                s.kef_opt_low,
                Style::Tonal,
                Press::Low,
                o.low,
            ));
        }
        blocks.push(Block::Buttons(modes));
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
        if matches!(self.source, Source::Key(..)) {
            ids.push(button(
                self,
                view,
                s.kef_opt_id_fingerprint,
                Style::Tonal,
                Press::IdKey,
                o.id == IdChoice::WordsFingerprint,
            ));
        }
        blocks.push(Block::Buttons(ids));
        let plain = self.plain_len(view);
        let sides = sizes(o, plain);
        if !sides.is_empty() {
            blocks.push(Block::Heading(Shown::plain(s.krux_sizes)));
            blocks.push(Block::Buttons(
                sides
                    .iter()
                    .filter_map(|(side, _)| {
                        let label = Text::fill(
                            s.kef_opt_side,
                            &[&Text::num(*side as u64), &Text::num(*side as u64)],
                        );
                        u8::try_from(*side).ok().map(|side_u8| ButtonModel {
                            label: Shown::made(label),
                            style: Style::Tonal,
                            offered: Offered::Yes(FlowPress::Own(Press::Size(side_u8))),
                            chosen: crate::rules::side(o, plain) == Some(*side),
                            icon: None,
                        })
                    })
                    .collect(),
            ));
        }
        if let Some(said) = self.said {
            blocks.push(lost_filled(said, s));
        }
        blocks.push(Block::Buttons(vec![button(
            self,
            view,
            s.kef_form_make,
            Style::Filled,
            Press::Make,
            false,
        )]));
        blocks
    }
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
    /// (`worker/kef_make.rs:295-330`).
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
        match made.picture() {
            Some(code) => blocks.push(Block::Code(QrModel {
                code,
                caption: Shown::plain(""),
            })),
            None => blocks.push(lost(s.krux_too_big)),
        }
        blocks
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
        if !keys.is_empty() {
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
            for id in keys {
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
            blocks.push(Block::Buttons(picks));
            if !offered {
                blocks.push(lost(s.kef_tool_no_key));
            }
        }
        match self.source {
            Source::Typed => {
                blocks.push(Block::Heading(Shown::plain(s.kef_tool_text)));
                blocks.push(pass(self, Slot::Text, Which::First, view));
            }
            Source::Key(..) => {}
        }
        blocks
    }
}

impl ShowFlow for Krux {
    type Press = Press;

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
        ChoiceLine(match a {
            Answer::Typed(n) => {
                Line::Filled(Text::fill(s.kef_tool_typed_sum, &[&Text::num(*n as u64)]))
            }
            Answer::Key(name, fp) => Line::Filled(Text::fill(
                s.kef_tool_key_sum,
                &[name, &Text::of(&faraday_crypto::hex::encode_string(fp))],
            )),
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, FlowPress<Step, Press>> {
        let s = show.strings();
        Content(match self.at {
            Step::Read => self.read_card(view, show, s),
            Step::Contents => self.contents_card(view, s),
            Step::Make => self.make_card(view, show, s),
            Step::Code => self.code_card(view, s),
        })
    }
}
