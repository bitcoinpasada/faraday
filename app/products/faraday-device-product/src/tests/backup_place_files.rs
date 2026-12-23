//! The files a wallet's plan keeps on sticks at places, by the presses a person makes, for a plan a
//! vault kept (`docs/BACKUP-FLOW.md` §17.12 item 6): Lock and write makes them, a seed's under a hold of
//! its own, and each is read off the stick of its own place.

#![cfg(test)]

use faraday_backup::{PlainPress, Press as BackUp};
use faraday_strings::EN;

use super::backup_flow_way_in::{after_the_lock, backup_flow_page, drawn};
use super::backup_other_order::templates_and_copy;
use super::backup_seed_files::begin_back_up;
use super::backup_sticks_read_back::sticks_put_in;
use super::coins_moved::{on_testnet, the_card_from_the_vault};
use super::{back_up_continue, with_a_vault_given};

/// The files on each of the sticks `names`, put in one after another once the plan of `vault` was
/// locked and written, with everything of its checklist done; `held` are the files whose hold Lock and
/// write asks for, in turn.
fn written(vault: Vec<u8>, names: &[&str], held: &[&str]) -> Vec<Vec<(String, Vec<u8>)>> {
    let given = with_a_vault_given(vault, (1366, 768, 96), None);
    let mut run = on_testnet(given, Some([7; 32]));
    the_card_from_the_vault(&mut run);
    begin_back_up(&mut run);
    templates_and_copy(&mut run);
    let forward = back_up_continue();
    for _ in 0..8 {
        if drawn(&run, EN.backup_flow_lock_and_write) {
            break;
        }
        run.scroll_to(&forward);
        run.touch(&forward);
        run.rest();
    }
    let at_the_sticks = drawn(&run, EN.backup_flow_lock_and_write);
    assert!(at_the_sticks, "Write to sticks: {:?}", run.texts());
    run.scroll_to(&forward);
    run.touch(&forward);
    run.rest();
    for file in held {
        assert!(run.fixtures.kept().is_none(), "nothing is locked yet");
        let lines = run.page_lines();
        let titled = lines.join(" ").contains(EN.plain_title);
        assert!(titled, "{lines:?}");
        assert!(lines.iter().any(|l| l.contains(file)), "{file}: {lines:?}");
        let hold = BackUp::Plain(PlainPress::Hold);
        run.hold(&super::back_up(faraday_present::FlowPress::Own(hold)));
    }
    let mut after = after_the_lock(&run);
    assert_eq!(after.page(), backup_flow_page());
    let headed = after.page_lines().join(" ");
    let backup_of = EN.sidebar_flow_backup_wallet.replace("{}", "");
    assert!(headed.contains(&backup_of), "{headed}");
    let (_kit, next) = sticks_put_in(&run, names);
    let on = |stick: &&str| {
        let written = next.fixtures.written().iter();
        let here = written.filter(|(id, _, _)| id.0.as_str() == *stick);
        let read = here.filter_map(|(id, name, _)| {
            let bytes = next.fixtures.on_stick(id, name.as_str())?;
            Some((name.as_str().to_owned(), bytes.to_vec()))
        });
        read.collect()
    };
    names.iter().map(on).collect()
}

/// What the file `name` of a stick says: a picture's code, or its text.
fn says(stick: &[(String, Vec<u8>)], name: &str) -> String {
    let file = stick.iter().find(|(n, _)| n == name);
    let (_, bytes) = file.unwrap_or_else(|| panic!("{name}: {:?}", names(stick)));
    let text = if name.ends_with(".png") {
        let codes = faraday_files::qr_in_png(faraday_app_test::test_compute(), bytes);
        let codes = codes.expect("a picture");
        assert_eq!(codes.len(), 1, "one code");
        codes[0].clone()
    } else {
        bytes.clone()
    };
    String::from_utf8(text).expect("text")
}

fn names(stick: &[(String, Vec<u8>)]) -> Vec<&str> {
    stick.iter().map(|(n, _)| n.as_str()).collect()
}

fn descriptor_of(id: &str) -> String {
    let kits = faraday_testkit::kits();
    let kit = kits.into_iter().find(|k| k.id == id);
    kit.expect("the wallet").descriptor
}

