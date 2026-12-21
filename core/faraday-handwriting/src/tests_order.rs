//! Tests of the reading order and of the form chosen, on synthetic boxes: no
//! network and no image.

use crate::find::Rect;
use crate::order::{Group, Item, arrange, pair_numbers};
use crate::page::{FIT_FLOOR, Form, Question, Row, bip39_counts, choose_form, slip39_counts};

const H: f32 = 20.0;
const PITCH: f32 = 40.0;
const WIDTH: f32 = 100.0;

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
    Rect { x0, y0, x1, y1 }
}

/// A word box starting at `x`, line `row` (pitch 40, height 20), at a
/// vertical offset.
fn at(x: f32, row: f32, y_off: f32) -> Rect {
    let y0 = y_off + row * PITCH;
    rect(x, y0, x + WIDTH, y0 + H)
}

fn item(rect: Rect, value: Option<u8>) -> Item {
    Item { rect, value }
}

/// `n` words down one column at `x`, numbered from `first` when given.
fn column(x: f32, n: usize, y_off: f32, first: Option<u8>) -> Vec<Item> {
    (0..n)
        .map(|i| item(at(x, i as f32, y_off), first.map(|f| f + i as u8)))
        .collect()
}

fn ids(g: &Group) -> Vec<usize> {
    g.order.clone()
}

/// Invariant: One column of boxes is one list read top to bottom, whatever order the boxes are given in.
/// Regression: The boxes are read in the order given, so a reversed page reads its list backwards.
/// Owner: domain
#[test]
fn one_column_is_one_list_top_to_bottom_whatever_the_input_order() {
    let mut items = column(10.0, 12, 0.0, None);
    items.reverse();
    let g = arrange(&items);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].across, None);
    assert!(!g[0].numbers_disagree);
    let want: Vec<usize> = (0..12).rev().collect();
    assert_eq!(ids(&g[0]), want);
}

/// Invariant: Two columns whose numbers run down them or across the rows are one list read in the order of the numbers.
/// Regression: The numbers are ignored for the order, so a list numbered across is read down the columns.
/// Owner: domain
#[test]
fn two_columns_with_numbers_down_or_across_follow_the_numbers() {
    let mut down = column(10.0, 6, 0.0, Some(1));
    down.extend(column(300.0, 6, 0.0, Some(7)));
    let g = arrange(&down);
    assert_eq!(g.len(), 1);
    assert_eq!(ids(&g[0]), (0..12).collect::<Vec<_>>());
    assert_eq!(g[0].across, None);
    // Across the rows: the left column holds 1, 3, 5, ...
    let mut rows = Vec::new();
    for i in 0..6u8 {
        rows.push(item(at(10.0, f32::from(i), 0.0), Some(2 * i + 1)));
    }
    for i in 0..6u8 {
        rows.push(item(at(300.0, f32::from(i), 0.0), Some(2 * i + 2)));
    }
    let g = arrange(&rows);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].across, None);
    let want: Vec<usize> = vec![0, 6, 1, 7, 2, 8, 3, 9, 4, 10, 5, 11];
    assert_eq!(ids(&g[0]), want);
}

/// Invariant: Two columns with a small gap between them are two columns, not one with two words on every line.
/// Regression: The column gap is measured too wide, so close columns read as a single column of long lines.
/// Owner: domain
#[test]
fn tight_columns_with_a_small_gap_are_two_columns() {
    let mut items = column(10.0, 6, 0.0, None);
    items.extend(column(10.0 + WIDTH + 2.0, 6, 0.0, None));
    let g = arrange(&items);
    assert_eq!(g.len(), 1);
    assert!(g[0].across.is_some());
}

/// Invariant: Two words on every line are never read as one column, even when one word runs a little into the next column.
/// Regression: A chain of overlapping boxes is taken as a column without checking one word on a line, so two lists are read as one.
/// Owner: domain
#[test]
fn columns_whose_words_overlap_a_little_are_not_read_as_one_column() {
    // Words of different widths: the left column's longest word runs 10
    // pixels into the right column. Two words stand on every line, so this is
    // not one column read top to bottom without a question.
    let mut items = Vec::new();
    for i in 0..6 {
        let y = i as f32 * PITCH;
        let wide = if i == 3 { 130.0 } else { 90.0 };
        items.push(item(rect(10.0, y, 10.0 + wide, y + H), None));
    }
    for i in 0..6 {
        let y = i as f32 * PITCH;
        items.push(item(rect(130.0, y, 230.0, y + H), None));
    }
    let g = arrange(&items);
    assert_eq!(g.len(), 1);
    assert!(g[0].across.is_some(), "two words on a line, no question");
}

