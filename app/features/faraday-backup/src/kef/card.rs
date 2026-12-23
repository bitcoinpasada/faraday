//! The Krux code item's card: the passphrase typed twice before the code is made; then the Code
//! card's lines (the presentation kernel's, as the Krux tool's), on Paper **Scan my copy** and
//! **Not on Paper**, Check my code and **Make another**. Drawn only through the kit's blocks.

use faraday_kernel::View;
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, KeyFn, Offered, RowModel, Shown, Style,
};
use faraday_pass_field::Which;
use faraday_present::kef_code::{Check, CodeCard, Copying, code_blocks};
use faraday_present::kef_options::OptionWires;
use faraday_present::{FlowPress, pass_model_keyed};
use faraday_strings::Strings;

use super::Said;
use crate::{BackUp, Press, Step};

type Pressed = FlowPress<Step, Press>;

fn button<'s>(label: &'static str, style: Style, press: Press) -> ButtonModel<'s, Pressed> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: Offered::Yes(FlowPress::Own(press)),
        chosen: false,
        icon: None,
    }
}

/// An answer of the code's jobs (the draw, the seal, the scan): a caution line, not a refusal of
/// a press (the container draws that at its foot) and not what is lost.
fn caution<'s>(text: &'static str) -> Block<'s, Pressed> {
    Block::Caution(CautionModel {
        text: Shown::plain(text),
        size: CautionSize::Body,
    })
}

