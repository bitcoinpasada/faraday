//! Sign a message and Check a signed message reached from the rest of the app, run whole by drawn
//! presses: a signed file's hold over a lock, Sign begun at an address Check an address found at a
//! key's own path, and Check's way to Files (`docs/spec/09-manifest.md`, `faraday-messages`;
//! `docs/guide/message.md`, `docs/guide/check-message.md`).

use std::sync::Arc;

use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_messages::{CheckPress, SignPress};
use faraday_port::bytes::Bytes;
use faraday_port::event::{Input, Key};
use faraday_port::storage::{Carry, Files};
use faraday_present::{FlowPress, Pressed as _};
use faraday_psbt::bitcoin;
use faraday_runtime::{Runtime, Workers};
use faraday_strings::EN;
use faraday_text::Text;

use super::lock_truth::press_lock;
use super::{Kit, NoWake, ORDINARY, Run, go_to, joined, sign_press, with_typed};
use crate::{AppPress, Device, Press};

/// A signed message's file, as Sign a message writes it to the Outbox (the sample's text).
const SIGNED: &str = "tb1qv0a20kkj63gek9mldffmgvqxjpjz6m72s2e3h5\nJ1q5LAmYXC2KqeFYaZaRrUzmjjHZkJjhGXEc7pZr9VMXBDTEyA9GtQgX188+uH9XrxONdDuJTOWNBXqAUlBfdDg=\nFaraday sample message";

/// The name of the signed message's file in the Outbox.
const SIGNED_NAME: &str = "message-signed.txt";