/// Invariant: Columns of different lengths give every word in both orders, down the columns and across the rows.
/// Regression: The across order stops at the shorter column and drops the words below it.
/// Owner: domain
#[test]
fn a_ragged_last_row_keeps_every_word_in_both_orders() {
    let mut items = column(10.0, 6, 0.0, None);
    items.extend(column(300.0, 5, 0.0, None));
    let g = arrange(&items);
    assert_eq!(g.len(), 1);
    assert_eq!(ids(&g[0]), (0..11).collect::<Vec<_>>());
    let across = g[0].across.clone().unwrap();
    assert_eq!(across, vec![0, 6, 1, 7, 2, 8, 3, 9, 4, 10, 5]);
}

/// Invariant: A word of a single column with no number read leaves the column read by position with no question.
/// Regression: One unread number makes the numbers disagree, so a column is asked about for a number nobody could read.
/// Owner: domain
#[test]
fn a_missing_number_in_one_column_leaves_the_order_by_position() {
    let mut items = column(10.0, 12, 0.0, Some(1));
    items[4].value = None;
    let g = arrange(&items);
    assert_eq!(g.len(), 1);
    assert_eq!(ids(&g[0]), (0..12).collect::<Vec<_>>());
    assert!(!g[0].numbers_disagree);
}

/// Invariant: Two columns with a number unread cannot be ordered by their numbers, so the order is asked about.
/// Regression: A missing number is read as agreeing, so two columns are put in an order the numbers do not prove.
/// Owner: domain
#[test]
fn a_missing_number_in_two_columns_is_an_order_question() {
    let mut items = column(10.0, 6, 0.0, Some(1));
    items.extend(column(300.0, 6, 0.0, Some(7)));
    items[2].value = None;
    let g = arrange(&items);
    assert_eq!(g.len(), 1);
    assert!(g[0].across.is_some());
    assert_eq!(ids(&g[0]), (0..12).collect::<Vec<_>>());
}

/// Invariant: Numbers in two columns that fit no list are reported as disagreeing and the order is asked about.
/// Regression: Numbers that fit no order are used to cut lists, so two lists are made of numbers that do not prove them.
/// Owner: domain
#[test]
fn numbers_that_conflict_in_two_columns_are_reported() {
    // Numbers that fit no list: nothing numbers a list, the question is asked
    // and the numbers are reported.
    let mut items = column(10.0, 6, 0.0, Some(1));
    items.extend(column(300.0, 6, 0.0, Some(1)));
    items[8].value = Some(30);
    items[9].value = Some(2);
    let g = arrange(&items);
    assert_eq!(g.len(), 1);
    assert!(g[0].across.is_some());
    assert!(g[0].numbers_disagree);
}

/// Invariant: A column whose numbering starts again at 1 is two lists, cut where the numbers say.
/// Regression: A restart is not looked for, so two numbered lists with no gap between are read as one.
/// Owner: domain
#[test]
fn numbering_that_starts_again_makes_two_lists_in_one_column() {
    // No gap between the two lists; only the numbers say where one ends.
    let mut items = column(10.0, 12, 0.0, Some(1));
    items.extend(column(10.0, 12, 12.0 * PITCH, Some(1)));
    let g = arrange(&items);
    assert_eq!(g.len(), 2);
    assert_eq!(ids(&g[0]), (0..12).collect::<Vec<_>>());
    assert_eq!(ids(&g[1]), (12..24).collect::<Vec<_>>());
}

