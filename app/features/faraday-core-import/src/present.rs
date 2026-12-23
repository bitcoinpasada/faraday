use faraday_kernel::session::FileKind;
use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content, EmptyModel};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, ChoiceModel, Offered, OptionRow, Paint, Role, RowModel,
    Shown as Said, Style,
};
use faraday_pass_field::Which;
use faraday_port::Text;
use faraday_present::{ChoiceLine, FlowPress, ShowFlow, pass_model_keyed};
use faraday_strings::Strings;

use crate::pairs::{Kind, active_pairs};
use crate::result::{descriptors, facts, failed_line, failed_lines, kept_lines, verdict_line};
use crate::{Answer, CoreImport, Press, Refusal, Step, Toast, Verdict, WhyNotWhole};

type Pressing = FlowPress<Step, Press>;

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::Stick(medium) => Line::Filled(Text::fill(
                s.stick_keys_keys_load,
                &[show.medium(*medium).noun()],
            )),
            Refusal::NoFile => Line::Fixed(s.core_wallet_choose_file),
            Refusal::NoneInFiles => Line::Fixed(s.core_wallet_none_in_files),
            Refusal::Busy => Line::Fixed(s.flow_refused_running),
            Refusal::NotWhole(WhyNotWhole::Record(record, fault)) => {
                Line::Filled(failed_line(s, record, *fault))
            }
            Refusal::NotWhole(WhyNotWhole::WrongPassphrase) => {
                Line::Fixed(s.core_wallet_wrong_passphrase)
            }
            Refusal::NotWhole(WhyNotWhole::Other) => Line::Fixed(s.core_wallet_not_whole),
        }
    }
}

impl Refused for Refusal {}

impl Worded for Toast {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Toast::Pass(why) => match why {
                faraday_pass_field::Refused::Ascii => Line::Fixed(s.passphrase_ascii_only),
                faraday_pass_field::Refused::TooLong => Line::Fixed(s.passphrase_too_long),
                faraday_pass_field::Refused::Stick => {
                    Line::Filled(Text::fill(s.stick_keys_keys_load, &[s.medium_stick_inline]))
                }
            },
            Toast::Refused(why) => why.words(show),
            Toast::NotAdded(why) => Line::Filled(faraday_present::refused::refusal_words(s, why)),
            Toast::Added(name, unchecked) => Line::Filled(faraday_present::confirm::added_words(
                s,
                name.as_str(),
                *unchecked,
            )),
        }
    }
}

