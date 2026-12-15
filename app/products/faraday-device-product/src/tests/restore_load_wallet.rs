//! Files' Load the wallet, run whole by drawn presses: the Found row's offer and the file menu's
//! open Restore on the file's description (`docs/WALLETS.md` §2, "A description first, then its
//! seeds").

use std::path::Path;
use std::sync::Arc;

use faraday_bip::keys::Network;
use faraday_files_area::{FilesPress, Offer};
use faraday_fixture_adapters::Fixtures;
use faraday_kernel::Carried;
use faraday_port::bytes::Bytes;
use faraday_port::storage::{Carry, Files};
use faraday_runtime::{Phase, Root as _};
use faraday_runtime::{Runtime, Workers};
use faraday_text::Text;

use faraday_present::FlowPress;

use super::{NoWake, Run, files_press, go_to, has};
use crate::{AppPress, Device, Press};

/// A 2 of 3 native SegWit multisig's description, as `faraday-restore`'s tests read it.
pub(super) const DESCRIPTION: &str = "wsh(sortedmulti(2,[bf459b98/48h/0h/1h/2h]xpub6FQezqvpgNUXX9wRvk37K6g5dwYsmZPxFg5uYGtpz35WdL86WkZCjnm8kmZLAe1vLBPdKMFChtToM8dMJyN6wMJHCBYHbwTnTuL547nv6Me/<0;1>/*,[c0344c97/48h/0h/1h/2h]xpub6E9RC8Vah1XEE7R9rLQMDaVpa2sLeSTKHbbyo1W9Tgy6GMKCJhkkDDX5VQ6ZUyidihv6Ky63PCXxpYbnMidLxfnyCLaFKunMXZrD3hz9Vbu/<0;1>/*,[3596be95/48h/0h/1h/2h]xpub6DoQGQA3oRyQNKXDFQ8PEKta8oQaAb2sx9Pt7m5nQHt5ceT1eFJbX9fRwcgLZqWCih4Yu81pgRnFvc8vmhhZgGZWmt86qGFKQTjYYqk7zUw/<0;1>/*))";

/// ORDINARY's Testnet account key at m/84'/1'/0', as `faraday-restore`'s tests read it: a whole
/// description of a single key on Testnet.
const TESTNET: &str = "wpkh([bf459b98/84h/1h/0h]tpubDDXYaqVmTf6pEsoqkMQyjfRnSYBmzVygJYH8afkmtFV8kvDJmbWoxL48csRzrgJQv9swyex22HBiDLiREA3xkFGLwx6C2pzQScTQRQn9Tmp/<0;1>/*)";

/// The small panel.
const SMALL: (u16, u16, u16) = (480, 640, 286);

/// The product on `size` started from `carry`, as a lock leaves it.
fn started_with(size: (u16, u16, u16), carry: Carry) -> Run {
    let (width, height, dpi) = size;
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(width, height, dpi);
    fixtures.carrying(carry);
    let runtime = Runtime::new(Device, Arc::new(NoWake), Workers::Inline);
    let mut run = Run {
        runtime,
        fixtures,
        last: Vec::new(),
        size: (width, height),
    };
    run.settle();
    run
}

/// The product on `size` with `text` in the Inbox as `name`, as a lock leaves it, on Files.
pub(super) fn on_files_with(size: (u16, u16, u16), name: &str, text: &str) -> Run {
    let mut run = started_with(
        size,
        Carry {
            inbox: vec![(Text::of(name), Bytes::new(text.as_bytes().to_vec()))],
            outbox: Vec::new(),
            kept: Vec::new(),
        },
    );
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    run
}

/// The product on `size` with the description in the Inbox, as a lock leaves it, on Files.
fn on_files_with_wallet(size: (u16, u16, u16)) -> Run {
    on_files_with(size, "savings.txt", DESCRIPTION)
}

pub(super) fn restore_page() -> (&'static str, u32) {
    let a = faraday_device::anchor(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::Restore,
    ));
    (a.scope, a.n)
}

/// A press of Restore's own controls.
pub(super) fn restore(p: faraday_restore::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Restore(FlowPress::Own(p)),
    )))
}

