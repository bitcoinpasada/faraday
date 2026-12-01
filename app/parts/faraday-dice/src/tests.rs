//! The five-dice roller by what a host sees: faces from the drawn bytes.

use crate::five::{Act as FiveAct, FiveRoller, Reach, Where};
use crate::roller::Sim;

/// Invariant: A five-dice click fills a character exactly as the same faces typed would: the faces in the booklet's order, a byte of 252 or more thrown away, and every face marked as this computer's.
/// Regression: The roller kept an unfair byte as a face, or marked typed faces as rolled.
/// Owner: app
#[test]
fn a_character_click_makes_ten_faces_and_marks_them() {
    let mut roller = FiveRoller::default();
    let at = Where {
        seq: &[],
        done: 0,
        share_left: 1,
        all_left: 1,
    };
    roller.act(FiveAct::Reach(Reach::Character), &at, 0);
    roller.act(FiveAct::Roll, &at, 0);
    let (none, _) = roller.tick(0, true, &at);
    assert!(none.is_empty() && roller.wants_draw());
    // From the end: a refused 255, then first roll 1 2 3 4 5, second roll 2 1 4 3 6.
    let mut bytes = [0u8; 32];
    bytes[31] = 255;
    for (i, face) in [1u8, 2, 3, 4, 5, 2, 1, 4, 3, 6].iter().enumerate() {
        bytes[30 - i] = face - 1;
    }
    assert!(roller.supply(&bytes));
    let (faces, _) = roller.tick(1, true, &at);
    assert_eq!(faces, vec![1, 2, 3, 4, 5, 2, 1, 4, 3, 6]);
    assert!(!roller.rolling());
    assert!(roller.char_rolled(0));
    assert_eq!(roller.sim(10), Sim::All);
    assert_eq!(roller.sim(11), Sim::Some);
}
