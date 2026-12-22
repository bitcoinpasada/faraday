//! The five-dice roller by what a host sees: faces from the drawn bytes.

use crate::five::{Act as FiveAct, FiveRoller, Reach, Where};
use crate::roller::Sim;
use faraday_entropy::BookletChar;

/// Invariant: Every face a five-dice click makes is marked as this computer's: a character of them alone is all rolled, and with one more face typed only partly.
/// Regression: The roller's faces are not marked, so a result made of them is not said to be simulated, or typed faces are counted as rolled.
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
    let _ = roller.tick(0, true, &at);
    // From the end: first roll 1 2 3 4 5, second roll 2 1 4 3 6.
    let mut bytes = [0u8; 32];
    for (i, face) in [1u8, 2, 3, 4, 5, 2, 1, 4, 3, 6].iter().enumerate() {
        bytes[31 - i] = face - 1;
    }
    assert!(roller.supply(&bytes));
    let (faces, _) = roller.tick(1, true, &at);
    assert_eq!(faces.len(), 10);
    assert!(roller.char_rolled(0));
    assert_eq!(roller.sim(10), Sim::All);
    assert_eq!(roller.sim(11), Sim::Some);
}

/// Invariant: The five-dice roller, given a 32-byte answer, makes the faces and the codex32 character that Faraday's known answers record, for six-faced dice, a tied die rolled again, and twenty-faced dice with the bytes at 240 and over skipped.
/// Regression: The roller takes the answer's bytes in the wrong order, keeps a biased byte, or does not roll a tied die again, so the character is not the one the faces make on the booklet's worksheet.
/// Owner: app
#[test]
fn the_roller_lands_the_known_answers() {
    let file: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../tools/vectors/roller/vectors.json"
    ))
    .expect("json");
    let tree = file["tree"].as_str().expect("tree");
    let cases = file["five_dice"].as_array().expect("cases");
    assert_eq!(cases.len(), 3);
    for case in cases {
        let name = case["name"].as_str().expect("name");
        let bytes: Vec<u8> = case["bytes"]
            .as_array()
            .expect("bytes")
            .iter()
            .map(|b| b.as_u64().expect("byte") as u8)
            .collect();
        let rolls: Vec<u8> = case["rolls"]
            .as_array()
            .expect("rolls")
            .iter()
            .map(|b| b.as_u64().expect("roll") as u8)
            .collect();
        let mut roller = FiveRoller::default();
        roller.set_faces(case["faces"].as_u64().expect("faces") as u8);
        let at = Where {
            seq: &[],
            done: 0,
            share_left: 1,
            all_left: 1,
        };
        roller.act(FiveAct::Reach(Reach::Character), &at, 0);
        roller.act(FiveAct::Roll, &at, 0);
        let (none, _) = roller.tick(0, true, &at);
        assert!(none.is_empty() && roller.wants_draw(), "{name}");
        // The answer's last byte is the first used.
        let mut answer = [0u8; 32];
        for (i, b) in bytes.iter().enumerate() {
            answer[31 - i] = *b;
        }
        assert!(roller.supply(&answer), "{name}");
        let (faces, _) = roller.tick(1, true, &at);
        assert_eq!(faces, rolls, "{name}");
        assert!(!roller.rolling(), "{name}");
        // The worksheet: a die whose two values are equal is rolled again.
        let mut sheet = BookletChar::with_faces(roller.faces()).expect("faces");
        for f in &faces {
            sheet.push(*f).expect("a place");
            let tied: Vec<usize> = sheet.equal_dice().collect();
            for die in tied {
                sheet.redo(die);
            }
        }
        let c = sheet.character().expect("a character");
        assert_eq!(
            char::from(c),
            case["character"].as_str().unwrap().chars().next().unwrap(),
            "{name}"
        );
        let value = case["value"].as_u64().expect("value") as usize;
        assert_eq!(tree.as_bytes()[value], c, "{name}");
    }
}
