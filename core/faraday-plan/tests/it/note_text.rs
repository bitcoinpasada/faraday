//! A note saved in a backup plan reads back as written: text a note cannot
//! keep as it is, is refused, never kept as other text.

use faraday_plan::Note;

const VAULTNAME: &[u8] =
    include_bytes!("../../../../fuzz/faraday/corpus/plan_text/vaultname-unclean.txt");

/// Invariant: A note whose free text the plan's writer would change (a line break in a vault's name) is refused, so a note read is written back as it was read.
/// Regression: The note is read without the writer's cleaning compared, so a vault's name read from a damaged record changes the next time the plan is saved.
/// Owner: domain
#[test]
fn a_vault_name_with_a_line_break_is_refused() {
    let text = String::from_utf8_lossy(VAULTNAME);
    assert!(text.starts_with("vaultname ") && text.contains('\n'));
    assert_eq!(Note::from_text(&text, 4), None);
}

/// Invariant: A coins-moved date, a holder and a vault's name read from the plan's record are written back as the same line.
/// Regression: The reader and the writer of a note disagree on where its free text starts, so a holder's name loses or gains a word at each save.
/// Owner: domain
#[test]
fn a_note_as_the_plan_writes_it_reads_back() {
    for text in [
        "moved 2026-10-10",
        "vaultname 1 Home safe",
        "holder 9a6a2580 Alice's Coldcard",
    ] {
        let note = Note::from_text(text, 4).expect("reads");
        assert_eq!(&*note.to_text(), text);
    }
}