/// The Sign a message notes a lock carries: `SIGNED_NAME` signed by a key of fingerprint
/// `0badf00d`, which no key loaded here has, held for that key's backup. Its form is the feature's
/// carry: the name's length in two bytes, the name, the fingerprint and 1 for held.
fn held_note() -> Vec<u8> {
    let mut out = Vec::new();
    let name = SIGNED_NAME.as_bytes();
    out.extend_from_slice(&u16::try_from(name.len()).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(name);
    out.extend_from_slice(&[0x0b, 0xad, 0xf0, 0x0d]);
    out.push(1);
    out
}

/// A kit of one stick holding nothing, so Files shows the stick visit and its In Faraday column.
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
fn empty_stick(tag: &str) -> Kit {
    let dir = std::env::temp_dir().join(format!(
        "device-product-messages-{tag}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(dir.join("stick")).expect("the kit folder");
    Kit(dir)
}

/// The kit's stick.
fn stick() -> faraday_port::storage::StickId {
    faraday_port::storage::StickId(Text::of("stick"))
}

/// The product on the small panel, the kit's stick out, started from `carry` as a lock leaves it.
fn started(kit: &Kit, carry: Carry) -> Run {
    let mut fixtures = Fixtures::device(&kit.0);
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(carry);
    let mut run = Run {
        runtime: Runtime::new(Device, Arc::new(NoWake), Workers::Inline),
        fixtures,
        last: Vec::new(),
        size: (480, 640),
    };
    run.settle();
    // The stick comes out, so the process starts as one with no stick in; Files puts it in.
    run.fixtures.input(&[Scripted::Stick(stick(), false)]);
    run.settle();
    run.watch_text();
    // The Locked sheet a carried process opens on is put away by Back: until a page's own
    // control is drawn under it.
    let back = Press::App(AppPress::Back);
    for _ in 0..3 {
        let hits = run.runtime.hits();
        let covered = !hits.is_empty() && hits.iter().all(|h| h.layer > 0);
        if !covered || !super::has(&run, &back) {
            break;
        }
        run.touch(&back);
        run.rest();
    }
    run
}

fn again(files: &Files) -> Files {
    files
        .iter()
        .map(|(name, bytes)| (name.clone(), Bytes::new(bytes.expose().clone())))
        .collect()
}

/// Files opened, the stick put in, and the visit's In Faraday column brought up where the panel
/// shows one column.
fn in_faraday(run: &mut Run) {
    go_to(run, faraday_device::Page::FILES, faraday_home::Place::Files);
    run.rest();
    run.fixtures.input(&[Scripted::Stick(stick(), true)]);
    run.rest();
    let tab = super::files_press(|f| *f == faraday_files_area::FilesPress::Tab(false));
    if run.draws_where(&tab) {
        run.touch_where(tab);
        run.rest();
    }
}

/// Invariant: A signed message's file held back for its key's backup is drawn in Files' In Faraday column as waiting for its key's backup, and after a lock the next process still draws it so: the hold is carried with the Outbox.
/// Regression: The signing area did not pass Sign a message's carry on, so after a lock the file stood as ready and the stick took a signature whose key had no backup yet.
/// Owner: app
#[test]
fn a_signed_files_hold_still_holds_after_a_lock() {
    let kit = empty_stick("hold");
    let carry = Carry {
        inbox: Vec::new(),
        outbox: vec![(
            Text::of(SIGNED_NAME),
            Bytes::new(SIGNED.as_bytes().to_vec()),
        )],
        kept: vec![(Text::of("messages.signed-files"), Bytes::new(held_note()))],
    };
    let mut run = started(&kit, carry);
    in_faraday(&mut run);
    assert!(
        run.texts().iter().any(|t| t == EN.message_waits_backup),
        "the held file is drawn as waiting for its key's backup: {:?}",
        run.texts()
    );
    // The stick out, and another key typed in, so the ⋮ menu offers Lock; then the lock.
    run.fixtures.input(&[Scripted::Stick(stick(), false)]);
    run.rest();
    let mut run = super::key_typed_on(run, ORDINARY);
    let home = Press::App(AppPress::Open(crate::Page::Device(
        faraday_device::Page::Home,
    )));
    if super::has(&run, &home) {
        run.touch(&home);
        run.rest();
    }
    press_lock(&mut run);
    let kept = run.fixtures.kept().expect("the lock kept the carry");
    let carry = Carry {
        inbox: again(&kept.inbox),
        outbox: again(&kept.outbox),
        kept: again(&kept.kept),
    };
    let mut next = started(&kit, carry);
    in_faraday(&mut next);
    assert!(
        next.texts().iter().any(|t| t == EN.message_waits_backup),
        "after the lock the file still waits for its key's backup: {:?}",
        next.texts()
    );
}

/// PBKDF2-HMAC-SHA512 of 2048 rounds, one block: BIP-39's seed of `words` with no passphrase,
/// worked out with the bitcoin crate's hashes, not Faraday's.
fn bip39_seed(words: &str) -> [u8; 64] {
    use bitcoin::hashes::{Hash, HashEngine, Hmac, HmacEngine, sha512};
    let mac = |data: &[u8]| {
        let mut e = HmacEngine::<sha512::Hash>::new(words.as_bytes());
        e.input(data);
        Hmac::<sha512::Hash>::from_engine(e).to_byte_array()
    };
    let mut u = mac(b"mnemonic\x00\x00\x00\x01");
    let mut t = u;
    for _ in 1..2048 {
        u = mac(&u);
        for (a, b) in t.iter_mut().zip(u.iter()) {
            *a ^= b;
        }
    }
    t
}

/// The BIP-84 change address 0 of `words`' first account on Mainnet: m/84'/0'/0'/1/0.
#[expect(
    clippy::disallowed_types,
    clippy::disallowed_methods,
    reason = "the address the test expects, worked out by rust-bitcoin, not by Faraday's keys"
)]
fn change_address(words: &str) -> String {
    use bitcoin::bip32::{DerivationPath, Xpriv, Xpub};
    let secp = bitcoin::secp256k1::Secp256k1::new();
    let master =
        Xpriv::new_master(bitcoin::Network::Bitcoin, &bip39_seed(words)).expect("a master key");
    let path: DerivationPath = "m/84'/0'/0'/1/0".parse().expect("the path");
    let child = master.derive_priv(&secp, &path).expect("the child");
    let key = Xpub::from_priv(&secp, &child).to_pub();
    bitcoin::Address::p2wpkh(&key, bitcoin::Network::Bitcoin).to_string()
}

/// The flow container's Continue, the one drawn on the page on show.
fn continue_press(p: &Press) -> bool {
    p.kind() == "faraday-present.Forward"
}

fn check_address(p: faraday_addresses::CheckPress) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Check(FlowPress::Own(p)),
    )))
}