/// Invariant: A column cut by a clear vertical gap is several lists, each flagged as cut by a gap.
/// Regression: A gap between lines is not a cut, or the lists it cuts are not flagged, so the page does not ask.
/// Owner: domain
#[test]
fn a_vertical_gap_cutting_lists_that_fit_one_form_whole_is_flagged() {
    let mut items = column(10.0, 12, 0.0, None);
    items.extend(column(10.0, 12, 12.0 * PITCH + 200.0, None));
    let g = arrange(&items);
    // Two lists of 12 or one of 24: the lists are cut, and each is flagged so
    // that the page asks.
    assert_eq!(g.len(), 2);
    assert_eq!(ids(&g[0]), (0..12).collect::<Vec<_>>());
    assert_eq!(ids(&g[1]), (12..24).collect::<Vec<_>>());
    assert!(g.iter().all(|x| x.cut_by_gap));
}

/// Invariant: Columns without numbers give both orders and the size of each column so the page can ask.
/// Regression: The sizes of the columns are not given, so a run of columns that fits a form is never noticed.
/// Owner: domain
#[test]
fn two_lists_side_by_side_without_numbers_name_their_columns() {
    let mut items = column(10.0, 12, 0.0, None);
    items.extend(column(300.0, 12, 0.0, None));
    let g = arrange(&items);
    // One list of 24 or two of 12: both orders are offered and the sizes of
    // the columns are given so that the page asks.
    assert_eq!(g.len(), 1);
    assert!(g[0].across.is_some());
    assert_eq!(g[0].order.len(), 24);
    assert_eq!(g[0].sides, vec![12, 12]);
}

/// Invariant: Two columns each numbered from 1 are two lists.
/// Regression: The columns are read as one list because they stand side by side, so two numbered lists are merged.
/// Owner: domain
#[test]
fn two_numbered_lists_side_by_side_are_two_lists() {
    let mut items = column(10.0, 12, 0.0, Some(1));
    items.extend(column(300.0, 12, 0.0, Some(1)));
    let g = arrange(&items);
    assert_eq!(g.len(), 2);
    assert_eq!(ids(&g[0]), (0..12).collect::<Vec<_>>());
    assert_eq!(ids(&g[1]), (12..24).collect::<Vec<_>>());
}

/// Invariant: A numbered column with a word not found, so that a number is skipped, is reported as disagreeing with the numbers.
/// Regression: A skipped number is passed over, so a list with a word missing is read as whole.
/// Owner: domain
#[test]
fn a_word_not_found_in_a_numbered_column_is_a_numbers_question() {
    // 28 words, the seventh not found: numbers 6 then 8.
    let mut items = column(10.0, 28, 0.0, Some(1));
    items.remove(6);
    let g = arrange(&items);
    assert_eq!(g.len(), 1);
    assert!(g[0].numbers_disagree);
}

/// Invariant: A number 1 that comes again where the numbers do not make two exact lists does not cut the list.
/// Regression: Every 1 cuts a list, so one misread number splits a list in two.
/// Owner: domain
#[test]
fn a_restart_that_the_numbers_do_not_prove_does_not_cut_the_list() {
    // 24 words, the thirteenth read as 1 although the 3 were lost: not two
    // lists of 12.
    let mut items = column(10.0, 24, 0.0, Some(1));
    items[12].value = Some(1);
    let g = arrange(&items);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].order.len(), 24);
    assert!(g[0].numbers_disagree);
}

/// Invariant: A single column whose numbers do not run down it is flagged and not silently put in the order of its numbers.
/// Regression: A column is sorted by its numbers with no question, so a misread number moves a word.
/// Owner: domain
#[test]
fn a_single_column_is_never_silently_reordered_by_its_numbers() {
    let mut items = column(10.0, 12, 0.0, Some(1));
    items[6].value = Some(9);
    items[8].value = Some(7);
    let g = arrange(&items);
    assert_eq!(g.len(), 1);
    assert!(g[0].numbers_disagree);
}

/// Invariant: Numbers that run across the rows with one unread put the rows first, and numbers that fit neither order are reported.
/// Regression: The numbers are judged on the order down only, so a page numbered across is reported as disagreeing.
/// Owner: domain
#[test]
fn numbers_that_fall_down_two_columns_are_judged_on_the_order_returned() {
    // Numbered across the rows with one number unread: the order down does
    // not match the numbers, the order across does, and that one comes first.
    let mut items = Vec::new();
    for i in 0..6u8 {
        items.push(item(at(10.0, f32::from(i), 0.0), Some(2 * i + 1)));
    }
    for i in 0..6u8 {
        items.push(item(at(300.0, f32::from(i), 0.0), Some(2 * i + 2)));
    }
    items[3].value = None;
    let g = arrange(&items);
    assert_eq!(g.len(), 1);
    assert!(!g[0].numbers_disagree);
    assert_eq!(ids(&g[0]), vec![0, 6, 1, 7, 2, 8, 3, 9, 4, 10, 5, 11]);
    assert!(g[0].rows_first);
    // With nothing that fits either order, the numbers are reported.
    items[0].value = Some(40);
    let g = arrange(&items);
    assert!(g[0].numbers_disagree);
}

