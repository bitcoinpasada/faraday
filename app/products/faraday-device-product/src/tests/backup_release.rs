//! The release of a key one backup finishes while another wallet's backup, its sticks not written,
//! keeps the same key (`docs/BACKUP-FLOW.md` §10.2): the key waits on.
//!
//! Each case makes a key, locks and starts again, so each takes over a second.

#![cfg(test)]

use std::path::{Path, PathBuf};

use faraday_backup::Press as BackUp;
use faraday_backup::board::{BoardPress, Ready};
use faraday_backup_flow::{Press as Sticks, Step};
use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_plan::{Answers, At, Item, Spot, Tag, What};
use faraday_port::bytes::Bytes;
use faraday_port::event::{Input, Key};
use faraday_port::storage::{Carry, StickId};
use faraday_present::FlowPress;
use faraday_present::Pressed as _;
use faraday_strings::EN;
use faraday_text::Text;

use super::backup_flow_way_in::{backup_flow_page, drawn, kept_by, lock_now};
use super::new_key_result::on_the_card_with_lines;
use super::new_key_shares::{fingerprint, not_backed_up};
use super::{
    Run, back_up, back_up_continue, create_flow, has, key_typed_on, make_a_backup_plan,
    making_a_wallet_on,
};
use crate::{AppPress, Press};

/// The vault one backup has sealed, as Files keeps it for the write, and its SHA-256.
const VAULT: &[u8] = b"a vault file";
const VAULT_SHA: &str = "b2a4e4708bc5af6b2ebed0dfce74261f225264dcc481e78b956b17c820b9d866";

/// A folder the fixtures take for the one stick `stick`.
struct StickKit(PathBuf);

