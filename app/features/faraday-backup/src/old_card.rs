//! Back up's paper sections' old parts and shares, as the checklist's card declares them
//! (`docs/BACKUP-FLOW.md` §17.26): under **Other paper forms**, for each seed, its kept old Seed
//! XOR parts ("Old part 2 · Place 2") and kept old SLIP-39 shares ("Old share: group 1 share 2 ·
//! Place 2"), each with **I destroyed it** and **Still kept**, then where they are kept, whether
//! they still rebuild the key, and the line for a plan that keeps another set than the key's.
//! Draws only through the content's headings, rows, buttons and caution line.

use faraday_kernel::View;
use faraday_organisms::content::Block;
use faraday_organisms::{ButtonModel, CautionModel, CautionSize, Offered, RowModel, Shown, Style};
use faraday_plan::sets::{keeps_own_slip39, keeps_own_xor};
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_text::Text;

use crate::board::parts::old_part_number;
use crate::board::view::place_name;
use crate::old::{Old, kept};
use crate::{BackUp, Press, Step};

type Pressed = FlowPress<Step, Press>;

fn button<'s>(label: &'static str, press: Press) -> ButtonModel<'s, Pressed> {
    ButtonModel::new(
        Shown::plain(label),
        Style::Outlined,
        Offered::Yes(FlowPress::Own(press)),
    )
}

/// The places `at`, by name, joined: "Place 1, Place 3".
fn joined(at: &[Text]) -> Text {
    let mut out = Text::new();
    for (k, name) in at.iter().enumerate() {
        if k > 0 {
            out.push_str(", ");
        }
        out.push_str(name.as_str());
    }
    out
}

/// A plain line of the section.
fn line<'s>(text: Text) -> Block<'s, Pressed> {
    Block::Rows(vec![RowModel::info(Shown::made(text), Shown::plain(""))])
}

impl BackUp {
    /// Place `p`'s name: as the saved plan names it, else "Place 1".
    fn old_place_name(&self, p: usize) -> Text {
        match self.names().get(p).filter(|n| !n.is_empty()) {
            Some(name) => Text::of(name),
            None => place_name(p),
        }
    }