/// Invariant: Two columns whose lines stand half a pitch apart are two columns, though a word of one runs under the other.
/// Regression: Words are linked into a column by overlap alone, so staggered columns are read as one.
/// Owner: domain
#[test]
fn two_columns_with_the_right_one_half_a_line_lower_are_not_one_column() {
    // The left column holds one long word that reaches under the right
    // column's left edge.
    let mut items = Vec::new();
    for i in 0..12 {
        let y = i as f32 * PITCH;
        let wide = if i == 3 { 130.0 } else { 90.0 };
        items.push(item(rect(10.0, y, 10.0 + wide, y + H), None));
    }
    for i in 0..12 {
        let y = i as f32 * PITCH + 20.0;
        items.push(item(rect(130.0, y, 230.0, y + H), None));
    }
    let g = arrange(&items);
    assert_eq!(g.len(), 1);
    assert!(g[0].across.is_some(), "read as one column with no question");
    assert_eq!(g[0].sides, vec![12, 12]);
}

/// Two unnumbered columns on a page slanted by `degrees`: 12 words each, the
/// columns 270 apart, a line pitch of 58.
fn slanted(degrees: f32, wide: f32) -> Vec<Item> {
    let slope = degrees.to_radians().tan();
    let mut items = Vec::new();
    for c in 0..2 {
        for i in 0..12 {
            let y = i as f32 * 58.0 + 6.0;
            let x = 10.0 + 270.0 * c as f32 + slope * y;
            items.push(item(rect(x, y, x + wide, y + H), None));
        }
    }
    items
}

/// Invariant: Two columns on a slanted page are two columns, asked about both ways.
/// Regression: The left edges are compared with a vertical line, so a slanted column is no column and the layout is unclear.
/// Owner: domain
#[test]
fn slanted_columns_are_asked_about_both_ways() {
    // Columns apart, and columns whose words run under the next column's.
    for (degrees, wide) in [(8.0f32, 100.0f32), (-8.0, 260.0)] {
        let g = arrange(&slanted(degrees, wide));
        assert_eq!(g.len(), 1, "{degrees} {wide}");
        assert!(g[0].across.is_some(), "{degrees} {wide}: no question");
        assert_eq!(g[0].order.len(), 24);
    }
}

/// Invariant: A single column on a slanted page is one column read top to bottom.
/// Regression: The left edges are compared with a vertical line, so a slanted column is cut in pieces.
/// Owner: domain
#[test]
fn a_slanted_single_column_is_still_one_column() {
    let mut items = Vec::new();
    for i in 0..12 {
        let y = i as f32 * 58.0;
        let x = 10.0 + 8.0f32.to_radians().tan() * y;
        items.push(item(rect(x, y, x + 100.0, y + H), None));
    }
    let g = arrange(&items);
    assert_eq!(g.len(), 1);
    assert!(g[0].across.is_none());
    assert_eq!(ids(&g[0]), (0..12).collect::<Vec<_>>());
}

// --- Numbers beside words ---------------------------------------------------

/// Invariant: A line number goes with the word to its right on its line.
/// Regression: A number is paired with the word beside it on the wrong side, or not paired at all.
/// Owner: domain
#[test]
fn a_number_goes_with_the_word_to_its_right() {
    let words = [at(60.0, 0.0, 0.0), at(60.0, 1.0, 0.0)];
    let numbers = [rect(10.0, 0.0, 40.0, H), rect(10.0, PITCH, 40.0, PITCH + H)];
    let (p, unattached) = pair_numbers(&words, &numbers);
    assert_eq!(p, vec![Some(0), Some(1)]);
    assert_eq!(unattached, 0);
}