/// Invariant: On the device, a kept plan with the description as text on one place's stick, and as a picture with Bitcoin Core's own file on another's, reaches Lock and write; the two sticks written then hold just those files, and each says the wallet's descriptor.
/// Regression: Nothing made a place's files: the sticks were put away empty and read written.
/// Owner: app
#[test]
fn each_places_stick_holds_its_files_of_the_description() {
    let vault = faraday_testkit::place_files_vault().expect("a vault");
    let sticks = written(vault, &["stick", "stick2"], &[]);
    let descriptor = descriptor_of("spending");
    let bare = descriptor.split('#').next().expect("a descriptor");
    assert_eq!(names(&sticks[0]), ["spending-descriptor.txt"]);
    assert!(says(&sticks[0], "spending-descriptor.txt").contains(bare));
    assert_eq!(sticks[1].len(), 2, "{:?}", names(&sticks[1]));
    assert!(says(&sticks[1], "spending-descriptor.png").contains(bare));
    let mut others = sticks[1].iter().filter(|(n, _)| !n.ends_with(".png"));
    let core = says(&sticks[1], &others.next().expect("Core's file").0);
    let key = bare.split(['(', ')', '/']).find(|p| p.contains("pub"));
    assert!(core.contains("importdescriptors") || core.contains(key.expect("its key")));
}

/// Invariant: On the device, a kept plan with one share of the description on a stick at each of three places, two as text and one as a picture, writes each stick its own share and nothing else, and each key of the wallet is in two of the three.
/// Regression: Nothing made a share's file, so no stick held any.
/// Owner: app
#[test]
fn each_places_stick_holds_its_share() {
    let vault = faraday_testkit::place_shares_vault().expect("a vault");
    let sticks = written(vault, &["stick", "stick2", "stick3"], &[]);
    let files = [
        "savings-share-1-of-3.txt",
        "savings-share-2-of-3.png",
        "savings-share-3-of-3.txt",
    ];
    let shares: Vec<String> = (sticks.iter().zip(files))
        .map(|(stick, file)| {
            assert_eq!(names(stick), [file]);
            says(stick, file).to_lowercase()
        })
        .collect();
    let descriptor = descriptor_of("savings");
    let keys = descriptor.split('[').skip(1).filter_map(|k| {
        let key = k.split(']').nth(1)?;
        Some(key.split('/').next()?.to_lowercase())
    });
    let keys: Vec<String> = keys.collect();
    assert_eq!(keys.len(), 3);
    for key in keys {
        let held = shares.iter().filter(|s| s.contains(&key)).count();
        assert_eq!(held, 2, "{key}");
    }
}

/// Invariant: On the device, a kept plan with the seed's words beside the description on one place's stick and its SeedQR on another's asks at Lock and write for a hold for each, by its name, and nothing is locked before the last; the two sticks written then hold just those files, and each gives the seed's words.
/// Regression: Nothing made a seed's file for a place: its stick was put away empty and read written, and the key was gone.
/// Owner: app
#[test]
fn each_places_stick_holds_its_file_of_the_seed() {
    let vault = faraday_testkit::place_seeds_vault().expect("a vault");
    let seed = faraday_testkit::test_seeds()[0];
    let descriptor = descriptor_of("spending");
    let fp = descriptor.split(['[', '/']).nth(1).expect("its key");
    let files = [format!("seed-{fp}.txt"), format!("seedqr-{fp}.png")];
    let files = [files[0].as_str(), files[1].as_str()];
    let sticks = written(vault, &["stick", "stick2"], &files);
    // A public file may stand beside a secret on a place's stick.
    let mut first = names(&sticks[0]);
    first.sort_unstable();
    assert_eq!(first, [files[0], "spending-descriptor.txt"]);
    assert_eq!(names(&sticks[1]), files[1..]);
    assert_eq!(says(&sticks[0], files[0]), format!("{}\n", seed.words));
    let number = |w| {
        let n = faraday_bip::bip39::Language::English.index_of(w);
        format!("{:04}", n.expect("a word"))
    };
    let words: String = seed.words.split(' ').map(number).collect();
    assert_eq!(says(&sticks[1], files[1]), words);
}
