use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{ButtonModel, CautionModel, CautionSize, Offered, RowModel, Shown, Style};
use faraday_pass_field::Which;
use faraday_present::{ChoiceLine, FlowPress, ShowFlow, pass_model};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::read::Stage;
use crate::rules::{IdChoice, Problem, sizes};
use crate::{Answer, Krux, Own, Press, Refusal, Slot, Step};

type Pressed = FlowPress<Step, Press>;

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match self {
            Refusal::Stick => s.read_need_no_stick,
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

fn lost<'s>(text: &'static str) -> Block<'s, Pressed> {
    Block::Lost(CautionModel {
        text: Shown::plain(text),
        size: CautionSize::Body,
    })
}

fn pass<'s>(flow: &'s Krux, slot: Slot, which: Which, view: &View<'_>) -> Block<'s, Pressed> {
    let typing = view.facts.may_load_keys();
    let read = flow.pass(slot).read(which, typing, view.mode.practice);
    Block::Pass(match slot {
        Slot::Read => pass_model(read, |p| FlowPress::Own(Press::Pass(Slot::Read, p))),
        Slot::Text => pass_model(read, |p| FlowPress::Own(Press::Pass(Slot::Text, p))),
        Slot::Make => pass_model(read, |p| FlowPress::Own(Press::Pass(Slot::Make, p))),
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

/// A button drawn and not pressable: what it does is the session owner's, not built.
fn unbuilt<'s>(label: &'static str, style: Style) -> ButtonModel<'s, Pressed> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: Offered::No,
        chosen: false,
        icon: None,
    }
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
            if !rows.is_empty() {
                blocks.push(Block::Rows(rows));
            }
            return blocks;
        };
        let code = &read.code;
        let id = faraday_codec::kef::id_text(&code.id).map_or_else(
            || Text::fill("0x{}", &[&faraday_crypto::hex::encode_string(&code.id)]),
            Text::of,
        );
        let mut blocks = vec![
            Block::Heading(Shown::made(Text::fill(
                s.kef_count_only,
                &[&Text::num(u64::from(code.count))],
            ))),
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
                if read.bad_hex {
                    blocks.push(lost(s.kef_hex_bad));
                }
                let high = code.high() && !read.sure;
                if high {
                    blocks.push(lost(s.kef_count_high));
                }
                blocks.push(Block::Buttons(vec![
                    button(
                        self,
                        view,
                        if code.high() {
                            s.kef_open_anyway
                        } else {
                            s.kef_open
                        },
                        Style::Filled,
                        Press::Open,
                        false,
                    ),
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
                ]));
            }
            Stage::Working => {
                blocks.push(Block::Heading(Shown::plain(s.kef_working)));
                blocks.push(Block::Buttons(vec![button(
                    self,
                    view,
                    s.kef_cancel,
                    Style::Text,
                    Press::CancelRead,
                    false,
                )]));
            }
            // What an open gave is drawn once the session owner answers it.
            Stage::Offer | Stage::Note | Stage::Bytes => {}
        }
        blocks
    }

    /// The Make card: the passphrase twice, the options, and Make the code, which is not
    /// pressable until the session owner seals.
    fn make_card<'s>(&'s self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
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
        blocks.push(Block::Buttons(vec![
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
        ]));
        let sides = sizes(o, self.text.bytes());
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
                            chosen: crate::rules::side(o, self.text.bytes()) == Some(*side),
                            icon: None,
                        })
                    })
                    .collect(),
            ));
        }
        blocks.push(Block::Buttons(vec![unbuilt(
            s.kef_form_make,
            Style::Filled,
        )]));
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
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, FlowPress<Step, Press>> {
        let s = show.strings();
        Content(match self.at {
            Step::Read => self.read_card(view, s),
            Step::Contents => vec![
                Block::Heading(Shown::plain(s.kef_tool_text)),
                pass(self, Slot::Text, Which::First, view),
            ],
            Step::Make => self.make_card(view, s),
            // No code is made until the session owner seals one: the step is not reached.
            Step::Code => Vec::new(),
        })
    }
}