#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes"
)]
impl StickKit {
    fn new(test: &str) -> StickKit {
        let dir = std::env::temp_dir().join(format!(
            "device-product-backup-release-{test}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(dir.join("stick")).expect("the kit folder");
        StickKit(dir)
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
impl Drop for StickKit {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The backup of the wallet `name`, its one vault sealed and its one stick not written, as the
/// backup flow keeps it across a lock: `fp` is the key it keeps until the stick is.
fn open_backup(checksum: &str, name: &str, fp: &str, shown: bool) -> String {
    // The key and the wallet in Vault 1, whose stick is at Place 1, and nothing else.
    let spot = |at, holds: &[What]| Spot {
        at,
        holds: holds.iter().map(|&w| (w, Tag::Sealed)).collect(),
    };
    let plan = Answers {
        places: 1,
        map: Some(vec![
            spot(At::Place(0), &[]),
            spot(At::Stick(0, 0), &[What::VaultStick(0)]),
            spot(At::Vault(0), &[What::Seed(0), What::Wallet]),
        ]),
        ..Answers::default()
    };
    format!(
        "flow\tw\t5\t1\t0\t{checksum}\t{name}\t{on}\nplan\t0\t\t0\t0\tp\n\
         wallet\t{checksum}\t{name}\t{fp}\nwid\t{id}\nwbase\t{fp}\nwshape\t1\t1\t0\t1\t0\t0\n\
         wseed\t{fp}\t1\t0\t0\nwans\t{answers}\nplace\t0\t0\n\
         vault\t0\t0\t{checksum}.fvault\t{salt}\t0\t\t\t1\t\n\
         slot\t0\tp0\nseal\t0\t{checksum}.fvault\t{len}\t{VAULT_SHA}\n",
        on = u8::from(shown),
        answers = plan.to_text().replace('\n', "|"),
        id = if shown { "ab" } else { "cd" }.repeat(32),
        salt = "09".repeat(32),
        len = VAULT.len(),
    )
}

/// A key made by presses, its quiz skipped, then a lock: the key's words, and what the lock kept
/// with `backups` open in it, each given the key's fingerprint.
pub(super) fn locked_with(backups: impl Fn(&str) -> Vec<String>) -> (String, Carry) {
    let (mut run, lines) = on_the_card_with_lines();
    // Each word stands after its number; the same word may come twice.
    let words: Vec<&str> = (1..=12)
        .map(|n| {
            let n = format!("{n}");
            lines
                .windows(2)
                .find(|w| {
                    w[0] == n && w[1].len() > 2 && w[1].chars().all(|c| c.is_ascii_lowercase())
                })
                .map(|w| w[1].as_str())
                .unwrap_or_else(|| panic!("word {n}: {lines:?}"))
        })
        .collect();
    let fp = fingerprint(&mut run).expect("the key").to_lowercase();
    lock_now(&mut run);
    let mut carry = kept_by(&run);
    let open = backups(&fp);
    if !open.is_empty() {
        let name = Text::of("backup_flow.kept");
        carry.kept.retain(|(n, _)| *n != name);
        let body = format!("version\t3\n{}", open.concat());
        carry.kept.push((name, Bytes::new(body.into_bytes())));
        for checksum in ["qwer1234", "asdf5678"] {
            carry.outbox.push((
                Text::of(&format!("{checksum}.fvault")),
                Bytes::new(VAULT.to_vec()),
            ));
        }
    }
    (words.join(" "), carry)
}

/// The next process, over `kit`'s stick, not in yet, with the key typed again: held for its
/// backup once more.
fn key_back(kit: &Path, words: &str, carry: Carry) -> Run {
    let mut run = key_back_at((480, 640, 286), kit, words, carry);
    assert!(not_backed_up(&mut run), "held again: {:?}", run.texts());
    run
}

/// [`key_back`] on a display of `size` (width, height, dpi).
pub(super) fn key_back_at(size: (u16, u16, u16), kit: &Path, words: &str, carry: Carry) -> Run {
    key_typed_on(started_over(size, kit, carry), words)
}

/// The next process, over `kit`'s stick, not in yet, with no key typed.
pub(super) fn started_over((w, h, dpi): (u16, u16, u16), kit: &Path, carry: Carry) -> Run {
    let mut fixtures = Fixtures::device(kit);
    fixtures.display_of(w, h, dpi);
    fixtures.randomness([0x5a; 32]);
    fixtures.carrying(carry);
    let mut run = Run::start_with(fixtures, w, h);
    stick(&mut run, false);
    run.watch_text();
    run
}

pub(super) fn stick(run: &mut Run, put_in: bool) {
    run.fixtures
        .input(&[Scripted::Stick(StickId(Text::of("stick")), put_in)]);
    run.settle();
    run.rest();
    let away = Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Away,
    )));
    if put_in && has(run, &away) {
        run.touch(&away);
        run.rest();
    }
}

pub(super) fn press(run: &mut Run, p: &Press) {
    run.scroll_to(p);
    run.touch(p);
    run.rest();
}

/// A new wallet of the key in the session, backed up on paper alone: the templates printed, the
/// words typed back, the envelopes ready.
pub(super) fn backed_up_on_paper(run: Run, words: &str) -> Run {
    let own = |p: BackUp| back_up(FlowPress::Own(p));
    let mut run = making_a_wallet_on(run);
    for _ in 0..3 {
        press(&mut run, &create_flow(FlowPress::continue_hit()));
    }
    make_a_backup_plan(&mut run);
    press(
        &mut run,
        &own(BackUp::Board(Box::new(BoardPress::Plan(Ready::PaperOnly)))),
    );
    press(&mut run, &back_up_continue());
    press(&mut run, &own(BackUp::Open(Item::Templates)));
    press(&mut run, &back_up_continue());
    press(&mut run, &back_up_continue());
    run.typed(words);
    run.input(Input::Key(Key::Enter));
    run.rest();
    press(&mut run, &back_up_continue());
    press(&mut run, &back_up_continue());
    run
}

/// Invariant: A key made here, backed up on paper alone for one wallet, is released when that checklist is done, and waits on where another wallet's backup keeps it until its stick is written.
/// Regression: Back up released the key whatever else kept it, so it signed before the other wallet's backup was written.
/// Owner: app
#[test]
fn a_backup_on_paper_releases_no_key_another_wallets_backup_keeps() {
    for open in [false, true] {
        let (words, carry) = locked_with(|fp| {
            if open {
                vec![open_backup("qwer1234", "Savings", fp, true)]
            } else {
                Vec::new()
            }
        });
        let run = key_back(Path::new(""), &words, carry);
        let mut run = backed_up_on_paper(run, &words);
        assert_eq!(
            not_backed_up(&mut run),
            open,
            "a backup open: {open}; {:?}",
            run.texts()
        );
    }
}

/// Invariant: The last stick of a wallet's backup written releases the key it kept, and the key waits on where the backup of another wallet with the same key is not written.
/// Regression: Every stick of one backup written released the key though the other's was not, so the key signed before its backup was whole.
/// Owner: app
#[test]
fn a_backup_written_releases_no_key_another_wallets_backup_keeps() {
    for both in [false, true] {
        let kit = StickKit::new(if both { "both" } else { "one" });
        let (words, carry) = locked_with(|fp| {
            let mut open = vec![open_backup("qwer1234", "Savings", fp, true)];
            if both {
                open.push(open_backup("asdf5678", "Spending", fp, false));
            }
            open
        });
        let mut run = key_back(&kit.0, &words, carry);
        // Home leads with the backup to finish, which opens Wallets; the tab pressed again shows
        // the flow left on it.
        run.touch_where(|p| p.kind() == "faraday-home.FinishBackup");
        run.rest();
        run.touch(&Press::App(AppPress::Open(crate::Page::Device(
            faraday_device::Page::WALLETS,
        ))));
        run.rest();
        assert_eq!(run.page(), backup_flow_page(), "{:?}", run.texts());
        stick(&mut run, true);
        let write = Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::BackupFlow(FlowPress::<Step, Sticks>::continue_hit()),
        )));
        press(&mut run, &write);
        run.settle();
        run.rest();
        let id = StickId(Text::of("stick"));
        assert_eq!(
            run.fixtures.on_stick(&id, "qwer1234.fvault"),
            Some(VAULT),
            "the vault is on the stick, whole: {:?}",
            run.texts()
        );
        stick(&mut run, false);
        press(&mut run, &write);
        assert!(drawn(&run, EN.backup_flow_done_button), "{:?}", run.texts());
        assert_eq!(
            not_backed_up(&mut run),
            both,
            "another backup open: {both}; {:?}",
            run.texts()
        );
    }
}
