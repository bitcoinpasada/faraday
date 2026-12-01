use faraday_bip::keys::Fingerprint;
use faraday_forms::Form;
use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{ButtonModel, Offered, RowModel, Shown, Style};
use faraday_present::{ChoiceLine, FlowPress, ShowFlow};
use faraday_strings::Strings;
use faraday_text::Text;
use faraday_ways_in::{Opening, SlotRefusal};

use crate::msg::Count;
use crate::{Answer, Own, Press, Refusal, Restore, Step};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match *self {}
    }
}

impl Refused for Refusal {}

/// What the slots said of the last key.
fn slot_text(why: SlotRefusal, s: &Strings) -> &'static str {
    match why {
        SlotRefusal::NotAKey => s.app_not_wallet_key,
        SlotRefusal::EverySlot => s.restore_refusal_every,
    }
}

type Pressed = FlowPress<Step, Press>;

/// A button whose press the flow's own refusals gate.
fn button<'s>(
    flow: &Restore,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: Press,
    chosen: bool,
) -> ButtonModel<'s, Pressed> {
    let own = Own::from(press.clone());
    let offered = match <Restore as StepFlow>::refuses(flow, &own, view) {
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

/// A way in drawn and not pressable: its route to Add a key is not built.
fn unbuilt<'s>(label: &'static str, style: Style, chosen: bool) -> ButtonModel<'s, Pressed> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: Offered::No,
        chosen,
        icon: None,
    }
}

/// A button of the count whose press goes nowhere at its limit.
fn count<'s>(label: &'static str, press: Press, on: bool) -> ButtonModel<'s, Pressed> {
    ButtonModel {
        label: Shown::plain(label),
        style: Style::Tonal,
        offered: if on {
            Offered::Yes(FlowPress::Own(press))
        } else {
            Offered::No
        },
        chosen: false,
        icon: None,
    }
}

