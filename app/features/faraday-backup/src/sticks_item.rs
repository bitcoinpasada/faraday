//! Write to sticks' body (`docs/BACKUP-FLOW.md` §10.2): a row for each stick the plan's map
//! names, "Vault 1 (Place 1)" for a stick of vaults and "Stick 4 · 2 files" for a stick of files
//! only, each with what was written to it. Before the lock nothing is; the writes are the wallet's
//! backup flow's, on its Write card. Draws only through the content's rows.

use faraday_kernel::View;
use faraday_kernel::medium::Words;
use faraday_organisms::content::Block;
use faraday_organisms::{RowModel, Shown};
use faraday_plan::{At, What};
use faraday_strings::EN;
use faraday_text::Text;

use crate::BackUp;
use crate::board::lines::stick_numbers;
use crate::board::view::{place_name, vault_title};

impl BackUp {
    /// The rows of Write to sticks: one per stick of the plan's map, in the map's order.
    pub(crate) fn sticks_blocks<'s>(
        &'s self,
        view: &View<'s>,
    ) -> Vec<Block<'s, crate::present::Press2>> {
        let Some(mapped) = self.mapped() else {
            return Vec::new();
        };
        let m = &mapped.map;
        let nums = stick_numbers(m);
        let numbered = Words::of(&EN, view.facts.medium).numbered();
        let files_on = |at: At| {
            faraday_plan::holds_at(m, at)
                .into_iter()
                .filter(|w| !matches!(w, What::VaultStick(_)))
                .count()
        };
        let files_row = |n: usize, count: usize| {
            let stick = Text::fill(numbered, &[&Text::num(n as u64)]);
            if count == 1 {
                Text::fill(EN.backup_sticks_row_file, &[stick.as_str()])
            } else {
                Text::fill(
                    EN.backup_sticks_row_files,
                    &[stick.as_str(), &Text::num(count as u64)],
                )
            }
        };
        let mut rows: Vec<Text> = Vec::new();
        for p in 0..faraday_plan::places_of(m) {
            for s in 0..faraday_plan::sticks_at(m, p) {
                let vaults = faraday_plan::stick_vaults(m, p, s);
                rows.push(if vaults.is_empty() {
                    files_row(nums.of(p, s), files_on(At::Stick(p, s)))
                } else {
                    let names: Vec<Text> = vaults.iter().map(|&v| vault_title(v)).collect();
                    Text::fill(
                        EN.backup_sticks_row_vaults,
                        &[Text::joined(&names, ", ").as_str(), place_name(p).as_str()],
                    )
                });
            }
        }
        if m.iter().any(|s| s.at == At::Files) {
            rows.push(files_row(nums.files, files_on(At::Files)));
        }
        if rows.is_empty() {
            return Vec::new();
        }
        vec![Block::Rows(
            rows.into_iter()
                .map(|headline| {
                    RowModel::info(Shown::made(headline), Shown::plain(EN.backup_flow_row_none))
                })
                .collect(),
        )]
    }
}
