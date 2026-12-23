//! Add a key on the row of a wallet too few of whose keys are here, from presses: by typing, by a
//! scan and by a stick's files.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press.

use std::path::Path;

use faraday_bip::bitcoin::bip32::DerivationPath;
use faraday_bip::keys::Network;
use faraday_bip::slip39::Share;
use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_keys::identity::{self, Material};
use faraday_port::bytes::Bytes;
use faraday_port::event::{Input, Key};
use faraday_port::storage::{Carry, StickId};
use faraday_present::{Pressed as _, SessionPress as S};
use faraday_stick_visit::Press as Visit;
use faraday_strings::EN;
use faraday_text::Text;

use super::restore_load_wallet::{answer_the_vault_question, on_files_with, restore};
use super::restore_slot::onward;
use super::stick_return::{on_add_a_key, to_home, to_tools};
use super::{Run, files_press, has, session_press};

/// A window wide enough for the session pane.
const WIDE: (u16, u16, u16) = (1366, 768, 96);

/// The wallet's first key.
const FIRST: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about ";

/// A 2 of 2 of [`FIRST`] (73c5da0a) and `ORDINARY` (bf459b98).
const BOTH: &str = "wsh(sortedmulti(2,[73c5da0a/48h/0h/0h/2h]xpub6DkFAXWQ2dHxq2vatrt9qyA3bXYU4ToWQwCHbf5XB2mSTexcHZCeKS1VZYcPoBd5X8yVcbXFHJR9R8UCVpt82VX1VhR28mCyxUFL4r6KFrf/<0;1>/*,[bf459b98/48h/0h/1h/2h]xpub6FQezqvpgNUXX9wRvk37K6g5dwYsmZPxFg5uYGtpz35WdL86WkZCjnm8kmZLAe1vLBPdKMFChtToM8dMJyN6wMJHCBYHbwTnTuL547nv6Me/<0;1>/*))";

fn add_a_key(run: &mut Run) {
    run.touch_where(|p| matches!(session_press(p), Some(S::AddKey(_))));
    run.rest();
    let entry = faraday_device::anchor(faraday_device::Page::Keys(faraday_keys_area::Page::Entry));
    assert_eq!(run.page(), (entry.scope, entry.n), "{:?}", run.texts());
}

fn typed_and_added(run: &mut Run, words: &str) {
    for c in words.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    run.bring_where(|p| p.kind() == "faraday-add-key.Add");
    run.rest();
}

fn says(run: &Run, what: &str) -> bool {
    run.texts().join(" ").contains(what)
}

/// The description of the Inbox, of `slots` keys, loaded by its file's menu with none of its keys.
fn wallet_loaded(run: &mut Run, slots: usize) {
    run.touch_where(files_press(|f| {
        matches!(f, faraday_files_area::FilesPress::Menu(_))
    }));
    run.touch_where(files_press(|f| {
        matches!(
            f,
            faraday_files_area::FilesPress::Offer(faraday_files_area::Offer::LoadWallet(_))
        )
    }));
    for _ in 0..5 {
        run.rest();
    }
    answer_the_vault_question(run);
    let not_here = restore(faraday_restore::Press::NotHere);
    for _ in 0..slots {
        run.scroll_to(&not_here);
        assert!(has(run, &not_here));
        run.touch(&not_here);
        run.rest();
    }
    onward(run);
    // A wallet of several keys comes in through the sheet that shows them; one of a single key by
    // Continue alone.
    if slots > 1 {
        run.hold(&restore(faraday_restore::Press::Confirm));
        run.rest();
    }
}

/// The fingerprint of the key `material` makes, and a single-key wallet of it.
fn single<'a>(material: impl Fn() -> Material<'a>) -> (String, String) {
    let c = faraday_app_test::test_compute();
    let path: DerivationPath = "m/84h/0h/0h".parse().expect("the path");
    let fp = identity::fingerprint(c, material(), "", Network::Mainnet).expect("a key");
    let xpub = identity::xpub_at(c, material(), "", Network::Mainnet, &path).expect("its xpub");
    (
        fp.to_string(),
        format!("wpkh([{fp}/84h/0h/0h]{xpub}/<0;1>/*)"),
    )
}

