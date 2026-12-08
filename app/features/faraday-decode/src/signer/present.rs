//! Check a signer's cards on the step-flow template (`docs/SIGNER-CHECK.md` §4, §11.5): the
//! lists of Sent and Returned, and the Result. Drawing reads what the flow kept and works
//! nothing out; every block is the kit's.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::{Line, Show, View};
use faraday_organisms::content::{Block, Content, EmptyModel};
use faraday_organisms::{
    BODY_M, ButtonModel, CautionModel, CautionSize, FlowText, Offered, Role, RowModel, Shown, Style,
};
use faraday_present::{ChoiceLine, FlowPress, ShowFlow};
use faraday_psbt::Level;
use faraday_strings::Strings;
use faraday_text::{Text, text};

use super::run::{Made, Tone};
use super::side::Seen;
use super::words::Fact;
use super::{Chosen, SignerFlow, SignerPress, SignerStep, Slot};

/// A press on the flow's card.
type Of = FlowPress<SignerStep, SignerPress>;

fn button<'s>(label: Shown<'s>, style: Style, press: SignerPress) -> ButtonModel<'s, Of> {
    ButtonModel {
        label,
        style,
        offered: Offered::Yes(FlowPress::Own(press)),
        chosen: false,
        icon: None,
    }
}

fn para<'s>(text: Shown<'s>) -> Block<'s, Of> {
    Block::Para(FlowText {
        runs: vec![(text, false)],
        role: BODY_M,
    })
}

/// A line in its tone: good, a warning, or an error.
fn toned<'s>(text: Shown<'s>, tone: Tone) -> Block<'s, Of> {
    let line = CautionModel {
        text,
        size: CautionSize::Label,
    };
    match tone {
        Tone::Ok => Block::Good(line),
        Tone::Warn => Block::Caution(line),
        Tone::Err => Block::Lost(line),
    }
}

/// A file's line in the lists: "{n} signatures · {id}" for a PSBT, "Finished · {id}" for a
/// finished transaction.
fn file_line(s: &Strings, f: &Seen) -> Text {
    let id = faraday_organisms::short(text!("{}", f.txid).as_str());
    match f.sigs {
        Some(1) => Text::fill(s.signer_row_one, &[id.as_str()]),
        Some(n) => Text::fill(s.signer_row, &[Text::num(n as u64).as_str(), id.as_str()]),
        None => Text::fill(s.compare_row_finished, &[id.as_str()]),
    }
}

fn file_row<'s>(s: &Strings, slot: Slot, f: &'s Seen) -> RowModel<'s, Of> {
    RowModel {
        headline: Shown::plain(&f.name),
        supporting: Shown::made(file_line(s, f)),
        trailing: None,
        offered: Offered::Yes(FlowPress::Own(SignerPress::Pick(slot, f.id))),
        chosen: false,
        whole: false,
        chevron: true,
    }
}

/// A key that signed whose seed is not loaded: its fingerprint, "Seed not loaded", and
/// **Load the seed** at its end; the whole row takes the press (`docs/SIGNER-CHECK.md` §12). The
/// kit has no list row with a trailing text button, so the row is the control.
fn seed_row<'s>(s: &Strings, fp: &Fingerprint) -> RowModel<'s, Of> {
    RowModel {
        headline: Shown::made(text!("{fp}")),
        supporting: Shown::plain(s.signer_seed_not_loaded),
        trailing: Some((
            Shown::plain(s.signer_load_the_seed),
            Role::OnSurfaceVariant.paint(),
        )),
        offered: Offered::Yes(FlowPress::Own(SignerPress::LoadSeed(fp.0))),
        chosen: false,
        whole: false,
        chevron: false,
    }
}

/// A fact's blocks: its label over each value, a value of several led by its own label.
fn fact_blocks<'s>(s: &Strings, f: &'s Fact, blocks: &mut Vec<Block<'s, Of>>) {
    for (i, (sub, value)) in f.values.iter().enumerate() {
        let value = match sub {
            Some(sub) => Shown::made(Text::fill(s.signer_finding_line, &[sub, value.as_str()])),
            None => Shown::plain(value),
        };
        blocks.push(Block::Fact {
            label: Shown::plain(if i == 0 { f.label } else { "" }),
            value,
            mono: false,
        });
    }
}