/// Invariant: A number far from a word, or on another line, goes with no word and is counted as left over.
/// Regression: The reach or the line check is dropped, so a number is given to a word it does not stand beside.
/// Owner: domain
#[test]
fn a_number_far_from_a_word_or_on_another_line_goes_with_none() {
    let words = [at(500.0, 0.0, 0.0)];
    let numbers = [rect(10.0, 0.0, 40.0, H), rect(450.0, 200.0, 480.0, 220.0)];
    let (p, unattached) = pair_numbers(&words, &numbers);
    assert_eq!(p, vec![None]);
    assert_eq!(unattached, 2);
}

/// Invariant: A number to the right of a word is not that word's line number.
/// Regression: A number is paired with the nearest word on either side, so a number after a word numbers it.
/// Owner: domain
#[test]
fn a_number_right_of_a_word_is_not_its_line_number() {
    let words = [at(10.0, 0.0, 0.0)];
    let numbers = [rect(130.0, 0.0, 160.0, H)];
    let (p, unattached) = pair_numbers(&words, &numbers);
    assert_eq!(p, vec![None]);
    assert_eq!(unattached, 1);
}

/// Invariant: When two numbers want one word the nearer keeps it and the other is left over.
/// Regression: The first number to claim a word keeps it, so a far number takes a word from the one beside it.
/// Owner: domain
#[test]
fn two_numbers_for_one_word_leave_the_farther_one_over() {
    let words = [at(100.0, 0.0, 0.0)];
    let numbers = [rect(10.0, 0.0, 40.0, H), rect(60.0, 0.0, 90.0, H)];
    let (p, unattached) = pair_numbers(&words, &numbers);
    assert_eq!(p, vec![Some(1)]);
    assert_eq!(unattached, 1);
}

/// Invariant: A number goes with the word on its own line, not with the word of the line above that starts nearer along it.
/// Regression: The gap along the line is compared before the vertical distance, so a number is paired with the wrong line.
/// Owner: domain
#[test]
fn a_number_goes_with_the_word_on_its_line_not_the_one_starting_nearer() {
    // The number stands on the second line; the first line's word starts
    // nearer along x.
    let words = [rect(60.0, 0.0, 160.0, 20.0), rect(70.0, 24.0, 170.0, 44.0)];
    let numbers = [rect(10.0, 26.0, 40.0, 46.0)];
    let (p, unattached) = pair_numbers(&words, &numbers);
    assert_eq!(p, vec![None, Some(0)]);
    assert_eq!(unattached, 0);
}

/// Invariant: A number about as near two words goes with neither.
/// Regression: A tie is broken by order, so a number between two lines numbers one of them by chance.
/// Owner: domain
#[test]
fn a_number_about_as_near_two_words_goes_with_neither() {
    let words = [rect(60.0, 0.0, 160.0, 20.0), rect(60.0, 20.0, 160.0, 40.0)];
    let numbers = [rect(10.0, 10.0, 40.0, 30.0)];
    let (p, unattached) = pair_numbers(&words, &numbers);
    assert_eq!(p, vec![None, None]);
    assert_eq!(unattached, 1);
}

/// Invariant: A number that loses its word to a nearer number takes the next word on its line.
/// Regression: A number that loses is left over though a word beside it has no number.
/// Owner: domain
#[test]
fn a_number_that_loses_its_word_takes_its_next_word_on_its_line() {
    // The first number is nearer the first word; the second number is on the
    // same line, further left, and takes the word beside it.
    let words = [rect(100.0, 0.0, 140.0, 40.0), rect(150.0, 0.0, 190.0, 40.0)];
    let numbers = [rect(60.0, 0.0, 90.0, 40.0), rect(10.0, 0.0, 40.0, 40.0)];
    let (p, unattached) = pair_numbers(&words, &numbers);
    assert_eq!(p, vec![Some(0), Some(1)]);
    assert_eq!(unattached, 0);
}

// --- Count and form ---------------------------------------------------------

fn table(extra: Option<&[usize]>) -> Vec<Row> {
    let mut t = vec![
        Row {
            form: Form::Bip39,
            list: 0,
            counts: bip39_counts(),
        },
        Row {
            form: Form::Slip39,
            list: 1,
            counts: slip39_counts(),
        },
    ];
    if let Some(c) = extra {
        t.push(Row {
            form: Form::Extra,
            list: 2,
            counts: c.to_vec(),
        });
    }
    t
}