/// Check an address opened through Tools' search.
fn open_by_search(run: &mut Run, words: &str, tool: faraday_kernel::Tool) {
    go_to(
        run,
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
        faraday_home::Place::Tools,
    );
    for c in words.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Session(faraday_present::SessionPress::Search(
            faraday_present::SearchPress::Tool(tool),
        )),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.rest();
}

/// Invariant: With a key loaded and no wallet, Check an address finds the key's change address 0 and offers Sign a message with this address; pressed, Sign a message opens on its Message card for that address and the signature it draws verifies for that address and the text typed.
/// Regression: No screen offered Sign at an address found at a key's path, or Sign signed it as a receive address at another path, so the signature did not verify for the address the person checked.
/// Owner: app
#[test]
fn sign_from_a_found_change_address_signs_at_the_keys_full_path() {
    let address = change_address(ORDINARY);
    assert!(address.starts_with("bc1q"), "{address}");
    let mut run = with_typed(ORDINARY);
    run.watch_text();
    open_by_search(
        &mut run,
        "check address",
        faraday_kernel::Tool::CheckAddress,
    );
    for c in address.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    run.bring_where(continue_press);
    run.rest();
    let sign = check_address(faraday_addresses::CheckPress::Way(
        faraday_addresses::Way::Sign,
    ));
    run.bring_where(|p| *p == sign);
    run.rest();
    assert_eq!(run.page().0, "device.Signing", "Sign a message opened");
    for c in "hello".chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    run.bring_where(continue_press);
    run.rest();
    run.bring_where(sign_press(|s| {
        matches!(s, FlowPress::Own(SignPress::Format(_)))
    }));
    run.rest();
    run.bring_where(sign_press(|s| matches!(s, FlowPress::Own(SignPress::Sign))));
    run.rest();
    let signature = joined(
        &run.texts(),
        |t| t == "hello",
        |t| t == EN.message_sign_the_message,
    );
    let signature = signature
        .strip_prefix(EN.app_signature)
        .unwrap_or(&signature);
    assert!(
        !signature.is_empty(),
        "the Signature card draws a signature"
    );
    let at = address
        .parse::<bitcoin::Address<_>>()
        .expect("the address parses")
        .assume_checked();
    assert!(
        faraday_psbt::message::verify(&at, "hello", signature).is_ok(),
        "the signature verifies for the change address and the text"
    );
}

fn check_message(is: impl Fn(&CheckPress) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(p, Press::App(AppPress::Device(faraday_device::Press::Signing(
            faraday_signing_area::Press::Messages(faraday_messages::Press::Check(FlowPress::Own(c)))
        ))) if is(c))
    }
}

/// Invariant: With a signed message in the Inbox, Check a signed message offers Open Files, and pressing it opens the Files page, where a signed message comes in; the device, which has no clipboard, draws no Paste.
/// Regression: Check had no way to Files (its press went nowhere past the feature), or drew a Paste the device cannot answer.
/// Owner: app
#[test]
fn check_a_signed_message_opens_files() {
    let mut run = super::decode_ways::with_inbox((480, 640, 286), &[(SIGNED_NAME, SIGNED)]);
    run.watch_text();
    open_by_search(
        &mut run,
        "signed message",
        faraday_kernel::Tool::CheckMessage,
    );
    assert!(
        !run.draws_where(check_message(|c| *c == CheckPress::Paste)),
        "no Paste where the product has no clipboard"
    );
    run.bring_where(check_message(|c| *c == CheckPress::Files));
    run.rest();
    let files = faraday_device::anchor(faraday_device::Page::FILES);
    assert_eq!(
        run.page(),
        (files.scope, files.n),
        "Open Files opened Files"
    );
}
