use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{ButtonModel, ChoiceModel, Offered, OptionRow, Shown as Said, Style};
use faraday_port::Text;
use faraday_present::{ChoiceLine, FlowPress, ShowFlow};
use faraday_strings::Strings;

use crate::check::RecordCheck;
use crate::state::fp_text;
use crate::{Answer, Own, Press, Refusal, Silent, Step, Toast};

type Pressing = FlowPress<Step, Press>;

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match self {
            Refusal::NoKey => s.silent_choose_a_key,
            Refusal::NoAddress => s.silent_no_address,
            Refusal::Practice => s.practice_refused,
            Refusal::IsWallet | Refusal::Adding => s.silent_added_to_your,
            Refusal::LoadTheKey => s.silent_load_the_key,
        })
    }
}

impl Refused for Refusal {}

impl Worded for Toast {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Toast::NoVault => Line::Fixed(s.silent_no_vault_open),
            Toast::InVault(fp) => {
                let title = Text::fill(s.silent_silent_payments_scan, &[fp]);
                Line::Filled(Text::fill(s.silent_is_in_the_vault, &[&title]))
            }
            Toast::Added => Line::Fixed(s.silent_added_to_your),
            Toast::NotAdded => Line::Fixed(s.silent_not_added),
            Toast::Waits(name, card) => {
                let on = if *card {
                    s.medium_for_the_card_or_stick_inline
                } else {
                    s.medium_for_the_stick_inline
                };
                Line::Filled(Text::fill(s.toast_out_waits, &[name, on]))
            }
        }
    }
}

impl Silent {
    fn offered(&self, view: &View<'_>, press: Press) -> Offered<Pressing> {
        match StepFlow::refuses(self, &Own::from(press.clone()), view) {
            None => Offered::Yes(FlowPress::Own(press)),
            Some(why) => Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why)),
        }
    }

    fn button<'s>(
        &self,
        view: &View<'_>,
        label: Said<'s>,
        press: Press,
    ) -> ButtonModel<'s, Pressing> {
        ButtonModel {
            label,
            style: Style::Text,
            offered: self.offered(view, press),
            chosen: false,
            icon: None,
        }
    }

    fn key_card<'s>(&self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let rows = view
            .session
            .keys()
            .all()
            .map(|k| OptionRow {
                name: Said::made(Text::fill(
                    s.silent_silent_payment,
                    &[&fp_text(k.fingerprint)],
                )),
                line: Said::made(k.label.clone()),
                on: self.key == Some(k.fingerprint),
                press: FlowPress::Own(Press::Key(k.fingerprint)),
                tip: None,
            })
            .collect();
        vec![Block::Choose(ChoiceModel {
            rows,
            more: None,
            enabled: true,
        })]
    }

    fn address_card<'s>(
        &'s self,
        view: &View<'s>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressing>> {
        let mut blocks = Vec::new();
        let Some(shown) = self.shown() else {
            return blocks;
        };
        match (&shown.address, shown.held, shown.check) {
            (Some(address), _, _) => blocks.push(Block::Fact {
                label: Said::plain(s.silent_address),
                value: Said::made(address.clone()),
                mono: true,
            }),
            (None, true, _) => blocks.push(Block::Fact {
                label: Said::plain(s.silent_address),
                value: Said::plain(s.glance_back_up_before),
                mono: false,
            }),
            (None, false, Some(RecordCheck::Differs)) => {
                let named = self.key.map(fp_text).unwrap_or_default();
                let line = if view
                    .session
                    .keys()
                    .all()
                    .any(|k| Some(k.fingerprint) == self.key)
                {
                    Text::fill(s.silent_record_differs, &[&named])
                } else {
                    Text::fill(s.silent_record_differs_unloaded, &[&named])
                };
                blocks.push(Block::Fact {
                    label: Said::plain(s.silent_address),
                    value: Said::made(line),
                    mono: false,
                });
            }
            (None, false, _) => blocks.push(Block::Fact {
                label: Said::plain(s.silent_address),
                value: Said::plain(s.silent_no_address),
                mono: false,
            }),
        }
        if shown.check == Some(RecordCheck::Unchecked) {
            let named = self.key.map(fp_text).unwrap_or_default();
            blocks.push(Block::Fact {
                label: Said::plain(s.silent_key),
                value: Said::made(Text::fill(s.silent_not_checked, &[&named])),
                mono: false,
            });
        }
        let label = if self.label == 0 {
            Said::plain(s.silent_no_label)
        } else {
            Said::made(Text::fill(
                s.silent_label,
                &[&Text::num(u64::from(self.label))],
            ))
        };
        blocks.push(Block::Fact {
            label,
            value: Said::plain(""),
            mono: false,
        });
        let named = self.key.map(fp_text).unwrap_or_default();
        blocks.push(Block::Buttons(vec![
            self.button(view, Said::plain("-"), Press::LabelDown),
            self.button(view, Said::plain("+"), Press::LabelUp),
            self.button(
                view,
                Said::made(Text::fill(s.silent_record, &[&named])),
                Press::Record,
            ),
            self.button(
                view,
                Said::plain(s.silent_add_as_a_wallet),
                Press::AddWallet,
            ),
        ]));
        blocks
    }

    fn scan_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        vec![
            Block::Fact {
                label: Said::plain(s.silent_scan_key),
                value: Said::plain(s.silent_a_secret_shows),
                mono: false,
            },
            Block::Buttons(vec![self.button(
                view,
                Said::plain(s.silent_scan_key),
                Press::ScanVault,
            )]),
        ]
    }
}

impl ShowFlow for Silent {
    type Press = Press;

    fn title(&self, s: Step, show: &Show<'_>) -> Line {
        let w = show.strings();
        Line::Fixed(match s {
            Step::Key => w.silent_key,
            Step::Address => w.silent_address,
            Step::ScanKey => w.silent_scan_key,
        })
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        ChoiceLine(match a {
            Answer::Key(fp) => Line::Filled(Text::fill(s.silent_silent_payment, &[&fp_text(*fp)])),
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, FlowPress<Step, Press>> {
        let s = show.strings();
        Content(match self.at {
            Step::Key => self.key_card(view, s),
            Step::Address => self.address_card(view, s),
            Step::ScanKey => self.scan_card(view, s),
        })
    }
}