/// Invariant: The counts of BIP-39 phrases are 12, 15, 18, 21 and 24 words and a count of them whose list fits is the BIP-39 form.
/// Regression: The counts are derived wrongly from the library's lengths, or a count of a form picks another form.
/// Owner: domain
#[test]
fn every_bip39_count_chooses_bip39_when_its_list_fits() {
    assert_eq!(bip39_counts(), vec![12, 15, 18, 21, 24]);
    assert_eq!(
        choose_form(24, &[-0.5, -3.0], &table(None)),
        Ok((Form::Bip39, 0))
    );
}

/// Invariant: The counts of SLIP-39 shares are 20, 22, 23, 25, 27, 28, 30, 31 and 33 words and a count of them whose list fits is the SLIP-39 form.
/// Regression: The counts of shares are derived wrongly from the secret's sizes, so a real share's count is a count question.
/// Owner: domain
#[test]
fn every_slip39_count_chooses_slip39_when_its_list_fits() {
    assert_eq!(slip39_counts(), vec![20, 22, 23, 25, 27, 28, 30, 31, 33]);
    assert_eq!(
        choose_form(33, &[-3.0, -0.5], &table(None)),
        Ok((Form::Slip39, 1))
    );
}

/// Invariant: A number of words that fits no form is a question about the count.
/// Regression: A count that fits no form is rounded to the nearest form, so a page with a word missing reads as a shorter phrase.
/// Owner: domain
#[test]
fn a_count_that_fits_no_form_is_a_count_question() {
    for n in [0, 13] {
        assert_eq!(
            choose_form(n, &[-0.5, -0.5], &table(None)),
            Err(Question::Count),
            "{n}"
        );
    }
}

/// Invariant: A count that fits a form whose list fits the words much worse than another list is a question about the form.
/// Regression: The count alone chooses the form, so words of a SLIP-39 share with a BIP-39 count read as BIP-39.
/// Owner: domain
#[test]
fn a_count_and_a_list_that_disagree_is_a_form_question() {
    assert_eq!(
        choose_form(12, &[-9.0, -0.5], &table(None)),
        Err(Question::Form)
    );
}

/// Invariant: A small difference in how well two lists fit the words does not make the form a question.
/// Regression: The margin is dropped, so any difference between two lists asks about the form.
/// Owner: domain
#[test]
fn a_small_difference_between_lists_is_not_a_question() {
    assert_eq!(
        choose_form(12, &[-1.0, -0.5], &table(None)),
        Ok((Form::Bip39, 0))
    );
}

/// Invariant: A list the words fit worse than the floor is not chosen by the count, and one above the floor is.
/// Regression: The floor is dropped, so words of no list at all are a form by their count.
/// Owner: domain
#[test]
fn a_list_the_words_do_not_fit_is_not_chosen_by_count() {
    // Under the floor in both lists: asked. Above it: chosen.
    assert_eq!(
        choose_form(12, &[FIT_FLOOR - 1.0, FIT_FLOOR - 2.0], &table(None)),
        Err(Question::Form)
    );
    assert_eq!(
        choose_form(12, &[FIT_FLOOR + 1.0, FIT_FLOOR - 2.0], &table(None)),
        Ok((Form::Bip39, 0))
    );
}

/// Invariant: Two forms that hold the same count with lists that fit alike are a question about the form.
/// Regression: The first form in the table wins a tie, so a shared count is read as one form by chance.
/// Owner: domain
#[test]
fn two_forms_with_one_count_and_alike_lists_are_a_form_question() {
    let t = table(Some(&[12, 36]));
    assert_eq!(
        choose_form(12, &[-0.5, -2.0, -0.6], &t),
        Err(Question::Form)
    );
}

/// Invariant: Of two forms that hold the same count the one whose list fits much better is chosen.
/// Regression: A shared count is always a question, or the better form is chosen by its place in the table.
/// Owner: domain
#[test]
fn the_form_whose_list_fits_much_better_wins_a_shared_count() {
    let t = table(Some(&[12, 36]));
    assert_eq!(
        choose_form(12, &[-5.0, -6.0, -0.5], &t),
        Ok((Form::Extra, 2))
    );
    assert_eq!(
        choose_form(12, &[-0.5, -6.0, -5.0], &t),
        Ok((Form::Bip39, 0))
    );
}