impl SignerFlow {
    /// The card that chooses a side: the files spending an input of the other card's first, then
    /// "Other transactions" and the rest; **Scan** and **Open Files**. With no file, the empty
    /// line over the same ways in.
    fn choose_card<'s>(&'s self, slot: Slot, show: &Show<'s>) -> Vec<Block<'s, Of>> {
        let s = show.strings();
        let other = self.side(match slot {
            Slot::Sent => Slot::Returned,
            Slot::Returned => Slot::Sent,
        });
        let files = self.files();
        let ways = vec![
            button(
                Shown::plain(s.signer_scan),
                Style::Outlined,
                SignerPress::Scan(slot),
            ),
            button(
                Shown::plain(s.parts_open_files),
                Style::Outlined,
                SignerPress::Files,
            ),
        ];
        if files.is_empty() && !self.reading() {
            return vec![Block::Empty(EmptyModel {
                line: Shown::plain(s.compare_no_files),
                ways,
            })];
        }
        let (first, rest) = super::side::rows(files, other);
        let mut blocks = Vec::new();
        if !first.is_empty() {
            blocks.push(Block::Rows(
                first
                    .iter()
                    .map(|n| file_row(s, slot, &files[*n]))
                    .collect(),
            ));
        }
        if !rest.is_empty() {
            blocks.push(Block::Heading(Shown::plain(s.signer_other_transactions)));
            blocks.push(Block::Rows(
                rest.iter().map(|n| file_row(s, slot, &files[*n])).collect(),
            ));
        }
        blocks.push(Block::Buttons(ways));
        blocks
    }

    /// The Result, top down (`docs/SIGNER-CHECK.md` §11.5): the fee bump where it applies, the
    /// verdict, the facts, the findings and what is stated, the differences, and the actions.
    fn result_card<'s>(&'s self, made: &'s Made, show: &Show<'s>) -> Vec<Block<'s, Of>> {
        let s = show.strings();
        let mut blocks = Vec::new();
        if let Some(b) = &made.bump {
            blocks.push(Block::Heading(Shown::plain(s.compare_fee_bump_label)));
            blocks.push(toned(Shown::plain(b.result), b.tone));
            for l in &b.lines {
                blocks.push(para(Shown::plain(l)));
            }
            for f in &b.facts {
                fact_blocks(s, f, &mut blocks);
            }
        }
        blocks.push(match &made.verdict {
            Some((line, tone)) => toned(Shown::plain(line), *tone),
            None => para(Shown::plain(s.signer_needs_two_psbts)),
        });
        for (i, f) in made.facts.iter().enumerate() {
            fact_blocks(s, f, &mut blocks);
            if made.nonces_at == Some(i) && !made.seeds.is_empty() {
                blocks.push(Block::Rows(
                    made.seeds.iter().map(|fp| seed_row(s, fp)).collect(),
                ));
            }
        }
        if made.has_findings {
            blocks.push(Block::Heading(Shown::plain(s.signer_findings_label)));
            if made.findings.is_empty() {
                blocks.push(para(Shown::plain(s.signer_no_findings)));
            }
            for (level, line) in &made.findings {
                let tone = if *level >= Level::Danger {
                    Tone::Err
                } else {
                    Tone::Warn
                };
                blocks.push(toned(Shown::plain(line), tone));
            }
        }
        if !made.stated.is_empty() {
            blocks.push(Block::Heading(Shown::plain(s.signer_stated_label)));
            for line in &made.stated {
                blocks.push(para(Shown::plain(line)));
            }
        }
        blocks.push(Block::Heading(Shown::plain(s.compare_differences_label)));
        for line in &made.differences {
            blocks.push(para(Shown::plain(line)));
        }
        let mut actions = vec![button(
            Shown::plain(s.signer_swap),
            Style::Outlined,
            SignerPress::Swap,
        )];
        // A key only the fee bump names: any form of it answers (`docs/SIGNER-CHECK.md` §11.5).
        for fp in &made.keys {
            actions.push(button(
                Shown::made(Text::fill(s.signer_load, &[text!("{fp}").as_str()])),
                Style::Outlined,
                SignerPress::LoadKey(fp.0),
            ));
        }
        actions.push(button(
            Shown::plain(s.signer_choose_again),
            Style::Text,
            SignerPress::Again,
        ));
        blocks.push(Block::Buttons(actions));
        blocks
    }
}

impl ShowFlow for SignerFlow {
    type Press = SignerPress;

    fn title(&self, step: SignerStep, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match step {
            SignerStep::Sent => s.signer_sent,
            SignerStep::Returned => s.signer_returned,
            SignerStep::Result => s.signer_result,
        })
    }

    fn onward_label(&self, _at: SignerStep, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        show.strings().flow_done
    }

    fn choice(&self, a: &Chosen, show: &Show<'_>) -> ChoiceLine {
        ChoiceLine::plain(if a.differs {
            Line::Filled(Text::fill(
                show.strings().signer_file_differs,
                &[a.name.as_str()],
            ))
        } else {
            Line::Filled(a.name.duplicate())
        })
    }

    fn card<'s>(&'s self, _view: &View<'s>, show: &Show<'s>) -> Content<'s, Of> {
        use faraday_kernel::StepFlow;
        Content(match (self.at(), self.made()) {
            (SignerStep::Sent, _) => self.choose_card(Slot::Sent, show),
            (SignerStep::Returned, _) => self.choose_card(Slot::Returned, show),
            (SignerStep::Result, Some(made)) => self.result_card(made, show),
            (SignerStep::Result, None) => Vec::new(),
        })
    }
}