    /// One kept old part's or share's row, with I destroyed it, and Still kept until it is
    /// answered so; once it is, the row says it.
    fn old_row<'s>(&self, old: Old, headline: Text, out: &mut Vec<Block<'s, Pressed>>) {
        let answered = self.old_answered().contains(&old);
        out.push(Block::Rows(vec![RowModel::info(
            Shown::made(headline),
            Shown::plain(if answered { EN.paper_old_kept } else { "" }),
        )]));
        let mut buttons = vec![button(EN.paper_old_destroyed, Press::OldDestroyed(old))];
        if !answered {
            buttons.push(button(EN.paper_old_kept, Press::OldKept(old)));
        }
        out.push(Block::Buttons(buttons));
    }

    /// The paper sections' old parts and shares, for every seed of the wallet: nothing where the
    /// plan keeps none and takes every key's set.
    pub(crate) fn old_blocks<'s>(&self, view: &View<'_>) -> Vec<Block<'s, Pressed>> {
        let a = self.answers();
        let all = kept(a);
        let (xor, slip39) = self.set_facts(view);
        let mut out: Vec<Block<'s, Pressed>> = Vec::new();
        for (i, seed) in self.shape().seeds.iter().enumerate() {
            let of_seed: Vec<(Old, usize)> =
                all.iter().copied().filter(|(o, _)| o.seed() == i).collect();
            let parts: Vec<([u8; 4], usize)> = of_seed
                .iter()
                .filter_map(|&(o, p)| match o {
                    Old::Part(_, fp) => Some((fp, p)),
                    Old::Share(..) => None,
                })
                .collect();
            let shares: Vec<((u16, usize, usize), usize)> = of_seed
                .iter()
                .filter_map(|&(o, p)| match o {
                    Old::Share(_, id, g, m) => Some(((id, g, m), p)),
                    Old::Part(..) => None,
                })
                .collect();
            let xor_not_taken = xor
                .get(i)
                .and_then(Option::as_ref)
                .is_some_and(|f| keeps_own_xor(a, i, f));
            let slip_not_taken = slip39
                .get(i)
                .and_then(Option::as_ref)
                .is_some_and(|f| keeps_own_slip39(a, i, f));
            let name = seed.name.as_str();
            if !parts.is_empty() || xor_not_taken {
                out.push(Block::Heading(Shown::made(Text::fill(
                    EN.board_xor_old_head,
                    &[name],
                ))));
            }
            if !parts.is_empty() {
                let mut at: Vec<usize> = Vec::new();
                for &(fp, p) in &parts {
                    let n = Text::num(old_part_number(a, i, fp) as u64);
                    let row = Text::fill(
                        EN.paper_old_part_row,
                        &[n.as_str(), self.old_place_name(p).as_str()],
                    );
                    self.old_row(Old::Part(i, fp), row, &mut out);
                    if !at.contains(&p) {
                        at.push(p);
                    }
                }
                let names: Vec<Text> = at.iter().map(|&p| self.old_place_name(p)).collect();
                out.push(line(Text::fill(
                    EN.paper_old_kept_at,
                    &[joined(&names).as_str()],
                )));
                // A kept part counts for its own old set only: the line stands while every part
                // of one old set is kept.
                let whole = a
                    .old_sets(i)
                    .any(|s| s.parts.iter().all(|fp| parts.iter().any(|(f, _)| f == fp)));
                if whole
                    || crate::brk("the_old_parts_rebuild_the_key_only_while_one_old_set_is_whole")
                {
                    out.push(line(Text::of(EN.paper_old_whole)));
                }
            }
            if xor_not_taken {
                out.push(Block::Caution(CautionModel {
                    text: Shown::plain(EN.paper_xor_not_taken),
                    size: CautionSize::Body,
                }));
            }
            if !shares.is_empty() || slip_not_taken {
                out.push(Block::Heading(Shown::made(Text::fill(
                    EN.board_slip39_old_head,
                    &[name],
                ))));
            }
            if !shares.is_empty() {
                let mut at: Vec<usize> = Vec::new();
                for &((id, g, m), p) in &shares {
                    let row = Text::fill(
                        EN.paper_old_share_row,
                        &[
                            Text::num((g + 1) as u64).as_str(),
                            Text::num((m + 1) as u64).as_str(),
                            self.old_place_name(p).as_str(),
                        ],
                    );
                    self.old_row(Old::Share(i, id, g, m), row, &mut out);
                    if !at.contains(&p) {
                        at.push(p);
                    }
                }
                let names: Vec<Text> = at.iter().map(|&p| self.old_place_name(p)).collect();
                out.push(line(Text::fill(
                    EN.paper_old_shares_kept_at,
                    &[joined(&names).as_str()],
                )));
                // An old set rebuilds the key while its group threshold of groups each keep their
                // member threshold of its own kept shares; old and new shares never combine.
                let rebuilds = a.old_slip39_sets(i).any(|z| {
                    let got: Vec<(usize, usize)> = shares
                        .iter()
                        .filter(|((id, ..), _)| *id == z.identifier)
                        .map(|&((_, g, m), _)| (g, m))
                        .collect();
                    z.rebuilt_by(&got)
                });
                if rebuilds
                    || crate::brk(
                        "a_destroyed_old_share_leaves_the_plan_and_the_rest_rebuild_while_enough_are_kept",
                    )
                {
                    out.push(line(Text::of(EN.paper_old_shares_rebuild)));
                }
            }
            if slip_not_taken {
                out.push(Block::Caution(CautionModel {
                    text: Shown::plain(EN.paper_slip39_not_taken),
                    size: CautionSize::Body,
                }));
            }
        }
        if !out.is_empty() {
            out.insert(0, Block::Heading(Shown::plain(EN.paper_section_other)));
        }
        out
    }
}