fn kind_label(s: &'static Strings, k: Kind) -> &'static str {
    match k {
        Kind::Legacy => s.core_wallet_type_legacy,
        Kind::P2shSegwit => s.core_wallet_type_p2sh_segwit,
        Kind::Segwit => s.core_wallet_type_segwit,
        Kind::Taproot => s.core_wallet_type_taproot,
        Kind::Script => s.core_wallet_type_script,
    }
}

impl CoreImport {
    fn offered(&self, view: &View<'_>, press: Press) -> Offered<Pressing> {
        let own = crate::Own::from(press.clone());
        faraday_present::own_offer(self, &own, FlowPress::Own(press), view)
    }

    fn file_card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Vec<Block<'s, Pressing>> {
        let s = show.strings();
        let mut blocks = Vec::new();
        let rows: Vec<_> = view
            .session
            .inbox()
            .iter()
            .filter(|f| f.kind == FileKind::CoreWallet)
            .map(|f| OptionRow {
                name: Said::made(f.name.clone()),
                line: Said::plain(""),
                on: *self.chosen == Some(f.id),
                press: FlowPress::Own(Press::File(f.id)),
                tip: None,
            })
            .collect();
        if rows.is_empty() {
            blocks.push(Block::Fact {
                label: Said::plain(s.core_wallet_none_in_files),
                value: Said::plain(""),
                mono: false,
            });
            blocks.push(Block::Buttons(faraday_present::stick_way::files(
                view,
                show,
                FlowPress::Own(Press::Files),
                FlowPress::Own(Press::Stick),
            )));
        } else {
            blocks.push(Block::Choose(ChoiceModel {
                rows,
                more: None,
                enabled: !self.running(),
            }));
        }
        blocks.push(Block::Heading(Said::plain(s.core_wallet_passphrase)));
        blocks.push(Block::Pass(pass_model_keyed(
            self.pass.read(Which::First, true, view),
            |p| FlowPress::Own(Press::Pass(p)),
            faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, |t| {
                FlowPress::Own(Press::PassKey(t))
            })
            .of(faraday_organisms::KeyKind::TextOnPress),
        )));
        if self.gone {
            blocks.push(Block::Lost(CautionModel {
                text: Said::plain(s.core_wallet_none_in_files),
                size: CautionSize::Body,
            }));
        }
        if let Some(why) = self.refusal() {
            blocks.push(Block::Lost(CautionModel {
                text: Said::made(why.message()),
                size: CautionSize::Body,
            }));
        }
        blocks
    }

    fn result_card<'s>(&'s self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let mut blocks = Vec::new();
        let (Some(w), Some(verdict)) = (self.wallet(), self.verdict()) else {
            blocks.push(Block::Fact {
                label: Said::plain(s.core_wallet_result_waits),
                value: Said::plain(""),
                mono: false,
            });
            return blocks;
        };
        let line = CautionModel {
            text: Said::plain(verdict_line(s, verdict)),
            size: CautionSize::Body,
        };
        blocks.push(if verdict == Verdict::Whole {
            Block::Good(line)
        } else {
            Block::Lost(line)
        });
        for (label, value) in facts(s, w) {
            blocks.push(Block::Fact {
                label: Said::made(label),
                value: Said::made(value),
                mono: false,
            });
        }
        // Only a whole file offers Take (`main` drew no row for any other).
        let pairs = if verdict == Verdict::Whole {
            active_pairs(w)
        } else {
            Vec::new()
        };
        if verdict == Verdict::Whole && pairs.is_empty() {
            blocks.push(Block::Empty(EmptyModel {
                line: Said::plain(s.core_wallet_no_active),
                ways: Vec::new(),
            }));
        }
        if !pairs.is_empty() {
            blocks.push(Block::Rows(
                pairs
                    .iter()
                    .enumerate()
                    .map(|(i, pair)| RowModel {
                        headline: Said::plain(kind_label(s, pair.kind)),
                        supporting: Said::plain(""),
                        trailing: Some((
                            Said::plain(s.core_wallet_take),
                            Paint::role(Role::Primary),
                        )),
                        offered: self.offered(view, Press::Take(i)),
                        chosen: false,
                        whole: false,
                        chevron: false,
                    })
                    .collect(),
            ));
        }
        for (text, notes) in descriptors(s, w) {
            blocks.push(Block::Fact {
                label: Said::plain(s.core_wallet_descriptor),
                value: Said::made(text),
                mono: true,
            });
            for note in notes {
                blocks.push(Block::Heading(Said::made(note)));
            }
        }
        let kept = kept_lines(s, w);
        if let Some((label, rest)) = kept.split_first() {
            blocks.push(Block::Heading(Said::made(label.clone())));
            for t in rest {
                blocks.push(Block::Fact {
                    label: Said::plain(""),
                    value: Said::made(t.clone()),
                    mono: true,
                });
            }
        }
        for l in failed_lines(s, w) {
            blocks.push(Block::Lost(CautionModel {
                text: Said::made(l),
                size: CautionSize::Body,
            }));
        }
        blocks
    }
}

impl ShowFlow for CoreImport {
    type Press = Press;

    fn onward_label(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        match at {
            Step::File => show.strings().core_wallet_read,
            Step::Result => show.strings().app_done,
        }
    }

    fn title(&self, s: Step, show: &Show<'_>) -> Line {
        let w = show.strings();
        Line::Fixed(match s {
            Step::File => w.core_wallet_card_file,
            Step::Result => w.core_wallet_card_result,
        })
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        ChoiceLine::plain(match a {
            Answer::File(name) => Line::Filled(name.clone()),
            Answer::Verdict(v) => Line::Fixed(verdict_line(s, *v)),
        })
    }

    /// The wallet confirmation sheet over the Result while the session holds the wallet for it
    /// (F254, `docs/WALLETS.md` §3.5): the template places it; its hold adds the wallet and Cancel
    /// leaves it unadded.
    fn confirm_line(
        &self,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<faraday_present::ConfirmLine<'_, Press>> {
        let sheet = self.confirm.as_ref()?;
        Some(faraday_present::ConfirmLine {
            sheet: &sheet.0,
            hold: Press::Confirm,
            cancel: Press::Decline,
            ticks: Some(faraday_present::ConfirmTicks {
                ticked: &sheet.1,
                press: |i| Press::Tick(u8::try_from(i).unwrap_or(u8::MAX)),
            }),
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, FlowPress<Step, Press>> {
        let s = show.strings();
        Content(match self.at {
            Step::File => self.file_card(view, show),
            Step::Result => {
                let mut blocks = self.result_card(view, s);
                if self.wallet().is_some() {
                    blocks.push(Block::Buttons(vec![ButtonModel {
                        label: Said::plain(s.core_import_another),
                        style: Style::Tonal,
                        offered: self.offered(view, Press::Another),
                        chosen: false,
                        icon: None,
                    }]));
                }
                blocks
            }
        })
    }
}
