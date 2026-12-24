//! Back up's Seed XOR section, as the seed's copy card declares it under the words on show, and
//! the Seed XOR item's card (`docs/BACKUP-FLOW.md` §17.26): the split's buttons, **Make new
//! parts** over them where the key has a set, the parts made with **Put them away**, and a
//! **Check my copy** a part. Draws only through the content's headings, rows, buttons, caution
//! lines and the reveal part.

use faraday_bip::bip39::Language;
use faraday_kernel::View;
use faraday_organisms::content::Block;
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, Offered, RevealForm, RowModel, Shown, Style,
};
use faraday_plan::{At, What};
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_text::Text;

use crate::copy::{Of, Shows};
use crate::{BackUp, Press, Step};

type Pressed = FlowPress<Step, Press>;

fn button<'s>(label: Shown<'s>, press: Press) -> ButtonModel<'s, Pressed> {
    ButtonModel::new(label, Style::Outlined, Offered::Yes(FlowPress::Own(press)))
}

/// A plain line of the section.
fn line<'s>(text: Text) -> Block<'s, Pressed> {
    Block::Rows(vec![RowModel::info(Shown::made(text), Shown::plain(""))])
}

/// A line in the warning tone.
fn caution<'s>(text: Text) -> Block<'s, Pressed> {
    Block::Caution(CautionModel {
        text: Shown::made(text),
        size: CautionSize::Body,
    })
}

impl BackUp {
    /// The section under seed `seed`'s words: while they are on show, the split's buttons; once
    /// parts are made, the parts, until they are put away.
    pub(crate) fn split_blocks<'s>(
        &'s self,
        seed: usize,
        view: &View<'s>,
    ) -> Vec<Block<'s, Pressed>> {
        let shown = self.copy().reveal().is_open(Shows::Text(Of::Words(seed)));
        let mut out = vec![Block::Heading(Shown::plain(EN.paper_section_other))];
        if let Some(lines) = self.split().lines(seed) {
            self.made_blocks(seed, lines, shown, &mut out);
            return out;
        }
        let info = self
            .copy_place(Of::Words(seed), view)
            .and_then(|place| view.session.keys().info(place))
            .filter(|k| k.has_words());
        let Some(info) = info.filter(|_| shown) else {
            return Vec::new();
        };
        if info.language != Language::English {
            // Seed XOR's parts are restored on the English list only.
            out.push(line(Text::of(EN.convert_not_given)));
            return out;
        }
        if self.set_not_on_plan(seed, view) {
            out.push(line(Text::of(EN.paper_set_not_on_plan)));
            return out;
        }
        out.push(faraday_present::randomness_row(
            view,
            Offered::Yes(FlowPress::Own(Press::AddRandomness)),
        ));
        if info.xor.is_some() {
            // A key with a set: a second split replaces it (F285).
            out.push(Block::Heading(Shown::plain(EN.paper_make_new_parts)));
        }
        let label = |text| {
            Shown::plain(if self.split().waits() {
                EN.waiting_for_randomness
            } else {
                text
            })
        };
        out.push(Block::Buttons(vec![
            button(label(EN.paper_section_seed_xor), Press::MakeParts(seed, 2)),
            button(label(EN.paper_section_seed), Press::MakeParts(seed, 3)),
        ]));
        out
    }

    /// The parts `lines` made of seed `seed`: what they are and where the plan keeps them, their
    /// words while the seed is on `shown`, a check each and **Put them away**.
    fn made_blocks<'s>(
        &'s self,
        seed: usize,
        lines: &'s [Text],
        shown: bool,
        out: &mut Vec<Block<'s, Pressed>>,
    ) {
        let n = Text::num(lines.len() as u64);
        out.push(caution(Text::fill(EN.paper_section_parts, &[n.as_str()])));
        if let Some(key) = self.fingerprint_of(seed) {
            out.push(line(Text::fill(
                EN.paper_section_part_is,
                &[n.as_str(), Text::of(&key.to_string()).as_str()],
            )));
        }
        out.push(line(self.parts_at(seed)));
        if shown {
            let rows = lines
                .iter()
                .enumerate()
                .map(|(j, l)| {
                    (
                        Shown::made(Text::of(&Text::num(j as u64 + 1))),
                        Some(l.as_str()),
                    )
                })
                .collect();
            out.push(faraday_present::reveal::block(
                self.copy().reveal(),
                Shows::Text(Of::Words(seed)),
                rows,
                true,
                RevealForm::Button {
                    offered: Offered::Yes(FlowPress::Own(Press::PartsAway)),
                    show: Shown::plain(EN.paper_section_put_them),
                    hide: Shown::plain(EN.paper_section_put_them),
                },
            ));
        }
        self.check_rows(seed, lines.len(), out);
        if self.split().skips() {
            out.push(caution(Text::of(EN.keygen_quiz_skipped)));
        }
        if !shown {
            out.push(Block::Buttons(vec![button(
                Shown::plain(EN.paper_section_put_them),
                Press::PartsAway,
            )]));
        }
    }

    /// Where the plan keeps the parts of seed `seed`: "On the plan: Place 1, Place 2", or that it
    /// keeps none.
    fn parts_at(&self, seed: usize) -> Text {
        let mut names = Text::new();
        for spot in self.mapped().map_or(&[][..], |m| &m.places) {
            let At::Place(p) = spot.at else {
                continue;
            };
            let part = |w: &What| matches!(w, What::Written(c) if c.form == faraday_plan::KeyForm::Xor && c.seed == seed);
            if spot.holds.iter().any(|(w, _)| part(w)) {
                if !names.is_empty() {
                    names.push_str(", ");
                }
                names.push_str(self.old_place_name(p).as_str());
            }
        }
        if names.is_empty() {
            Text::of(EN.paper_section_not_on_plan)
        } else {
            Text::fill(EN.paper_section_on_plan, &[names.as_str()])
        }
    }

    /// Each of seed `seed`'s `n` parts: that its copy matched, or **Check my copy** where the plan has
    /// the part to check it against (a ready plan pressed since keeps no set).
    fn check_rows<'s>(&self, seed: usize, n: usize, out: &mut Vec<Block<'s, Pressed>>) {
        for j in 0..n {
            let number = Text::num(j as u64 + 1);
            out.push(if self.marks().parts.contains(&(seed, j)) {
                Block::Good(CautionModel {
                    text: Shown::made(Text::fill(EN.convert_copy_matches_part, &[number.as_str()])),
                    size: CautionSize::Body,
                })
            } else if self.part_wanted(seed, j).is_none() {
                continue;
            } else {
                Block::Buttons(vec![button(
                    Shown::made(Text::fill(EN.paper_section_check_part, &[number.as_str()])),
                    Press::PartCheck(j),
                )])
            });
        }
    }

    /// The Seed XOR item's card: each part's check, by the fingerprint the plan keeps of it once
    /// the parts are put away; the typed check while one is open.
    pub(crate) fn parts_blocks<'s>(
        &'s self,
        seed: usize,
        view: &View<'s>,
    ) -> Vec<Block<'s, Pressed>> {
        if self.copy().part().is_some() {
            return self.copy_blocks(view);
        }
        let mut out = Vec::new();
        self.check_rows(seed, self.parts_of(seed), &mut out);
        out.extend(self.which_blocks());
        out
    }
}