fn said_words(said: Said, s: &'static Strings) -> &'static str {
    match said {
        Said::NoRandom => s.kef_form_need_random,
        Said::Stick => s.read_need_no_stick,
        Said::NoKey => s.kef_not_offered,
        Said::Held => s.krux_held,
        Said::Refused => s.kef_refuse_version,
        Said::NotThisCode => s.kef_not_this_code,
    }
}

impl BackUp {
    /// The Krux code's options in their sheet, while it is open over the item.
    pub(crate) fn kef_sheet<'s>(
        &'s self,
        view: &View<'_>,
        s: &'static Strings,
    ) -> Option<faraday_present::FlowSheet<'s, crate::Step, Press>> {
        let i = self.open_kef().filter(|&i| self.kef_options_offered(i))?;
        let kef = self.kef();
        if !kef.options_open {
            return None;
        }
        let wires = OptionWires {
            press: |p| FlowPress::Own(Press::KefOption(p)),
            rounds: |t| FlowPress::Own(Press::KefRoundsKey(t)),
            label: |t| FlowPress::Own(Press::KefLabelKey(t)),
        };
        Some(faraday_present::FlowSheet {
            head: s.kef_form_options,
            body: Content(kef.options.blocks(self.kef_plain(i, view), &wires, view, s)),
            close: Press::KefOptions(false),
            opening: 0,
        })
    }

    /// The card of seed `i`'s Krux code item.
    pub(crate) fn kef_blocks<'s>(
        &'s self,
        i: usize,
        view: &View<'_>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressed>> {
        let kef = self.kef();
        let mut blocks = Vec::new();
        let Some(made) = kef.code(i) else {
            // The first step: the passphrase typed twice; the container's Continue makes the
            // code, and its busy line says so while the key store seals it.
            if !kef.sealing() {
                for (heading, which) in [
                    (s.kef_passphrase, Which::First),
                    (s.kef_passphrase_again, Which::Again),
                ] {
                    blocks.push(Block::Heading(Shown::plain(heading)));
                    blocks.push(Block::Pass(pass_model_keyed(
                        kef.pass.read(which, true, view),
                        |p| FlowPress::Own(Press::KefPass(p)),
                        KeyFn::new(faraday_organisms::Typing::Private, |t| {
                            FlowPress::Own(Press::KefKey(t))
                        }),
                    )));
                }
                blocks.push(Block::Rows(vec![RowModel::opens(
                    Shown::plain(s.kef_form_options),
                    Shown::made(kef.options.summary(self.kef_plain(i, view), s)),
                    Offered::Yes(FlowPress::Own(Press::KefOptions(true))),
                )]));
            }
            if let Some(said) = kef.said {
                blocks.push(caution(said_words(said, s)));
            }
            return blocks;
        };
        blocks.extend(code_blocks(
            CodeCard {
                made,
                copying: kef.copying.then_some(Copying {
                    pin: kef.pin,
                    rows: kef.by_rows,
                    pick: |b| FlowPress::Own(Press::KefMark(b)),
                    mode: |r| FlowPress::Own(Press::KefRows(r)),
                }),
                copy: Offered::Yes(FlowPress::Own(Press::KefCopy)),
            },
            s,
        ));
        // On Paper: the drawn copy is scanned once, or the code comes off Paper.
        if self.kef_on_paper(i) {
            blocks.push(Block::Heading(Shown::made(faraday_text::Text::fill(
                s.krux_pair,
                &[
                    &faraday_text::Text::of(s.kef_drawn_copy),
                    &faraday_text::Text::of(if kef.scanned(i) {
                        s.kef_checked
                    } else {
                        s.kef_not_scanned
                    }),
                ],
            ))));
            let mut row = Vec::new();
            // With no camera listed the copy is not waited for, and no scan is offered.
            if self.kef_scans_first(i, view) {
                row.push(button(s.kef_scan_my_copy, Style::Tonal, Press::KefScan));
            }
            // The quick paper backup keeps the code on Paper: Make a backup plan changes it.
            if !self.past_lock() && self.quick().is_none() {
                row.push(button(
                    s.kef_not_on_paper,
                    Style::Text,
                    Press::KefNotOnPaper,
                ));
            }
            if !row.is_empty() {
                blocks.push(Block::Buttons(row));
            }
        }
        blocks.extend(self.kef_check_blocks(i, view, s));
        if let Some(said) = kef.said {
            blocks.push(caution(said_words(said, s)));
        }
        if !kef.working() {
            blocks.push(Block::Buttons(vec![button(
                s.kef_make_another,
                Style::Outlined,
                Press::KefAnother,
            )]));
        }
        blocks
    }

    /// Check my code: the passphrase asked once more, and what came of opening the code with it.
    fn kef_check_blocks<'s>(
        &'s self,
        i: usize,
        view: &View<'_>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressed>> {
        let kef = self.kef();
        match kef.check() {
            // On Paper with a camera, Scan my copy stands in its place.
            Check::Idle if self.kef_scans_first(i, view) => Vec::new(),
            Check::Idle => vec![Block::Buttons(vec![button(
                s.kef_check_my_code,
                Style::Tonal,
                Press::KefCheck,
            )])],
            // The container's busy line says the code is opening; the card holds only Cancel.
            Check::Comparing => vec![Block::Buttons(vec![button(
                s.kef_cancel,
                Style::Outlined,
                Press::KefSkip,
            )])],
            Check::Checked => vec![Block::Good(CautionModel {
                text: Shown::plain(s.kef_checked),
                size: CautionSize::Body,
            })],
            Check::Asking | Check::Failed | Check::Other => {
                let mut blocks = vec![
                    Block::Heading(Shown::plain(s.kef_check_pass)),
                    Block::Pass(pass_model_keyed(
                        kef.check_pass.read(Which::First, true, view),
                        |p| FlowPress::Own(Press::KefCheckPass(p)),
                        KeyFn::new(faraday_organisms::Typing::Private, |t| {
                            FlowPress::Own(Press::KefCheckKey(t))
                        }),
                    )),
                ];
                match kef.check() {
                    Check::Failed => blocks.push(Block::Refused(Shown::plain(s.krux_check_failed))),
                    Check::Other => {
                        blocks.push(Block::Refused(Shown::plain(s.check_made_other_seed)))
                    }
                    Check::Idle | Check::Asking | Check::Comparing | Check::Checked => {}
                }
                blocks.push(Block::Buttons(vec![button(
                    s.krux_check_skip,
                    Style::Outlined,
                    Press::KefSkip,
                )]));
                blocks
            }
        }
    }
}