/// The product with a camera and `kit`'s stick out, the wallet `description` loaded and its key
/// not here, on Tools.
fn short_of_its_key(kit: &Path, description: &str) -> Run {
    let mut fixtures = Fixtures::device(kit);
    fixtures.display_of(WIDE.0, WIDE.1, WIDE.2);
    fixtures.camera(&["Camera"]);
    fixtures.carrying(Carry {
        inbox: vec![(
            Text::of("wallet.txt"),
            Bytes::new(description.as_bytes().to_vec()),
        )],
        outbox: Vec::new(),
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, WIDE.0, WIDE.1);
    if !kit.as_os_str().is_empty() {
        stick(&mut run, false);
    }
    run.watch_text();
    to_home(&mut run);
    super::go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    wallet_loaded(&mut run, 1);
    to_tools(&mut run);
    run.rest();
    run
}

/// The kit's stick put in or pulled.
fn stick(run: &mut Run, inn: bool) {
    run.fixtures
        .input(&[Scripted::Stick(StickId(Text::of("stick")), inn)]);
    run.settle();
    run.rest();
}

/// Invariant: With both keys of a 2 of 2 missing, Add a key on its row takes either and comes back to Home. With one left, the button on Tools names that key and refuses the other of the wallet's; Back is on Tools, a plain Add a key names no key, and the right key loads and comes back to Tools, where the wallet's row has no button any more.
/// Regression: The button opened plain Add a key, so any key loaded with nothing said; or what it asked for stayed after Back, or the person ended on another page.
/// Owner: app
#[test]
fn a_wallet_short_of_one_key_asks_for_that_key() {
    let mut run = on_files_with(WIDE, "both.txt", BOTH);
    run.watch_text();
    wallet_loaded(&mut run, 2);

    to_home(&mut run);
    run.rest();
    let home = run.page();
    add_a_key(&mut run);
    assert!(
        says(&run, EN.entry_add_a_key) && !says(&run, "Add a key \u{b7}"),
        "either key: {:?}",
        run.texts()
    );
    typed_and_added(&mut run, super::ORDINARY);
    assert_eq!(run.page(), home, "{:?}", run.texts());

    to_tools(&mut run);
    run.rest();
    let tools = run.page();
    add_a_key(&mut run);
    assert!(says(&run, "Add a key \u{b7} 73c5da0a"), "{:?}", run.texts());
    typed_and_added(&mut run, super::ORDINARY);
    assert!(says(&run, "bf459b98: not 73c5da0a"), "{:?}", run.texts());
    run.input(Input::Back);
    run.rest();
    assert_eq!(run.page(), tools, "Back");

    on_add_a_key(&mut run);
    assert!(
        says(&run, EN.entry_add_a_key) && !says(&run, "Add a key \u{b7}"),
        "plain: {:?}",
        run.texts()
    );
    run.input(Input::Back);
    run.rest();

    add_a_key(&mut run);
    typed_and_added(&mut run, FIRST);
    assert_eq!(run.page(), tools, "{:?}", run.texts());
    assert!(!run.draws_where(|p| matches!(session_press(p), Some(S::AddKey(_)))));
}

/// Two shares of a published 2 of 3 SLIP-39 set, and two strings of BIP-93's codex32 set.
const SLIP: [&str; 2] = [
    "shadow pistol academic always adequate wildlife fancy gross oasis cylinder mustang wrist rescue view short owner flip making coding armed",
    "shadow pistol academic acid actress prayer class unknown daughter sweater depict flip twice unkind craft early superior advocate guest smoking",
];
const CODEX: [&str; 2] = [
    "MS12NAMEA320ZYXWVUTSRQPNMLKJHGFEDCAXRPP870HKKQRM",
    "MS12NAMECACDEFGHJKLMNPQRSTUVWXYZ023FTR2GDZMPY6PN",
];

/// Invariant: With a wallet's one key asked for, a stick's share files of another seed load nothing at the pull and the person is told why, on the page the row was pressed on with its button still there; the files of the key asked for load it, and the person is on that page too.
/// Regression: Only a stick's words files were checked, so a set of shares of any seed loaded for the slot and was counted as the key.
/// Owner: app
#[test]
fn a_sticks_shares_load_for_the_slot_only_as_its_key() {
    let shares = SLIP.map(|s| Share::parse(s).expect("a share"));
    let (_, wallet) = single(|| Material::Slip39(&shares));
    for (tag, set, loads) in [("codex", CODEX, false), ("slip", SLIP, true)] {
        let files = [("a.txt", set[0].as_bytes()), ("b.txt", set[1].as_bytes())];
        let tag_of_kit = format!("empty-slot-{tag}");
        let kit = super::inbox_loader::kit_of(&tag_of_kit, "stick", &files);
        let mut run = short_of_its_key(&kit.0, &wallet);
        let tools = run.page();
        add_a_key(&mut run);
        stick(&mut run, true);
        for (name, _) in files {
            // The visit ticks it by itself, and a secret comes in on the person's own tick alone:
            // off, then on.
            for _ in 0..2 {
                run.touch_where(super::files_press_visit(
                    |p| matches!(p, Visit::In(_, n) if n.as_str() == name),
                ));
                run.rest();
            }
        }
        run.touch_where(super::files_press_visit(|p| matches!(p, Visit::Copy(_))));
        run.rest();
        stick(&mut run, false);
        assert_eq!(comes(&mut run, EN.app_not_wallet_key), !loads, "{tag}");
        assert_eq!(run.page(), tools, "{tag}: {:?}", run.texts());
        let asks = run.draws_where(|p| matches!(session_press(p), Some(S::AddKey(_))));
        assert_eq!(asks, !loads, "{tag}: {:?}", run.texts());
    }
}

/// Whether a note saying `what` comes up within the time of a few notes.
fn comes(run: &mut Run, what: &str) -> bool {
    for _ in 0..40 {
        if says(run, what) {
            return true;
        }
        run.fixtures.advance(250);
        run.settle();
        run.rest();
    }
    false
}

/// Invariant: A SeedQR whose words fail their checksum, scanned with a wallet's one key asked for, loads nothing and leaves that key asked for: another key typed after it is refused.
/// Regression: Words that are no seed went to Add a key as a seed typed for itself, so the slot was forgotten and any key loaded after a bad scan.
/// Owner: app
#[test]
fn a_bad_seedqr_leaves_the_key_asked_for() {
    let c = faraday_app_test::test_compute();
    let first = faraday_keys::words::parse_in_any_list(c, FIRST.trim()).expect("the words");
    let (fp, wallet) = single(|| Material::Words(&first));
    let mut run = short_of_its_key(Path::new(""), &wallet);
    add_a_key(&mut run);
    let asked = format!("Add a key \u{b7} {fp}");
    assert!(says(&run, &asked), "{:?}", run.texts());
    run.bring_where(super::keys_press(|k| {
        matches!(
            k,
            faraday_keys_area::Press::AddKey(faraday_add_key::Press::Ways(
                faraday_ways_in::Press::Scan
            ))
        )
    }));
    run.rest();
    assert!(run.fixtures.camera_running());
    // `ORDINARY`'s SeedQR with its last word another.
    run.fixtures
        .camera_sees_qr(b"101209810791018202801228107708041164059800370420");
    run.rest();
    assert!(says(&run, &asked), "still asked for: {:?}", run.texts());
    typed_and_added(&mut run, super::ORDINARY);
    let refusal = format!("bf459b98: not {fp}");
    assert!(says(&run, &refusal), "{:?}", run.texts());
}
