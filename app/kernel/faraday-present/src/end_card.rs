//! The end of a signing (`main`'s `end_card`): Finish draws it, and Files after the write a
//! spend's Lock and write made.

use faraday_organisms::content::Block;
use faraday_organisms::{ButtonModel, CautionModel, CautionSize, Offered, Pressed, Shown, Style};
use faraday_port::values::Medium;
use faraday_strings::Strings;
use faraday_text::Text;

/// What still waits for the stick (none for `waits` 0), and what to do next: another transaction,
/// Lock and Power off, whose presses are `next`, in that order.
#[must_use]
pub fn end_card<'s, P: Pressed>(
    s: &'static Strings,
    medium: Medium,
    waits: usize,
    next: [Offered<P>; 3],
) -> Vec<Block<'s, P>> {
    let mut blocks = Vec::new();
    if waits > 0 {
        let noun = faraday_kernel::medium::Words::of(s, medium).noun();
        let line = if waits == 1 {
            Text::fill(s.end_one_waits, &[noun])
        } else {
            Text::fill(s.end_files_wait, &[Text::num(waits as u64).as_str(), noun])
        };
        blocks.push(Block::Caution(CautionModel {
            text: Shown::made(line),
            size: CautionSize::Body,
        }));
    }
    let labels = [
        s.spend_status_sign_another,
        s.spend_backup_lock,
        s.spend_backup_power_off,
    ];
    blocks.push(Block::Wrapped(
        labels
            .into_iter()
            .zip(next)
            .map(|(label, offered)| ButtonModel::new(Shown::plain(label), Style::Tonal, offered))
            .collect(),
    ));
    blocks
}
