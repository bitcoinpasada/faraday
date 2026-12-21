//! The baked EFF lists against the files they were baked from
//! (`tools/vectors/eff/`, whose README records their digests).

use faraday_bip::diceware::List;

/// The three committed lists, in the order [`List::ALL`] names them.
const FILES: [&str; 3] = [
    include_str!("../../../../tools/vectors/eff/eff_large_wordlist.txt"),
    include_str!("../../../../tools/vectors/eff/eff_short_wordlist_1.txt"),
    include_str!("../../../../tools/vectors/eff/eff_short_wordlist_2_0.txt"),
];

/// The roll at `index`: the index in base six with one added to each
/// digit, most significant die first.
fn rolls_of(index: usize, dice: usize) -> Vec<u8> {
    let mut out = vec![0u8; dice];
    let mut i = index;
    for slot in out.iter_mut().rev() {
        *slot = (i % 6) as u8 + 1;
        i /= 6;
    }
    out
}

/// Invariant: Every throw of the dice names the word EFF's file gives that throw, in each of the three lists.
/// Regression: The dice are read least significant first, or a list is regenerated out of roll order.
/// Owner: domain
#[test]
fn every_roll_names_the_word_the_file_names() {
    for (list, file) in List::ALL.into_iter().zip(FILES) {
        let lines: Vec<&str> = file.lines().collect();
        assert_eq!(lines.len(), list.len());
        assert_eq!(list.len(), 6usize.pow(list.dice_per_word() as u32));
        for (i, line) in lines.iter().enumerate() {
            let (rolls, word) = line.split_once('\t').expect("rolls, a tab, a word");
            let thrown = rolls_of(i, list.dice_per_word());
            let spelled: String = thrown.iter().map(|d| char::from(b'0' + d)).collect();
            assert_eq!(rolls, spelled, "{list:?} line {}", i + 1);
            assert_eq!(list.word(&thrown), Some(word), "{list:?} roll {rolls}");
        }
    }
}