impl Restore {
    /// The Kind card: the rows, then More kinds.
    fn kind_card<'s>(&self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        let rows = Kind::rows(self.more_kinds)
            .into_iter()
            .map(|(i, kind)| {
                let own = Own::Kind(i);
                let press = FlowPress::Own(Press::Kind(i));
                let offered = match <Restore as StepFlow>::refuses(self, &own, view) {
                    // A single key is not offered over more seeds than one.
                    None if self.holds_more_than(kind) => Offered::No,
                    None => Offered::Yes(press),
                    Some(why) => Offered::Refused(press, faraday_present::refused(&why)),
                };
                RowModel {
                    headline: Shown::plain(kind.row_name(s)),
                    supporting: Shown::made(kind.row_line(s, (self.m, self.n))),
                    trailing: None,
                    offered,
                    chosen: self.done[Step::Kind.index()] && kind == self.kind,
                    whole: false,
                    chevron: false,
                }
            })
            .collect();
        let mut blocks = vec![Block::Rows(rows)];
        if !self.more_kinds {
            blocks.push(Block::Buttons(vec![button(
                self,
                view,
                s.kind_rows_more_kinds,
                Style::Text,
                Press::MoreKinds,
                false,
            )]));
        }
        blocks
    }

    /// The Quorum card: "m of n", what it says, and the two counts with their buttons.
    fn quorum_card<'s>(&self, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        let (m, n) = (self.m, self.n);
        let said = if n <= 1 {
            Text::of(s.seeds_one_key_signs)
        } else {
            Text::fill(
                s.seeds_of_keys,
                &[
                    &Text::num(u64::from(m)),
                    if m == 1 {
                        s.seeds_signature
                    } else {
                        s.seeds_signatures_inline
                    },
                    &Text::num(u64::from(n)),
                ],
            )
        };
        let signs = !self.kind.all_sign();
        vec![
            Block::Heading(Shown::made(Text::fill(
                s.seeds_quorum,
                &[
                    &Text::num(u64::from(m.max(1))),
                    &Text::num(u64::from(n.max(1))),
                ],
            ))),
            Block::Heading(Shown::made(said)),
            Block::Heading(Shown::plain(s.seeds_signatures)),
            Block::Buttons(vec![
                count(
                    s.restore_fewer,
                    Press::Signatures(Count::Fewer),
                    signs && m > 1,
                ),
                count(
                    s.restore_more,
                    Press::Signatures(Count::More),
                    signs && m < n,
                ),
            ]),
            Block::Heading(Shown::plain(s.seeds_keys)),
            Block::Buttons(vec![
                count(
                    s.restore_fewer,
                    Press::Keys(Count::Fewer),
                    n > self.least().max(2),
                ),
                count(
                    s.restore_more,
                    Press::Keys(Count::More),
                    n < crate::kind::MAX_KEYS,
                ),
            ]),
            Block::Buttons(vec![ButtonModel {
                label: Shown::plain(s.restore_continue),
                style: Style::Filled,
                offered: Offered::Yes(FlowPress::Forward),
                chosen: false,
                icon: None,
            }]),
        ]
    }

    /// The Description card: the wallet from the seeds alone.
    fn description_card<'s>(
        &self,
        view: &View<'_>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressed>> {
        let (label, style) = if self.kind.multi() {
            (s.restore_description_i, Style::Tonal)
        } else {
            (s.restore_description_i_have, Style::Filled)
        };
        vec![Block::Buttons(vec![button(
            self,
            view,
            label,
            style,
            Press::Seeds,
            false,
        )])]
    }

    /// The open slot's ways in: Type the words, codex32, and Other forms with its rows. They are
    /// drawn and not pressable: the route from a slot to Add a key is not built, so a press
    /// would reach nothing.
    fn ways<'s>(&self, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        let opener = Opening::RestoreSlot.opener();
        let mut first: Vec<ButtonModel<'s, Pressed>> = Vec::new();
        for form in opener.up_front_forms() {
            let (label, style) = if form == Form::Words {
                (s.entry_type_the_words, Style::Filled)
            } else {
                (form.name(), Style::Tonal)
            };
            first.push(unbuilt(label, style, false));
        }
        first.push(unbuilt(s.entry_other_forms, Style::Text, self.slot_forms));
        let mut blocks = vec![Block::Buttons(first)];
        if self.slot_forms {
            // The Krux code form is not built: no way is drawn that cannot be finished.
            let rows = opener
                .other_forms()
                .into_iter()
                .filter(|f| *f != Form::Krux)
                .map(|f| unbuilt(f.name(), Style::Tonal, false))
                .collect();
            blocks.push(Block::Buttons(rows));
        }
        blocks
    }

    /// The Seeds card: a row for each slot, the open one under the ways that fill it.
    fn seeds_card<'s>(&self, _view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        let mut blocks = Vec::new();
        if let Some(why) = self.problem {
            blocks.push(Block::Heading(Shown::plain(slot_text(why, s))));
        }
        let (here, all) = self.filled();
        let row = |k: usize, fp: Option<Fingerprint>| RowModel {
            headline: Shown::made(match fp {
                Some(fp) => Text::formatted(format_args!("{}  {fp}", k + 1)),
                None => Text::formatted(format_args!("{}", k + 1)),
            }),
            supporting: Shown::plain(if fp.is_some() {
                s.restore_seeds_here
            } else {
                s.restore_seeds_empty
            }),
            trailing: None,
            offered: Offered::No,
            chosen: false,
            whole: false,
            chevron: false,
        };
        let filled: Vec<RowModel<'s, Pressed>> = self
            .taken
            .iter()
            .enumerate()
            .map(|(k, fp)| row(k, Some(*fp)))
            .collect();
        if !filled.is_empty() {
            blocks.push(Block::Rows(filled));
        }
        if here < all {
            blocks.extend(self.ways(s));
            blocks.push(Block::Rows((here..all).map(|k| row(k, None)).collect()));
        }
        blocks
    }
}

use crate::Kind;

impl ShowFlow for Restore {
    type Press = Press;

    fn title(&self, step: Step, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match step {
            Step::Kind => s.app_kind,
            Step::Quorum => s.app_quorum,
            Step::Description => s.app_description,
            Step::Seeds => s.app_keys,
            Step::Check => s.app_check,
            Step::Done => s.app_done,
        })
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        ChoiceLine(match a {
            Answer::Kind(kind) => Line::Fixed(kind.name(s)),
            Answer::Quorum { m, n } => Line::Filled(Text::fill(
                s.restore_threshold,
                &[&Text::num(u64::from(*m)), &Text::num(u64::from(*n))],
            )),
            Answer::NoDescription => Line::Fixed(s.restore_none),
            Answer::Filled { here, all } => Line::Filled(Text::fill(
                s.restore_of_filled,
                &[&Text::num(u64::from(*here)), &Text::num(u64::from(*all))],
            )),
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, FlowPress<Step, Press>> {
        let s = show.strings();
        Content(match self.at {
            Step::Kind => self.kind_card(view, s),
            Step::Quorum => self.quorum_card(s),
            Step::Description => self.description_card(view, s),
            Step::Seeds => self.seeds_card(view, s),
            // The wallet is not made yet: neither step is reached.
            Step::Check | Step::Done => {
                vec![Block::Heading(Shown::plain(s.restore_make_the_wallet))]
            }
        })
    }
}