/// Restore asks its Vault question first, the description kept (F351 point 11); No answers it and
/// the flow goes on to the description's Seeds.
pub(super) fn answer_the_vault_question(run: &mut Run) {
    let question = restore(faraday_restore::Press::Vault(
        faraday_present::vault_first::VaultPress::No,
    ));
    assert!(has(run, &question), "the Vault question comes first");
    run.touch(&question);
    run.rest();
}

/// Restore stands on its Vault question, answered No, and then on its Seeds card with a slot for
/// each of the description's three keys: Not here, drawn only under a description's empty slot,
/// fills them one by one and is drawn no more.
pub(super) fn on_the_descriptions_slots(run: &mut Run) {
    for _ in 0..5 {
        run.rest();
    }
    assert_eq!(run.page(), restore_page(), "Restore is open");
    answer_the_vault_question(run);
    let not_here = restore(faraday_restore::Press::NotHere);
    for slot in 1..=3 {
        run.scroll_to(&not_here);
        assert!(
            has(run, &not_here),
            "slot {slot} of the description is open"
        );
        run.touch(&not_here);
        run.rest();
    }
    run.scroll_to(&not_here);
    assert!(!has(run, &not_here), "the description has three keys");
}

/// Invariant: A wallet description in Files is offered Load the wallet on the row of what the files give and in its file's menu, and either press opens Restore on its Vault question, whose answer goes on to its Seeds card with a slot for each of the description's three keys, which Not here fills one by one.
/// Regression: Load the wallet was drawn as a press that did nothing, or Restore opened on its Kind card with nothing of the file read, so the person had to scan a description that was already in Files.
/// Owner: app
#[test]
fn load_the_wallet_opens_restore_on_the_files_description() {
    // The row of what the files give.
    let mut run = on_files_with_wallet(SMALL);
    run.touch_where(files_press(|f| {
        matches!(f, FilesPress::Found(Offer::LoadWallet(_)))
    }));
    on_the_descriptions_slots(&mut run);
    // The file's own menu.
    let mut run = on_files_with_wallet(SMALL);
    run.touch_where(files_press(|f| matches!(f, FilesPress::Menu(_))));
    run.touch_where(files_press(|f| {
        matches!(f, FilesPress::Offer(Offer::LoadWallet(_)))
    }));
    on_the_descriptions_slots(&mut run);
}

/// What a lock kept, as the next process is given it.
fn again(kept: &Carry) -> Carry {
    let copy = |files: &Files| -> Files {
        files
            .iter()
            .map(|(name, bytes)| (name.clone(), Bytes::new(bytes.expose().clone())))
            .collect()
    };
    Carry {
        inbox: copy(&kept.inbox),
        outbox: copy(&kept.outbox),
        kept: copy(&kept.kept),
    }
}

/// Invariant: On a Mainnet device with nothing held, Files' Load the wallet on a whole Testnet description moves the session: the lock ends the process with the mode Testnet kept, and the next process opens Restore on its Vault question and then the description's one slot.
/// Regression: Restore refused every wallet of another network, or the move dropped the wallet, or the next process took the carried description in but never showed Restore, so the person ended on Home in Testnet with their wallet gone (rule A36).
/// Owner: app
#[test]
fn load_the_wallet_of_another_network_moves_and_reopens_restore() {
    let mut run = on_files_with(SMALL, "testnet.txt", TESTNET);
    run.touch_where(files_press(|f| {
        matches!(f, FilesPress::Found(Offer::LoadWallet(_)))
    }));
    run.rest();
    assert_eq!(run.runtime.phase(), Phase::Ended, "the move locks");
    let kept = again(run.fixtures.kept().expect("the lock kept the carry"));
    let view = faraday_app_test::TestView::device();
    let mode = Device.mode(
        &mut Carried::from_carry(again(&kept), false).0,
        view.ctx().view.facts,
    );
    assert_eq!(mode.network, Network::Testnet, "the move kept Testnet");
    // The next process, started from what the lock kept.
    let mut run = started_with(SMALL, kept);
    for _ in 0..5 {
        run.rest();
    }
    assert_eq!(run.page(), restore_page(), "Restore is open");
    answer_the_vault_question(&mut run);
    let not_here = restore(faraday_restore::Press::NotHere);
    run.scroll_to(&not_here);
    assert!(has(&run, &not_here), "the description's slot is open");
    run.touch(&not_here);
    run.rest();
    run.scroll_to(&not_here);
    assert!(!has(&run, &not_here), "the description has one key");
}