/// Invariant: Two numbers that both lost their word and want the same free word leave it to neither, and one that wants it alone takes it.
/// Regression: The second look takes the first number to want a free word, so two numbers with one choice number a word by chance.
/// Owner: domain
#[test]
fn two_numbers_that_both_lost_and_want_one_free_word_leave_it_to_neither() {
    // Two tight lines; three numbers on the first line, the nearest keeps it.
    let words = [rect(100.0, 0.0, 200.0, 20.0), rect(100.0, 8.0, 200.0, 28.0)];
    let numbers = [
        rect(60.0, 0.0, 90.0, 20.0),
        rect(30.0, 0.0, 60.0, 20.0),
        rect(20.0, 0.0, 50.0, 20.0),
    ];
    let (p, unattached) = pair_numbers(&words, &numbers);
    assert_eq!(p, vec![Some(0), None]);
    assert_eq!(unattached, 2);
    // One that lost alone takes the free word.
    let (p, unattached) = pair_numbers(&words, &numbers[..2]);
    assert_eq!(p, vec![Some(0), Some(1)]);
    assert_eq!(unattached, 0);
}

// --- A number between two lines, numbers across, bands, an unclear layout ------

/// Invariant: A number a little nearer one of two lines than the other goes with that line.
/// Regression: The tolerance for two alike distances is widened, so a number slightly nearer a line is left over.
/// Owner: domain
#[test]
fn a_number_a_little_nearer_one_line_goes_with_that_one() {
    // Two tight lines, the second a line lower and a little to the right.
    let words = [rect(60.0, 0.0, 160.0, 20.0), rect(70.0, 20.0, 170.0, 40.0)];
    // A little nearer one line than the other: it goes with that one.
    let (p, unattached) = pair_numbers(&words, &[rect(10.0, 4.0, 40.0, 24.0)]);
    assert_eq!(p, vec![Some(0), None]);
    assert_eq!(unattached, 0);
}

/// Invariant: A blank band across every column is reported with the sizes of the parts it cuts, and a gap in only some columns is not.
/// Regression: A gap in one column is taken as a band across them all, so a list is split where it is not.
/// Owner: domain
#[test]
fn a_blank_band_across_every_column_is_named_and_one_across_some_is_not() {
    // Two columns of six, a blank band of 5 pitches across both after the
    // third line.
    let mut items = Vec::new();
    for i in 0..6 {
        let low = if i >= 3 { 5.0 * PITCH } else { 0.0 };
        items.push(item(at(10.0, i as f32, low), None));
        items.push(item(at(300.0, i as f32, low), None));
    }
    let g = arrange(&items);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].sides, vec![6, 6]);
    assert_eq!(g[0].bands, vec![6, 6]);
    // The left column has the same gap, the right one runs on through it:
    // no band across them all.
    let mut items = Vec::new();
    for i in 0..6 {
        let low = if i >= 3 { 5.0 * PITCH } else { 0.0 };
        items.push(item(at(10.0, i as f32, low), None));
    }
    items.extend(column(300.0, 11, 0.0, None));
    let g = arrange(&items);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].sides, vec![6, 11]);
    assert!(g[0].bands.is_empty());
}

/// Invariant: Boxes that are neither one column nor several columns are an unclear layout.
/// Regression: A staggered page is read as the nearest columns, so a layout nobody can tell is read with confidence.
/// Owner: domain
#[test]
fn boxes_that_are_neither_one_column_nor_several_are_an_unclear_layout() {
    // Two words on every line, each pair a little further right than the line
    // above: no column holds them, and no cut makes columns.
    let mut items = Vec::new();
    for i in 0..8 {
        let (y, x) = (i as f32 * PITCH, 20.0 * i as f32);
        items.push(item(rect(10.0 + x, y, 110.0 + x, y + H), None));
        items.push(item(rect(70.0 + x, y, 170.0 + x, y + H), None));
    }
    let g = arrange(&items);
    assert_eq!(g.len(), 1);
    assert!(g[0].unclear, "{:?}", g[0]);
}
