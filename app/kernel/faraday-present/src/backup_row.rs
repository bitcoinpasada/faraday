//! The Backup row of a key made in the backup flow (`docs/BACKUP-FLOW.md` §8, `main`'s
//! `backup_row`): how many of its places are written, and **Continue the backup** until every one
//! is. A key's page declares the press; this words and places the row. A key unlocked from a
//! stick has none.

use faraday_organisms::content::Block;
use faraday_organisms::{ButtonModel, Offered, Shown, Style};
use faraday_strings::EN;
use faraday_text::Text;

/// How far the backup of a key made in a backup flow is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Written {
    /// The sticks written.
    pub written: usize,
    /// The sticks the plan gives it.
    pub places: usize,
    /// Every place is written: the key no longer waits.
    pub all: bool,
}

/// The row of a key written as far as `is`, its press `offered`: what opens the key's backup.
pub fn backup_row<'s, A>(is: Written, offered: Offered<A>) -> Vec<Block<'s, A>> {
    let label = Shown::plain(EN.backup_flow_row);
    if is.all {
        return vec![Block::Fact {
            label,
            value: Shown::plain(EN.backup_flow_row_all),
            mono: false,
        }];
    }
    let value = if is.written == 0 {
        Shown::plain(EN.backup_flow_row_none)
    } else {
        Shown::made(Text::fill(
            EN.backup_flow_row_some,
            &[&Text::num(is.written as u64), &Text::num(is.places as u64)],
        ))
    };
    vec![
        Block::Warned { label, value },
        Block::Buttons(vec![ButtonModel::new(
            Shown::plain(EN.backup_flow_continue),
            Style::Tonal,
            offered,
        )]),
    ]
}
